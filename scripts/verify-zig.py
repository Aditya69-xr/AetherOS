"""Check the actual compiler and headers against the pinned Zig wheel."""
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile
import os

PIN = "e4f7e089a44d5ce34181853a90cdb8456e63c6640f5d44b844a117055326c375"


def digest(stream):
    result = sha256()
    for block in iter(lambda: stream.read(1024 * 1024), b""):
        result.update(block)
    return result.digest()


def check(wheel, base, pin):
    with wheel.open("rb") as src:
        if digest(src).hex() != pin:
            raise ValueError("Zig wheel checksum mismatch")
        with ZipFile(src) as archive:
            files = {n for n in archive.namelist() if n.startswith("ziglang/") and not n.endswith("/")}
            if "ziglang/zig.exe" not in files:
                raise ValueError("missing compiler")
            count = len(files)
            for directory, dirs, names in os.walk(base / "ziglang"):
                parent = Path(directory)
                for path in [parent, *(parent / d for d in dirs)]:
                    if path.is_symlink() or getattr(path, "is_junction", lambda: False)():
                        raise ValueError(f"redirected directory {path}")
                for name in names:
                    path = parent / name
                    key = path.relative_to(base).as_posix()
                    if path.is_symlink() or key not in files:
                        raise ValueError(f"unexpected Zig input {key}")
                    with archive.open(key) as original, path.open("rb") as local:
                        if digest(original) != digest(local):
                            raise ValueError(f"Zig input mismatch {key}")
                    files.remove(key)
            if files:
                raise ValueError(f"missing Zig input {min(files)}")
            return count


if __name__ == "__main__":
    tools = Path(__file__).resolve().parents[1] / ".tools"
    n = check(tools / "ziglang-0.14.1-py3-none-win_amd64.whl", tools / "zig", PIN)
    print("PASS extracted Zig compiler and library files", n)
