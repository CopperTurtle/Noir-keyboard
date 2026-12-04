"""Change the saved keyboard effect in the vendor app's Profiles/light.json (one number, nothing else).

The vendor app hangs on launch when the saved effect is 16 (Musical): its audio loop has no timeout
(docs/findings-log.md, 2026-12-04). Writes to Program Files, so run from an Administrator shell:

    python -I "E:\\Workspace\\Noir keyboard\\tools\\set_vendor_effect.py" 1

Make a backup first. Only the PC file changes; nothing is sent to the keyboard.
"""
import re
import sys

PATH = r"C:\Program Files (x86)\Noir x Yunzii IF98 Pro\Profiles\light.json"


def main():
    new = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    if not 0 <= new <= 17:
        sys.exit("effect must be 0..17")
    raw = open(PATH, "rb").read()
    m = re.search(rb'("effect":\s*)(\d+)', raw)
    if not m:
        sys.exit('"effect" not found; file left unchanged')
    old = int(m.group(2))
    out = raw[: m.start(2)] + str(new).encode() + raw[m.end(2):]
    open(PATH, "wb").write(out)
    print(f"OK: effect {old} -> {new}")


if __name__ == "__main__":
    main()
