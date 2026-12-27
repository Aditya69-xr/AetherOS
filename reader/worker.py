"""Windows resource limits for a single-use Reader worker.

The process joins a job before reading stdin or running a worker. The kernel
closes its non-inheritable job handle at process exit. No unrestricted retry.
"""
import ctypes as ct
from ctypes import wintypes as wt
from pathlib import Path
import runpy
import sys


class Basic(ct.Structure):
    _fields_ = [
        ("process_time", ct.c_int64), ("job_time", ct.c_int64),
        ("flags", wt.DWORD), ("min_working_set", ct.c_size_t),
        ("max_working_set", ct.c_size_t), ("active", wt.DWORD),
        ("affinity", ct.c_size_t), ("priority", wt.DWORD), ("scheduling", wt.DWORD),
    ]


class Extended(ct.Structure):
    _fields_ = [
        ("basic", Basic), ("io_counters", ct.c_uint64 * 6),
        ("process_memory", ct.c_size_t), ("job_memory", ct.c_size_t),
        ("peak_process", ct.c_size_t), ("peak_job", ct.c_size_t),
    ]


def restrict():
    kernel = ct.WinDLL("kernel32", use_last_error=True)
    create = kernel.CreateJobObjectW
    create.argtypes = [wt.LPVOID, wt.LPCWSTR]
    create.restype = wt.HANDLE
    configure = kernel.SetInformationJobObject
    configure.argtypes = [wt.HANDLE, ct.c_int, wt.LPVOID, wt.DWORD]
    configure.restype = wt.BOOL
    assign = kernel.AssignProcessToJobObject
    assign.argtypes = [wt.HANDLE, wt.HANDLE]
    assign.restype = wt.BOOL
    job = create(None, None)
    if not job:
        raise ct.WinError(ct.get_last_error())
    limits = Extended()
    # ACTIVE_PROCESS | PROCESS_MEMORY | KILL_ON_JOB_CLOSE
    limits.basic.flags = 0x8 | 0x100 | 0x2000
    limits.basic.active = 1
    limits.process_memory = 96 * 1024 * 1024
    # JobObjectExtendedLimitInformation and current-process pseudo handle.
    if not configure(job, 9, ct.byref(limits), ct.sizeof(limits)) or not assign(job, wt.HANDLE(-1)):
        raise ct.WinError(ct.get_last_error())
    # JobObjectBasicUIRestrictions. Deny clipboard access, cross-job UI
    # handles, desktop changes and system-wide UI operations.
    ui = wt.DWORD(0xff)
    if not configure(job, 4, ct.byref(ui), ct.sizeof(ui)):
        raise ct.WinError(ct.get_last_error())
    return job


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("network.py", "extract.py"):
        sys.exit(2)
    restrict()
    script = Path(__file__).with_name(sys.argv.pop(1))
    runpy.run_path(str(script), run_name="__main__")
