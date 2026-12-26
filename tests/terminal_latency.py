"""Optional Windows QEMU comparison. Supply the archived 0.5 BIOS image.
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
OLD_HASH = "b24828b62ec1c3bf1fb6a8232ae60ca98c6054aced99998de576a40ef7798885"


def measure(image):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        vm = subprocess.Popen([
            QEMU, "-display", "none", "-machine", "pc", "-smp", "1",
            "-accel", "tcg", "-m", "1024M", "-vga", "std", "-nic", "none",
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
    if hashlib.sha256(previous.read_bytes()).hexdigest() != OLD_HASH:
        raise ValueError("expected archived 0.5 image")
    for version, path in [("0.5", previous), ("0.6", CURRENT)]:
        values = measure(path)
        print(version, "Enter to changed PPM (ms)", values, "median", statistics.median(values), flush=True)
