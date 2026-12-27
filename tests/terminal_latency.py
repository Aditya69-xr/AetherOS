"""Optional Windows QEMU comparison. Supply the archived 0.7 or 0.8 BIOS image.
Run with Python 3.11+ from the repository after building the current image.
No personal disks or host-facing sockets. A temporary directory holds captures.
"""
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

QEMU = Path(".tools/qemu/qemu-system-x86_64.exe").resolve(strict=True)
CURRENT = Path("target/aether/aether.img").resolve(strict=True)
OLD_HASH = "a4127af66511e00ccba81aac9997f3e23d64d14880916623859dae2d67eba77f"


def measure(image, drag=False):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        vm = subprocess.Popen([
            QEMU, "-display", "none", "-machine", "pc", "-smp", "1",
            "-accel", "tcg", "-m", "4096M", "-vga", "std", "-nic", "none",
            "-fw_cfg", "name=opt/aether/display,string=9",
            "-no-reboot", "-monitor", "none", "-serial", "file:boot.log",
            "-parallel", "none", "-qmp", "stdio",
            "-drive", f"file={image},format=raw,if=ide,snapshot=on",
        ], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=folder,
            creationflags=subprocess.CREATE_NO_WINDOW)

        def request(command, **args):
            vm.stdin.write(json.dumps({"execute": command, "arguments": args}).encode() + b"\n")
            vm.stdin.flush()
            while True:
                response = json.loads(vm.stdout.readline())
                if "event" not in response:
                    if "error" in response:
                        raise RuntimeError(response["error"])
                    return response["return"]

        def key(code):
            result = request("human-monitor-command", **{"command-line": f"sendkey {code} 25"})
            if result:
                raise RuntimeError(result)

        def capture():
            request("screendump", filename="screen.ppm", format="ppm")
            data = (folder / "screen.ppm").read_bytes()
            header = b"P6\n1600 900\n255\n"
            if not data.startswith(header) or len(data) != len(header) + 1600*900*3:
                raise RuntimeError("unexpected image geometry")
            # Sample terminal output rows only. Exclude clock and status bar.
            return data[len(header)+1600*240*3:len(header)+1600*440*3]

        try:
            if "QMP" not in json.loads(vm.stdout.readline()):
                raise RuntimeError("missing greeting")
            request("qmp_capabilities")
            deadline = time.monotonic() + 60
            log = folder / "boot.log"
            while not log.exists() or b"AETHER_READY" not in log.read_bytes():
                if vm.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("boot failed")
                time.sleep(0.1)
            if b"NOTES_OK ram" not in log.read_bytes():
                raise RuntimeError("expected RAM-only VM")
            key("alt-t")
            time.sleep(0.5)
            samples = []
            if drag:
                # Pointer starts at 800,450. Grab the top terminal title bar.
                # Capture only y=240..439, away from both cursor and clock.
                def mouse(action):
                    if request("human-monitor-command", **{"command-line": action}):
                        raise RuntimeError("mouse input failed")
                for action in ["mouse_move 0 -140","mouse_move 0 -145","mouse_button 1"]:
                    mouse(action)
                    time.sleep(.3)
                for dx in [70,-70]*9:
                    before = capture()
                    if capture() != before:
                        raise RuntimeError("unstable frame")
                    start = time.perf_counter()
                    mouse(f"mouse_move {dx} 0")
                    while capture() == before:
                        if time.perf_counter() - start > 4:
                            raise RuntimeError("window did not move")
                    samples.append(round(1000*(time.perf_counter()-start),2))
                    time.sleep(.2)
                mouse("mouse_button 0")
                return samples[2:]
            for cmd in ["ls", "clear"] * 7:
                for ch in cmd:
                    key(ch)
                    time.sleep(0.10)
                time.sleep(0.15)
                before = capture()
                if capture() != before:
                    raise RuntimeError("unstable prompt")
                start = time.perf_counter()
                key("ret")
                while capture() == before:
                    if time.perf_counter() - start > 4:
                        raise RuntimeError("terminal did not change")
                samples.append(round(1000*(time.perf_counter() - start), 2))
                time.sleep(0.25)
            return samples[2:]
        finally:
            vm.kill()
            vm.wait()


if __name__ == "__main__":
    previous = Path(sys.argv[1]).resolve(strict=True)
    versions = {OLD_HASH: "0.7", "1a126e182be66bf7bd2e17b72b16b301f8d658a34eb6d52e59605806ab9f776c": "0.8"}
    baseline = versions[hashlib.sha256(previous.read_bytes()).hexdigest()]
    for version, path in [(baseline, previous), ("current", CURRENT)]:
        drag = "--drag" in sys.argv
        values = measure(path, drag)
        print(version, "Drag" if drag else "Enter", "to changed PPM (ms)", values, "median", statistics.median(values), flush=True)
