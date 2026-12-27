"""Explicit live integration test. Use a powered-off Reader instance only."""
import runpy
from pathlib import Path
import threading
import time
import traceback
import sys

root=Path(__file__).resolve().parents[1]
vb=runpy.run_path(str(root/"reader/virtualbox.py"))
manage=vb["manage"]
vm=vb["prepare"]()
started=threading.Event()
ready=threading.Event()
delivered=threading.Event()
youtube = "--youtube" in sys.argv
address = "www.youtube.com/embed/jNQXAC9IVRw" if youtube else "example.com"
typed = "yt jNQXAC9IVRw" if youtube else address
expected = ("https://" + address).encode("ascii")
marker = b"|Me at the zoo|YouTube preview" if youtube else b"|Example Domain|"
seen=[]
timing=[]
failures=[]
output=root/"target/vbox"
output.mkdir(parents=True,exist_ok=True)


def request(url, provider):
    seen.append(url)
    if seen != [expected]:
        return b"DENIED"
    if "--fixture" in sys.argv:
        result=b"TLSv1.3|Example Domain|" + b"Local test document. "*220
    else:
        result=vb["READER"]["document"](url,provider)
    if result.startswith(b"TLSv1.") and marker in result:
        timing.append((time.perf_counter(), len(result)))
        ready.set()
    return result


def start():
    try:
        vb["serve"](vm,"cloudflare",True,request,delivered,started)
    except BrokenPipeError:
        pass
    except Exception as error:
        traceback.print_exc()
        failures.append(error)


def control(*args):
    manage("controlvm",vm,*args)


def screen(name):
    control("screenshotpng",str(output/(name+".png")))


thread=threading.Thread(target=start,daemon=True)
thread.start()
try:
    while not started.wait(.5):
        if failures:
            raise RuntimeError("startup failed")
    time.sleep(6)
    screen("reader-start")
    assert not failures and not seen
    control("keyboardputscancode","1d","26","a6","9d")
    time.sleep(.45)
    control("keyboardputstring",typed)
    time.sleep(.7)
    screen("reader-typed")
    assert not seen
    control("keyboardputscancode","1c","9c")
    if not ready.wait(18) or not delivered.wait(25):
        screen("reader-error")
        raise RuntimeError(f"Page unavailable. Requests={len(seen)}")
    print("Reply", timing[0][1], "bytes in", round((time.perf_counter()-timing[0][0])*1000, 1), "ms")
    time.sleep(.8)
    screen("youtube-preview" if youtube else "reader-live")
    control("keyboardputscancode","02","82")
    time.sleep(.4)
    assert not failures and seen==[expected]
    print("PASS VirtualBox", "fixture" if "--fixture" in sys.argv else "live", marker, "acknowledged by guest, no extra requests")
finally:
    if started.is_set() and 'VMState="running"' in manage("showvminfo",vm,"--machinereadable"):
        control("poweroff")
    thread.join(3)
