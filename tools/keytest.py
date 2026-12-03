"""Read-only key event viewer (Windows). Prints what each key press sends to the host.

Usage:  python tools/keytest.py [--seconds N]
Press keys; each key-down prints its virtual-key code, name, scan code and extended flag.
Press Esc (or wait N seconds, default 120) to quit.

Safety: this only listens to keyboard events on this PC (low-level hook, events are passed on unchanged).
It sends nothing to the keyboard and does not touch the device or its memory.
"""
import argparse
import ctypes
import ctypes.wintypes as wt
import sys
import threading

WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN, WM_QUIT = 13, 0x0100, 0x0104, 0x0012
LLKHF_EXTENDED = 0x01
VK_ESCAPE = 0x1B

# Keys of interest for the level1.json drift check (docs/findings-log.md).
NAMES = {0x24: "HOME", 0x23: "END", 0x21: "PGUP", 0x22: "PGDN", 0x2E: "DELETE", 0x2D: "INSERT",
         0x2C: "PRINTSCREEN", 0x6F: "KEYPAD /", 0x6A: "KEYPAD *", 0x6D: "KEYPAD -", 0x6B: "KEYPAD +",
         0x90: "NUMLOCK", 0x0D: "ENTER", 0x1B: "ESC", 0x25: "LEFT", 0x26: "UP", 0x27: "RIGHT", 0x28: "DOWN"}


class KBDLLHOOKSTRUCT(ctypes.Structure):
    _fields_ = [("vkCode", wt.DWORD), ("scanCode", wt.DWORD), ("flags", wt.DWORD),
                ("time", wt.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


def vk_name(vk):
    if vk in NAMES:
        return NAMES[vk]
    if 0x30 <= vk <= 0x5A:
        return chr(vk)
    if 0x70 <= vk <= 0x87:
        return f"F{vk - 0x6F}"
    if 0x60 <= vk <= 0x69:
        return f"KEYPAD {vk - 0x60}"
    return "?"


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seconds", type=float, default=120, help="quit after this many seconds")
    args = ap.parse_args()

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    HOOKPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, ctypes.c_int, wt.WPARAM, wt.LPARAM)
    user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wt.HINSTANCE, wt.DWORD]
    user32.SetWindowsHookExW.restype = wt.HHOOK
    user32.CallNextHookEx.argtypes = [wt.HHOOK, ctypes.c_int, wt.WPARAM, wt.LPARAM]
    user32.CallNextHookEx.restype = ctypes.c_ssize_t
    user32.PostThreadMessageW.argtypes = [wt.DWORD, wt.UINT, wt.WPARAM, wt.LPARAM]
    kernel32.GetModuleHandleW.restype = wt.HMODULE
    thread_id = kernel32.GetCurrentThreadId()

    @HOOKPROC
    def proc(code, wparam, lparam):
        if code >= 0 and wparam in (WM_KEYDOWN, WM_SYSKEYDOWN):
            k = ctypes.cast(lparam, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
            ext = "E0 " if k.flags & LLKHF_EXTENDED else "   "
            print(f"vk 0x{k.vkCode:02X}  {vk_name(k.vkCode):<12} scan {ext}0x{k.scanCode:02X}", flush=True)
            if k.vkCode == VK_ESCAPE:
                user32.PostThreadMessageW(thread_id, WM_QUIT, 0, 0)
        return user32.CallNextHookEx(None, code, wparam, lparam)  # pass every event on unchanged

    hook = user32.SetWindowsHookExW(WH_KEYBOARD_LL, proc, kernel32.GetModuleHandleW(None), 0)
    if not hook:
        sys.exit(f"SetWindowsHookExW failed, error {ctypes.get_last_error()}")
    timer = threading.Timer(args.seconds, lambda: user32.PostThreadMessageW(thread_id, WM_QUIT, 0, 0))
    timer.start()
    print(f"Listening (read-only). Press keys; Esc or {args.seconds:g}s to quit.", flush=True)
    try:
        msg = wt.MSG()
        while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            pass
    finally:
        timer.cancel()
        user32.UnhookWindowsHookEx(hook)
    print("Stopped.")


if __name__ == "__main__":
    main()
