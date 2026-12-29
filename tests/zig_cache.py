"""Reject stale build inputs using a disposable, non-executable fixture."""
from hashlib import sha256
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
from zipfile import ZipFile

check = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scripts/verify-zig.py"))["check"]
with TemporaryDirectory() as temp:
    base = Path(temp)
    wheel = base / "test.zip"
    with ZipFile(wheel, "w") as archive:
        archive.writestr("ziglang/zig.exe", b"test")
        archive.writestr("ziglang/lib/header.h", b"sample")
    with ZipFile(wheel) as archive:
        archive.extractall(base)
    pin = sha256(wheel.read_bytes()).hexdigest()
    assert check(wheel, base, pin) == 2
    for name, data in [("zig.exe", b"edit"), ("lib/header.h", None), ("lib/extra.h", b"unknown")]:
        path = base / "ziglang" / name
        previous = path.read_bytes() if path.exists() else None
        if data is None:
            path.unlink()
        else:
            path.write_bytes(data)
        try:
            check(wheel, base, pin)
        except ValueError:
            pass
        else:
            raise AssertionError(name)
        if previous is None:
            path.unlink()
        else:
            path.write_bytes(previous)
    print("PASS modified compiler, missing header and added include rejected")
