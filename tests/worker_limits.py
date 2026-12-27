"""Exercise limits in a disposable Windows process, never the calling shell."""
from pathlib import Path
import runpy
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
if __name__ == "__main__" and sys.argv[1:] == ["--probe"]:
    restrict = runpy.run_path(str(root / "reader/worker.py"))["restrict"]
    restrict()
    try:
        bytearray(100 * 1024 * 1024)
    except MemoryError:
        pass
    else:
        raise AssertionError("memory limit missing")
    try:
        nested = subprocess.run([sys.executable, "-I", "-S", "-c", "pass"], timeout=5)
    except OSError:
        pass
    else:
        if nested.returncode == 0:
            raise AssertionError("child process ran")
    print("PASS worker memory and process limits")
elif __name__ == "__main__":
    subprocess.run([sys.executable, "-I", "-S", "-B", __file__, "--probe"], check=True, timeout=15)
    worker = runpy.run_path(str(root / "reader/launch.py"))["child"]
    worker("network.py", "check", b"", 6)
    page = worker("extract.py", "text/plain", b"https://example.com\n" + b"x"*524288, 6)
    assert page.startswith(b"example.com|xxx") and len(page) <= 4900
    try:
        worker("missing.py", "check", b"", 5)
    except subprocess.CalledProcessError as exc:
        assert exc.returncode == 2
    else:
        raise AssertionError("unexpected worker")
    print("PASS TLS setup, maximum input and blocked unknown worker")
