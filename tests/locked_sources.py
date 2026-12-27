"""Offline Cargo.lock verification. Run after cargo fetch --locked."""
from hashlib import sha256
from pathlib import Path
import tarfile
import tomllib

root = Path(__file__).resolve().parents[1]
registry = root / ".tools/cargo/registry"
packages = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf8"))["package"]
count = files = 0
for package in packages:
    if "source" not in package:
        continue
    if package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
        raise ValueError("unexpected registry")
    label = package["name"] + "-" + package["version"]
    paths = list((registry / "cache").glob("*/" + label + ".crate"))
    if len(paths) != 1:
        raise ValueError("expected one cached archive for " + label)
    archive = paths[0]
    if sha256(archive.read_bytes()).hexdigest() != package["checksum"]:
        raise ValueError("archive mismatch " + label)
    count += 1
    # Compare each file supplied by the package, including its build script.
    source = registry / "src" / archive.parent.name
    with tarfile.open(archive, "r:gz") as bundle:
        for entry in bundle:
            if entry.isdir():
                continue
            local = (source / entry.name).resolve()
            if not entry.isfile() or not local.is_relative_to((source / label).resolve()):
                raise ValueError("unexpected archive path " + entry.name)
            if local.read_bytes() != bundle.extractfile(entry).read():
                raise ValueError("source mismatch " + entry.name)
            files += 1
if not count or not files:
    raise RuntimeError("no cached sources")
print(f"PASS {count} locked archives and {files} packaged files")
