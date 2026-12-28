"""Two live guest navigations. No Windows networking helper or COM2."""
import os
import sys
uefi="--uefi" in sys.argv
expired="--expired" in sys.argv
google="--google" in sys.argv
cancel="--cancel" in sys.argv
if cancel and (not uefi or google or expired):
    raise ValueError("Use --uefi --cancel with the dedicated lab image")
import hashlib
import subprocess
import time
import uuid
from pathlib import Path

root=Path(__file__).resolve().parents[1]
exe=Path(os.environ["ProgramFiles"])/"Oracle/VirtualBox/VBoxManage.exe"
profile=root/"target"/("cancel-lab" if cancel else "internet")
img=profile/"target/aether"/("aether-uefi.img" if uefi else "aether.img")
name=("Gxsink Cancel Lab - " if cancel else "Gxsink Native - ")+hashlib.sha256(img.read_bytes()).hexdigest()[:10].upper()
out=profile/uuid.uuid4().hex
out.mkdir()
print(out,flush=True)
log=out/"status.log"
trace=out/"traffic.pcap"
subprocess.run(["powershell.exe","-NoProfile","-File",root/"scripts/virtualbox.ps1","-Internet","-PrepareOnly",*(["-Uefi"] if uefi else []),*(["-CancelLab"] if cancel else [])],check=True,env={k:v for k,v in os.environ.items() if k.upper()!="PSMODULEPATH"})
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
    if b"UI_RING3_OK" not in log.read_bytes():raise RuntimeError("Missing user desktop")
    if google:
        control("keyboardputscancode","1d","20","a0","9d")
    control("screenshotpng",out/"start.png")
    if uefi and not expired and not cancel:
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
    if cancel:
        # Stop after ClientHello on a real DoH connection. Exercise tab close,
        # Esc and the privacy switch. A subsequent normal load must succeed.
        for i,keys in enumerate(["1d 11 91 9d","01 81","38 19 99 b8"],1):
            control("keyboardputscancode","1d","26","a6","9d")
            control("keyboardputstring","example.org")
            control("keyboardputscancode","1c","9c")
            wait(b"LAB_HANDSHAKE_HELD",i)
            control("keyboardputscancode",*keys.split())
            wait(b"LAB_REQUEST_CANCELLED",i)
            data=log.read_bytes()
            if (data.count(b"TLS_REAP_OK")!=i or data.count(b"TCP_REAP_OK")!=i
                    or b"DOH_OK" in data or b"NATIVE_HTTPS_OK" in data):
                raise RuntimeError("cancelled request completed or leaked a worker")
            if i==3:
                control("keyboardputscancode","01","81")
            if i!=2:
                control("keyboardputscancode","38","22","a2","b8")
        print("PASS tab close, Escape and privacy during resolver handshake",flush=True)
    for index,(address,shot) in enumerate([("example.com","example"),("yt jNQXAC9IVRw","youtube")]):
        control("keyboardputscancode","1d","26","a6","9d")
        control("keyboardputstring",address)
        if index==0 and not cancel and trace.stat().st_size>44: raise RuntimeError("traffic while typing")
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
        if cancel or uefi:
            for command in ("echo alpha beta > /tmp/count","wc /tmp/count"):
                control("keyboardputstring",command)
                control("keyboardputscancode","1c","9c")
            control("screenshotpng",out/"terminal.png")
        print("PASS two guest HTTPS requests",flush=True)
        if uefi:
            control("keyboardputscancode","38","2e","ae","b8")
            wait(b"CALC_RING3_OK")
            control("keyboardputstring","123-7")
            control("keyboardputscancode","1c","9c")
            control("screenshotpng",out/"calculator.png")
            if cancel:
                control("keyboardputscancode","44","c4")
                wait(b"CALC_DENIED")
                wait(b"CALC_REAP_OK")
                control("keyboardputstring","42")
                wait(b"CALC_RING3_OK",2)
                control("screenshotpng",out/"calc-recovered.png")
            control("keyboardputscancode","01","81")
            wait(b"CALC_REAP_OK",2 if cancel else 1)
            if b"UI_REAP_OK" in log.read_bytes():
                raise RuntimeError("calculator stopped desktop")
            print("PASS calculator lifecycle and desktop survival",flush=True)
        if cancel:
            # A test-only F12 faults the user desktop during a live VP8 session.
            control("keyboardputscancode","38","22","a2","b8")
            control("keyboardputscancode","1d","32","b2","9d")
            wait(b"VIDEO_STARTED")
            control("keyboardputscancode","58","d8")
            wait(b"UI_REAP_OK UI trap")
            wait(b"AETHER_READY",2)
            events=log.read_bytes()
            if events.count(b"UI_RING3_OK")!=2 or b"VIDEO_REAP_OK" not in events:
                raise RuntimeError("desktop recovery failure")
            control("keyboardputscancode","1d","26","a6","9d")
            control("keyboardputstring","recovered")
            control("screenshotpng",out/"recovered.png")
            print("PASS user desktop trap, video revocation, memory recovery and restart",flush=True)
            control("keyboardputscancode","57","d7")
            wait(b"UI_REAP_OK UI permission")
            wait(b"AETHER_READY",3)
            print("PASS denied ungranted navigation and recovered",flush=True)
        elif b"UI_REAP_OK" in log.read_bytes():
            raise RuntimeError("unexpected desktop restart")
        if uefi:
            # The privacy panel must require confirmation. Two consecutive
            # resets after two faults also exercise the independent crash cap.
            initial=3 if cancel else 1
            def arm():
                control("keyboardputscancode","38","19","99","b8")
                control("keyboardputscancode","1d","2a","2d","ad","aa","9d")
            arm()
            control("keyboardputscancode","01","81")
            if b"UI_RESET_OK" in log.read_bytes():
                raise RuntimeError("reset without confirmation")
            for n in (1,2):
                arm()
                if n==1:
                    control("screenshotpng",out/"privacy.png")
                control("keyboardputscancode","1c","9c")
                wait(b"UI_RESET_OK",n)
                wait(b"AETHER_READY",initial+n)
            events=log.read_bytes()
            if (events.count(b"UI_RING3_OK")!=initial+2 or events.count(b"UI_REAP_OK")!=initial-1
                    or events.count(b"NATIVE_HTTPS_OK")!=2):
                raise RuntimeError("unexpected restart or navigation")
            control("screenshotpng",out/"reset.png")
            print("PASS cancelled reset and two confirmed fresh desktops",flush=True)
finally:
    if started and 'VMState="running"' in manage("showvminfo","--machinereadable"):
        manage("controlvm","poweroff")
    if expired:
        manage("modifyvm","--firmware-system-time-offset","0")
    manage("modifyvm","--uartmode1","disconnected","--nic-trace1","off","--nic-trace-file1","")


import runpy
capture=runpy.run_path(str(root/"tests/native_capture.py"))
capture["verify_diagnostics"](log.read_bytes())
capture["verify"](trace.read_bytes(),expired,google,cancel)
events=log.read_bytes().splitlines()
expected=1 if expired else 7 if cancel else 4
if events.count(b"TLS_REAP_OK")!=expected or b"TLS_FRAME_DELTA" in events:
    raise RuntimeError("Incorrect TLS process lifetime or leaked frames")
if events.count(b"TCP_REAP_OK")!=expected or b"TCP_FRAME_DELTA" in events:
    raise RuntimeError("Incorrect TCP process lifetime or leaked frames")
print("PASS",expected,"TLS and TCP worker pairs returned all frames")
