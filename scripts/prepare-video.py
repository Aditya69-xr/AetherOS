"""Adapt the pinned VP8 crate for alloc without editing the Cargo registry."""
import hashlib
from pathlib import Path
import tarfile

root = Path(__file__).resolve().parents[1]
dest = root / "target/vp8"
dest.mkdir(parents=True, exist_ok=True)
archive = next((root / ".tools/cargo/registry/cache").glob("*/vp8-decoder-0.1.3.crate"))
if hashlib.sha256(archive.read_bytes()).hexdigest() != "7011d3a4631e53d8384affbae3a64d40434740d546ec618e31080eb433ebe3e0":
    raise ValueError("unexpected VP8 archive")

with tarfile.open(archive) as src:
    for entry in src:
        path = Path(entry.name)
        if path.parent != Path("vp8-decoder-0.1.3/src") or path.suffix != ".rs":
            continue
        code = src.extractfile(entry).read().decode("utf8")
        if path.name == "lib.rs":
            code = "\n".join(line for line in code.splitlines()
                             if not line.startswith(("//!", "#![deny(unsafe_code)]")))
        if path.name in ("decoder.rs", "ivf.rs"):
            for module in ("fmt", "mem", "error"):
                code = code.replace("std::" + module, "core::" + module)
        if path.name in ("decoder.rs", "frame.rs", "bool_encoder.rs"):
            code += "\nuse alloc::vec::Vec;\n"
        if path.name == "decoder.rs":
            code += "use alloc::boxed::Box;\n"
        (dest / path.name).write_text(code, encoding="utf8", newline="\n")
