"""Opt-in, RAM-only Gxsink reader transport. The guest has no network card."""
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RESOLVERS = {"cloudflare": "R", "google": "G"}


def child(name, option, data, timeout):
    # URLs and response bytes travel over private pipes, never argv.
    result = subprocess.run(
        [sys.executable, "-I", "-B", "-S", str(HERE / name), option],
        input=data, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        cwd=ROOT, timeout=timeout, check=True, creationflags=subprocess.CREATE_NO_WINDOW,
        env={key: os.environ[key] for key in ["SystemRoot", "WINDIR"] if key in os.environ})
    return result.stdout


def document(url, resolver):
    if resolver not in RESOLVERS or not re.fullmatch(rb"https://[a-z0-9.-]+(?:/[a-zA-Z0-9._~/-]*)?", url) or len(url) > 96:
        return b"DENIED"
    try:
        data = child("network.py", resolver, url, 14)
        head, body = data.split(b"\n", 1)
        tls, mime = head.split(b"|")
        if tls not in (b"TLSv1.2", b"TLSv1.3") or mime not in (b"text/plain", b"text/html"):
            return b"DENIED"
        page = child("extract.py", mime.decode("ascii"), url + b"\n" + body, 4)
        if not re.fullmatch(rb"[ -~]{1,5700}", page):
            return b"DENIED"
        return tls + b"|" + page
    except (OSError, ValueError, subprocess.SubprocessError):
        if url in (b"https://www.youtube.com", b"https://www.youtube.com/"):
            return b"VIDEO_UNAVAILABLE"
        return b"DENIED"


def bridge(vm, resolver, handler=document, delivered=None):
    last = 0
    while True:
        line = vm.stdout.readline(130)
        if not line:
            return
        match = re.fullmatch(rb"GX1 ([1-9][0-9]{0,9}) ([!-~]{1,96})\n", line)
        if not match or not last < int(match[1]) <= 4294967295:
            raise ValueError("invalid guest request")
        last = int(match[1])
        reply = handler(match[2], resolver)
        frame = b"GX1 " + match[1] + b" " + reply + b"\n"
        # QEMU's Windows stdio backend can overrun the emulated 16550.
        # Give each byte credit only after the guest has consumed it.
        for b in frame:
            vm.stdin.write(bytes([b]))
            vm.stdin.flush()
            ack = vm.stdout.read(1)
            if not ack:
                return
            if ack != (b"!" if b == 10 else b"+"):
                raise ValueError("guest transfer failed")
        if delivered is not None:
            delivered.set()


def machine(resolver):
    qemu = ROOT / ".tools/qemu/qemu-system-x86_64.exe"
    if not qemu.is_file() or not (ROOT / "target/aether/aether.img").is_file():
        raise FileNotFoundError("Run setup.ps1 -Headless first")
    return [str(qemu), "-machine", "pc", "-accel", "tcg", "-smp", "1", "-m", "4096M",
            "-vga", "std", "-rtc","base=localtime", "-fw_cfg", "name=opt/aether/display,string=" + RESOLVERS[resolver],
            "-nic", "none", "-monitor", "none", "-parallel", "none", "-no-reboot",
            "-serial", "null", "-serial", "stdio", "-drive",
            "file=target/aether/aether.img,format=raw,if=ide,snapshot=on"]


def launch(resolver):
    if resolver not in RESOLVERS:
        raise ValueError("Unknown DNS choice")
    child("network.py", "check", b"", 5)
    args = machine(resolver) + ["-display", "gtk,zoom-to-fit=off", "-name", "Aether OS - Gxsink Reader"]
    with subprocess.Popen(args, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          creationflags=subprocess.CREATE_NO_WINDOW) as vm:
        try:
            bridge(vm, resolver)
        except (ValueError, OSError):
            print("Reader transport stopped. Close the VM to restart.", file=sys.stderr)
        try:
            return vm.wait()
        finally:
            if vm.poll() is None:
                vm.kill()


if __name__ == "__main__":
    sys.exit(launch(sys.argv[1]))
