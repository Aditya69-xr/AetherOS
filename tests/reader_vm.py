"""Windows-only end-to-end test with a local QMP pipe. Opt in via --live."""
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import sys
import threading
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
reader = runpy.run_path(str(ROOT / "reader/launch.py"))


def check(live, long_page=False, stress=False, endurance=False):
    stress = stress or endurance
    steps = 800 if endurance else 100
    if stress and live:
        raise ValueError("stress uses local fixtures only")
    pipe = "aether-" + uuid.uuid4().hex
    seen = []
    timing = []
    done = threading.Event()
    delivered=threading.Event()
    output = ROOT / "target/aether"
    prefix = "long" if long_page else ("live" if live else "fixture")
    address = "www.python.org" if long_page else "example.com"
    expected = ("https://" + address).encode()

    def handler(url, provider):
        seen.append(url)
        if stress:
            index = len(seen) - 1
            want = expected if index == 0 else expected + f"/{index}".encode()
            if url != want:
                return b"DENIED"
            payload = (b"TLSv1.3|Example Domain|" + b"Local test document. "*220 +
                       b"|" + expected + f"/{index+1}".encode())
            timing.append((time.perf_counter(), len(payload)))
            done.set()
            return payload
        if not live and url == expected + b"/two":
            return b"TLSv1.3|Second Page|Followed link."
        if url != expected:
            return b"DENIED"
        if live:
            payload = reader["document"](url, provider)
        else:
            payload = b"TLSv1.3|Example Domain|Local test document.|https://example.com/two"
        if not live:
            payload = payload.replace(b"Local test document.", b"Local test document. " * 220)
        timing.append((time.perf_counter(), len(payload)))
        if (long_page and payload.startswith(b"TLSv1.") and len(payload)>1000) or b"|Example Domain|" in payload:
            done.set()
        return payload

    args = reader["machine"]("cloudflare") + ["-display", "none", "-qmp", "pipe:" + pipe]
    # Test only. Wait for COM1 boot acknowledgement before injecting keys.
    # The user-facing launcher still discards this channel.
    boot = output / (pipe + ".log")
    args[args.index("null")] = "file:" + str(boot)
    vm = subprocess.Popen(args, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          creationflags=subprocess.CREATE_NO_WINDOW)
    guard = threading.Timer(2700 if endurance else 420 if stress else 115, vm.kill)
    guard.start()
    try:
        deadline = time.monotonic() + 12
        while True:
            try:
                stream = open("\\\\.\\pipe\\" + pipe, "r+b", buffering=0)
                break
            except OSError:
                if time.monotonic() > deadline or vm.poll() is not None:
                    raise
                time.sleep(.1)
        with stream:
            def request(cmd, **kwargs):
                stream.write(json.dumps(dict(execute=cmd, arguments=kwargs)).encode() + b"\n")
                while True:
                    response = json.loads(stream.readline())
                    if "event" not in response:
                        if "return" not in response:
                            raise RuntimeError(response)
                        return response["return"]

            def capture(name):
                dest = output / (prefix + "-" + name + ".png")
                request("screendump", filename=str(dest), format="png")

            def key(code):
                result = request("human-monitor-command", **{"command-line": "sendkey "+code+" 25"})
                if result:
                    raise RuntimeError(result)
                time.sleep(0.12)

            assert "QMP" in json.loads(stream.readline())
            request("qmp_capabilities")
            threading.Thread(target=reader["bridge"], args=(vm, "cloudflare", handler, delivered), daemon=True).start()
            deadline = time.monotonic() + 55
            while time.monotonic() < deadline:
                status = boot.read_bytes() if boot.exists() else b""
                if b"AETHER_FAIL" in status or vm.poll() is not None:
                    raise RuntimeError(f"guest boot failed {status[-256:]!r}")
                if b"AETHER_READY" in status:
                    break
                time.sleep(.2)
            else:
                raise TimeoutError(f"desktop not ready {status[-256:]!r}")
            capture("start")
            assert not seen
            key("ctrl-l")
            for ch in address:
                key("dot" if ch == "." else ch)
            capture("typed")
            assert not seen
            result = request("human-monitor-command", **{"command-line": "sendkey ret 25"})
            assert not result
            if not done.wait(19):
                capture("error")
                raise RuntimeError(f"reader did not get page, requests={len(seen)}")
            if not delivered.wait(22):
                capture("timeout")
                raise RuntimeError("guest failed to acknowledge page")
            print("First reply", timing[0][1], "bytes in",
                  round(1000*(time.perf_counter()-timing[0][0]),1), "ms", flush=True)
            time.sleep(.6)
            # Compare title ink to the known pixel bounds of Example Domain.
            ppm=output/(prefix+"-screen.ppm")
            request("screendump",filename=str(ppm),format="ppm")
            pixels=ppm.read_bytes().split(b"\n",3)[3]
            ppm.unlink()
            assert len(pixels)==1600*900*3
            title=b"".join(pixels[3*(1600*y+470):3*(1600*y+756)] for y in range(333,364))
            capture("page")
            # Golden RGB from the visually checked, offline Example Domain fixture.
            if not long_page:
                assert hashlib.sha256(title).hexdigest()=="4e7ffc6336ca8b280e8ec018b17cdc9fc5957eeea753edaa1f682b515ffb9735", hashlib.sha256(title).hexdigest()
            if stress:
                start = time.monotonic()
                for index in range(1, steps + 1):
                    delivered.clear()
                    key("1")
                    assert len(seen) == index
                    key("ret")
                    if not delivered.wait(10) or len(timing) != index + 1:
                        capture("stress-failure")
                        raise RuntimeError(f"missing document {index}, requests={len(seen)}")
                    # Let the previous repaint finish before selecting the next link.
                    time.sleep(.15)
                    if endurance:
                        time.sleep(max(0, start + 3 * index - time.monotonic()))
                    if index % 20 == 0:
                        print(index, "acknowledged navigations after",
                              round(time.monotonic()-start, 1), "seconds", flush=True)
                capture("stress-final")
                key("alt-w")
                key("alt-g")
                time.sleep(.5)
                assert len(seen) == steps + 1 and vm.poll() is None
                assert b"AETHER_FAIL" not in boot.read_bytes()
                print("PASS", steps + 1, "offline documents,", steps, "link navigations, no extra requests")
                return
            key("ctrl-t")
            key("ctrl-tab")
            time.sleep(.4)
            capture("tab-return")
            assert seen == [expected]
            key("1")
            capture("link")
            assert seen == [expected]
            if not live:
                delivered.clear()
                key("ret")
                assert delivered.wait(6)
                time.sleep(.6)
                capture("second")
                key("alt-b")
                time.sleep(.6)
                capture("back")
                key("alt-f")
                time.sleep(.4)
                capture("forward")
            key("alt-w")
            key("alt-g")
            time.sleep(0.6)
            capture("reopen")
            assert seen == ([expected] if live else [expected, expected + b"/two"])
            print("PASS", len(seen), "explicit requests, no requests on typing, link preview or reopening")
    finally:
        guard.cancel()
        vm.kill()
        vm.wait()
        boot.unlink(missing_ok=True)


if __name__ == "__main__":
    check("--live" in sys.argv, sys.argv[1:]==["--live","--long"], "--stress" in sys.argv, "--endurance" in sys.argv)
