"""VirtualBox Reader. The only host channel is a fresh local COM2 pipe."""
import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import msvcrt
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time
from types import SimpleNamespace
import uuid

ROOT = Path(__file__).resolve().parents[1]
VBOX = Path(os.environ["ProgramFiles"], "Oracle", "VirtualBox")
READER = runpy.run_path(str(ROOT / "reader/launch.py"))
windows = ct.WinDLL("kernel32", use_last_error=True)


def api(name, result, *args):
    func = getattr(windows, name)
    func.argtypes = args
    func.restype = result
    return func


D, H, P = wt.DWORD, wt.HANDLE, ct.POINTER(wt.DWORD)
create = api("CreateNamedPipeW", H, wt.LPCWSTR, D, D, D, D, D, D, wt.LPVOID)
connect = api("ConnectNamedPipe", wt.BOOL, H, wt.LPVOID)
set_state = api("SetNamedPipeHandleState", wt.BOOL, H, P, P, P)
peer = api("GetNamedPipeClientProcessId", wt.BOOL, H, P)
open_process = api("OpenProcess", H, D, wt.BOOL, D)
query = api("QueryFullProcessImageNameW", wt.BOOL, H, D, wt.LPWSTR, P)
close = api("CloseHandle", wt.BOOL, H)


def manage(*args, timeout=45):
    return subprocess.run([str(VBOX / "VBoxManage.exe"), *args], cwd=ROOT, check=True,
                          stdout=subprocess.PIPE, timeout=timeout, encoding="utf8",
                          errors="replace", creationflags=subprocess.CREATE_NO_WINDOW).stdout


def prepare():
    subprocess.run(["powershell.exe", "-NoProfile", "-File", str(ROOT / "scripts/virtualbox.ps1"),
                    "-PrepareOnly", "-Reader"], cwd=ROOT, check=True, timeout=90,
                   env={k:v for k,v in os.environ.items() if k.upper()!="PSMODULEPATH"})
    digest = hashlib.sha256((ROOT / "target/aether/aether.img").read_bytes()).hexdigest()
    directory = ROOT / "virtual-machines" / ("Gxsink Reader - " + digest[:10].upper())
    vm = str(uuid.UUID((directory / "machine.id").read_text().strip()))
    info = manage("showvminfo", vm, "--machinereadable").splitlines()
    if 'VMState="poweroff"' not in info:
        raise RuntimeError("Power off the separate Reader VM before starting it.")
    # Never attach Reader to a persistent guest or extra media.
    drives = [line for line in info if line.startswith('"IDE-') and
              line.split('=')[0].strip('"').split('-')[1].isdigit() and
              not line.endswith('="none"')]
    if len(drives) != 1 or drives[0].replace("\\\\","\\") != f'"IDE-0-0"="{directory / "boot.vdi"}"':
        raise RuntimeError("Unexpected Reader media")
    if sum(x.startswith("storagecontrollername") for x in info) != 1:
        raise RuntimeError("Unexpected storage controller")
    return vm


def accept(handle, deadline):
    while not connect(handle, None):
        error = ct.get_last_error()
        if error == 535:  # already connected
            break
        if error != 536 or time.monotonic() >= deadline:
            raise ct.WinError(error)
        time.sleep(.025)
    pid = D()
    if not peer(handle, ct.byref(pid)):
        raise ct.WinError(ct.get_last_error())
    proc = open_process(0x1000, False, pid.value)
    if not proc:
        raise ct.WinError(ct.get_last_error())
    try:
        path = ct.create_unicode_buffer(32768)
        length = D(len(path))
        if not query(proc, 0, path, ct.byref(length)) or Path(path.value) not in (
                VBOX / "VirtualBoxVM.exe", VBOX / "VBoxHeadless.exe"):
            raise PermissionError("Unexpected pipe client")
    finally:
        close(proc)
    if not set_state(handle, ct.byref(D(0)), None, None):
        raise ct.WinError(ct.get_last_error())


def serve(vm, resolver, headless=False, handler=None, delivered=None, started=None):
    marker = READER["RESOLVERS"][resolver].encode()
    READER["child"]("network.py", "check", b"", 5)
    name = r"\\.\pipe\aether-" + uuid.uuid4().hex
    # Duplex, first-instance, byte stream, nonblocking accept, reject remote clients.
    handle = create(name, 3 | 0x80000, 1 | 8, 1, 8192, 8192, 0, None)
    if handle == H(-1).value:
        raise ct.WinError(ct.get_last_error())
    try:
        manage("modifyvm", vm, "--uart2", "0x2f8", "3", "--uartmode2", "client", name)
        manage("startvm", vm, "--type", "headless" if headless else "gui", timeout=75)
        if started is not None:
            started.set()
        accept(handle, time.monotonic() + 10)
        fd = msvcrt.open_osfhandle(handle, os.O_RDWR | os.O_BINARY)
        handle = None
        with os.fdopen(fd, "r+b", buffering=0) as channel:
            if channel.readline(8) != b"GX2\n":
                raise ValueError("Invalid Reader handshake")
            channel.write(marker)
            if channel.read(1) != b"!":
                raise ValueError("Reader handshake timed out")
            print("Reader ready", flush=True)
            endpoint = SimpleNamespace(stdin=channel, stdout=channel)
            READER["bridge"](endpoint, resolver, handler or READER["document"], delivered)
    finally:
        if handle is not None:
            close(handle)


if __name__ == "__main__":
    try:
        serve(prepare(), sys.argv[1])
    except BrokenPipeError:
        pass
