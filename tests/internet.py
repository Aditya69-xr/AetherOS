"""Two live guest navigations. No Windows networking helper or COM2."""
import os
import sys
uefi="--uefi" in sys.argv
expired="--expired" in sys.argv
google="--google" in sys.argv
import hashlib
import subprocess
import time
import uuid
from pathlib import Path

root=Path(__file__).resolve().parents[1]
exe=Path(os.environ["ProgramFiles"])/"Oracle/VirtualBox/VBoxManage.exe"
img=root/"target/internet/target/aether"/("aether-uefi.img" if uefi else "aether.img")
name="Gxsink Native - "+hashlib.sha256(img.read_bytes()).hexdigest()[:10].upper()
out=root/"target/internet"/uuid.uuid4().hex
out.mkdir()
print(out,flush=True)
log=out/"status.log"
trace=out/"traffic.pcap"
subprocess.run(["powershell.exe","-NoProfile","-File",root/"scripts/virtualbox.ps1","-Internet","-PrepareOnly",*(["-Uefi"] if uefi else [])],check=True,env={k:v for k,v in os.environ.items() if k.upper()!="PSMODULEPATH"})
vm=str(uuid.UUID((root/"virtual-machines"/name/"machine.id").read_text().strip()))
def manage(cmd,*args):
    return subprocess.run([exe,cmd,vm,*args],text=True,stdout=subprocess.PIPE,check=True,timeout=90).stdout
def wait(token,count=1):
    end=time.monotonic()+46
    while time.monotonic()<end:
        data=log.read_bytes() if log.exists() else b""
        if expired and token==b"NET_ERROR CERT" and token in data:
            print("PASS certificate rejected",flush=True)
            return
        if b"FAIL" in data or b"NET_ERROR" in data or b"NET_DISABLED" in data:
            break
        if data.count(token)>=count:
            print(token,count,flush=True)
            return
        time.sleep(.1)
    raise RuntimeError(data[-550:])
def control(*args):
    manage("controlvm",*args)
    time.sleep(.35)
info=manage("showvminfo","--machinereadable").splitlines()
if 'VMState="poweroff"' not in info or 'uart2="off"' not in info:
    raise RuntimeError("Dedicated cold guest required")
started=False
try:
    manage("modifyvm","--uartmode1","file",log,"--nic-trace-file1",trace,"--nic-trace1","on")
    if expired:
        manage("modifyvm","--firmware-system-time-offset","315360000000")
    manage("startvm","--type","headless")
    started=True
    wait(b"AETHER_READY")
    if google:
        control("keyboardputscancode","1d","20","a0","9d")
    control("screenshotpng",out/"start.png")
    if uefi and not expired:
        control("keyboardputscancode","1d","32","b2","9d")
        wait(b"VIDEO_DONE")
        if b"VIDEO_REAP_OK" not in log.read_bytes(): raise RuntimeError("decoder leak")
        control("keyboardputscancode","01","81")
        if trace.stat().st_size>44: raise RuntimeError("unexpected local playback traffic")
        print("PASS guest VP8 playback without network traffic",flush=True)
    # Numeric destinations must not get DNS, ARP or TCP traffic.
    control("keyboardputscancode","1d","26","a6","9d")
    control("keyboardputstring","127.0.0.1")
    control("keyboardputscancode","1c","9c")
    if trace.stat().st_size>44: raise RuntimeError("traffic before navigation")
    for index,(address,shot) in enumerate([("example.com","example"),("yt jNQXAC9IVRw","youtube")]):
        control("keyboardputscancode","1d","26","a6","9d")
        control("keyboardputstring",address)
        if index==0 and trace.stat().st_size>44: raise RuntimeError("traffic while typing")
        if log.read_bytes().count(b"NATIVE_HTTPS_OK")!=index: raise RuntimeError("automatic navigation")
        control("keyboardputscancode","1c","9c")
        if expired:
            wait(b"NET_ERROR CERT")
            if b"DOH_OK" in log.read_bytes(): raise RuntimeError("accepted bad clock")
            break
        wait(b"NATIVE_HTTPS_OK",index+1)
        time.sleep(.6)
        control("screenshotpng",out/(shot+".png"))
    if not expired:
        control("keyboardputscancode","1d","17","97","9d")
        control("screenshotpng",out/"inspect.png")
        control("keyboardputscancode","38","11","91","b8")
        control("keyboardputscancode","38","14","94","b8")
        control("keyboardputstring","net")
        control("keyboardputscancode","1c","9c")
        time.sleep(.5)
        control("screenshotpng",out/"network.png")
        print("PASS two guest HTTPS requests",flush=True)
finally:
    if started and 'VMState="running"' in manage("showvminfo","--machinereadable"):
        manage("controlvm","poweroff")
    if expired:
        manage("modifyvm","--firmware-system-time-offset","0")
    manage("modifyvm","--uartmode1","disconnected","--nic-trace1","off","--nic-trace-file1","")


import runpy
verify=runpy.run_path(str(root/"tests/native_capture.py"))["verify"]
verify(trace.read_bytes(),expired,google)
events=log.read_bytes().splitlines()
expected=1 if expired else 4
if events.count(b"TLS_REAP_OK")!=expected or b"TLS_FRAME_DELTA" in events:
    raise RuntimeError("Incorrect TLS process lifetime or leaked frames")
if events.count(b"TCP_REAP_OK")!=expected or b"TCP_FRAME_DELTA" in events:
    raise RuntimeError("Incorrect TCP process lifetime or leaked frames")
print("PASS",expected,"TLS and TCP worker pairs returned all frames")
