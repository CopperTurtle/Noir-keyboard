"""Print where each thread of a running 32-bit process is stuck: EIP plus return addresses into the exe.

Read-only: attaches to an already running process, suspends each thread for a moment to read its
context, resumes it. Does not start, kill or modify the process, and sends nothing to any device.

    python tools/hangstack.py "Noir x Yunzii IF98 Pro Driver.exe"
"""
import ctypes as C
import ctypes.wintypes as W
import struct
import sys

k = C.WinDLL("kernel32", use_last_error=True)
ps = C.WinDLL("psapi")


class PE32(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("th32ProcessID", W.DWORD),
                ("th32DefaultHeapID", C.c_void_p), ("th32ModuleID", W.DWORD), ("cntThreads", W.DWORD),
                ("th32ParentProcessID", W.DWORD), ("pcPriClassBase", W.LONG), ("dwFlags", W.DWORD),
                ("szExeFile", C.c_wchar * 260)]


class TE32(C.Structure):
    _fields_ = [("dwSize", W.DWORD), ("cntUsage", W.DWORD), ("th32ThreadID", W.DWORD),
                ("th32OwnerProcessID", W.DWORD), ("tpBasePri", W.LONG), ("tpDeltaPri", W.LONG),
                ("dwFlags", W.DWORD)]


def find_pid(name):
    snap = k.CreateToolhelp32Snapshot(2, 0)
    pe = PE32(dwSize=C.sizeof(PE32))
    ok = k.Process32FirstW(snap, C.byref(pe))
    while ok:
        if pe.szExeFile.lower() == name.lower():
            return pe.th32ProcessID
        ok = k.Process32NextW(snap, C.byref(pe))
    return None


def main():
    name = sys.argv[1] if len(sys.argv) > 1 else "Noir x Yunzii IF98 Pro Driver.exe"
    pid = find_pid(name)
    if not pid:
        sys.exit(f"{name} is not running")
    hp = k.OpenProcess(0x0410, False, pid)  # QUERY_INFORMATION | VM_READ
    mods = (W.HMODULE * 1)()
    need = W.DWORD()
    ps.EnumProcessModulesEx(hp, mods, C.sizeof(mods), C.byref(need), 1)  # LIST_MODULES_32BIT
    base = mods[0] or 0x400000
    lo, hi = base, base + 0x130000
    admin = C.windll.shell32.IsUserAnAdmin()
    print(f"pid {pid}, exe base {base:#x} (addresses below are rebased to 0x400000), admin={bool(admin)}")
    snap = k.CreateToolhelp32Snapshot(4, 0)
    te = TE32(dwSize=C.sizeof(TE32))
    ctx = (C.c_ubyte * 0x2CC)()
    ok = k.Thread32First(snap, C.byref(te))
    while ok:
        if te.th32OwnerProcessID == pid:
            ht = k.OpenThread(0x004A, False, te.th32ThreadID)  # SUSPEND_RESUME | GET_CONTEXT | QUERY_INFORMATION
            if not ht:
                print(f"tid {te.th32ThreadID:6} OpenThread failed, error {C.get_last_error()}")
            elif k.Wow64SuspendThread(ht) == 0xFFFFFFFF:
                print(f"tid {te.th32ThreadID:6} Wow64SuspendThread failed, error {C.get_last_error()}")
            else:
                struct.pack_into("<I", ctx, 0, 0x10007)  # WOW64_CONTEXT_FULL
                got = k.Wow64GetThreadContext(ht, ctx)
                err = C.get_last_error()
                k.ResumeThread(ht)
                if not got:
                    print(f"tid {te.th32ThreadID:6} Wow64GetThreadContext failed, error {err}")
                else:
                    eip = struct.unpack_from("<I", ctx, 0xB8)[0]
                    esp = struct.unpack_from("<I", ctx, 0xC4)[0]
                    buf = (C.c_ubyte * 0x4000)()
                    rd = C.c_size_t()
                    k.ReadProcessMemory(hp, C.c_void_p(esp), buf, 0x4000, C.byref(rd))
                    rets = [v for v in struct.unpack_from(f"<{rd.value // 4}I", buf) if lo <= v < hi][:12]
                    rb = lambda v: v - base + 0x400000
                    where = f"{rb(eip):#x} (exe)" if lo <= eip < hi else f"{eip:#x}"
                    print(f"tid {te.th32ThreadID:6} eip {where:22} exe-rets {' '.join(f'{rb(v):#x}' for v in rets)}")
            if ht:
                k.CloseHandle(ht)
        ok = k.Thread32Next(snap, C.byref(te))


if __name__ == "__main__":
    main()
