"""Check a locally built VirtualBox SATA archive before registering the VM."""
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import re
import sys


def require(condition):
    if not condition:
        raise ValueError("unexpected portable guest contents or host integration")


def inspect(xml):
    machine = ET.fromstring(xml).find("{*}Machine")
    require(machine is not None and "stateFile" not in machine.attrib)
    for node in machine.iter():
        tag = node.tag.split("}")[-1]
        require(tag not in {"SharedFolder", "Snapshot", "Forwarding", "USBDeviceFilter"})
        if tag in {"Clipboard", "DragAndDrop"}:
            require(node.get("mode", "Disabled") == "Disabled")
        if tag in {"RemoteDisplay", "Recording", "LPT", "AudioAdapter"}:
            require(node.get("enabled", "false") == "false")
        require(node.get("trace", "false") == "false")
        require(not any(re.search(r"[a-zA-Z]:[\\/]", v) for v in node.attrib.values()))
    disks = machine.findall(".//{*}HardDisk")
    require(len(disks) == 1 and disks[0].get("location") == "boot.vdi")
    ports = machine.findall(".//{*}UART/{*}Port")
    require(len(ports) == 1 and ports[0].get("hostMode") == "Disconnected")
    adapters = machine.findall(".//{*}Network/{*}Adapter")
    require(len(adapters) == 1 and adapters[0].get("enabled") == "true")
    require([node.tag.split("}")[-1] for node in adapters[0]] == ["NAT"])


def verify(path):
    with ZipFile(path) as archive:
        names = archive.namelist()
        require(len(names) == len(set(n.casefold() for n in names)))
        configs = [n for n in names if re.fullmatch(r"Aether Native [0-9A-F]{10}\.vbox", n)]
        require(len(configs) == 1)
        required = {configs[0], "START-HERE.txt", "boot.vdi"}
        require(required.issubset(names))
        for n in set(names)-required:
            require(n.startswith("licenses/") and ".." not in n and "\\" not in n and ":" not in n)
            require(n.endswith("/") or re.fullmatch(r"(?:LICENSE|NOTICE|(?:JetBrainsMono-)?OFL)[\w.-]*", Path(n).name))
        require(archive.testzip() is None)
        xml = archive.read(configs[0])
        inspect(xml)
        for old, new in [(b"Disconnected", b"HostPipe"), (b"<NAT/>", b"<BridgedInterface/>"),
                         (b"<Hardware>", b'<Hardware><SharedFolder name="test"/>'),
                         (b"<Hardware>", b'<Hardware><Adapter trace="true"/>'),
                         (b"boot.vdi", b"C:/external.vdi")]:
            require(old in xml)
            try:
                inspect(xml.replace(old, new))
            except ValueError:
                continue
            raise RuntimeError("accepted unsafe fixture")
    print("PASS portable archive contents and five host integration negative controls")


if __name__ == "__main__":
    verify(sys.argv[1])
