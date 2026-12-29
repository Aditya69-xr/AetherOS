"""Verify pinned Micro QuickJS inputs and optionally reproduce its bindings."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess

cli = argparse.ArgumentParser()
cli.add_argument("--bindings", action="store_true")
args = cli.parse_args()
root = Path(__file__).resolve().parents[1]
os.chdir(root)
src = Path("vendor/mquickjs")
out = Path("crates/gx-js")
manifest = Path("scripts/mquickjs.sha256").read_text().splitlines()
inputs = set(src.iterdir()) | set(out.glob("*.h"))
for line in manifest:
    digest, name = line.split("  ")
    path = Path(name)
    if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise SystemExit(f"Micro QuickJS checksum mismatch for {path}")
    inputs.remove(path)
if inputs:
    raise SystemExit(f"Unexpected files {inputs}")
print("PASS Micro QuickJS inputs", len(manifest))

if args.bindings:
    work = Path("target/js-generator")
    work.mkdir(parents=True, exist_ok=True)
    raw = (src / "mqjs_stdlib.c").read_text()
    start = raw.index('    JS_CFUNC_DEF("print"')
    raw = raw[:start] + raw[raw.index("    JS_PROP_END,", start):]
    omit = ('JS_CFUNC_DEF("random"', 'JS_CFUNC_DEF("now"', 'JS_PROP_CLASS_DEF("Date"',
            'JS_PROP_CLASS_DEF("console"', 'JS_PROP_CLASS_DEF("performance"')
    restricted = "".join(s for s in raw.splitlines(True) if not s.strip().startswith(omit))
    generator = work / "restricted.c"
    generator.write_bytes(restricted.encode())
    exe = work / "limited.exe"
    for kind in ("global", "local"):
        os.environ[f"ZIG_{kind.upper()}_CACHE_DIR"] = str(root / "target" / ("zig-" + kind))
    subprocess.run([".tools/zig/ziglang/zig.exe", "cc", "-target", "x86_64-windows-gnu",
                    "-O1", "-Ivendor/mquickjs", generator, src / "mquickjs_build.c",
                    "-o", exe], check=True)
    for name, flags in (("mquickjs_atom.h", ["-a"]), ("mqjs_stdlib.h", [])):
        actual = subprocess.check_output([exe, *flags], text=True)
        if actual != (out / name).read_text():
            raise SystemExit(f"Generated {name} differs")
    print("PASS regenerated restricted bindings")
