"""Renders atelier.svg into atelier.ico and atelier.res, with ../atelier.manifest (needs resvg and Pillow): python3 assets/icons/make.py"""
import io, os, struct, subprocess, tempfile
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 256]

def png(size):
    with tempfile.TemporaryDirectory() as d:
        out = os.path.join(d, "i.png")
        subprocess.run(["resvg", "-w", str(size), "-h", str(size), os.path.join(HERE, "atelier.svg"), out], check=True)
        return open(out, "rb").read()

images = [png(s) for s in SIZES]
Image.open(io.BytesIO(images[-1])).save(os.path.join(HERE, "atelier.ico"), sizes=[(s, s) for s in SIZES])

def resource(rtype, rid, data):
    header = struct.pack("<II", len(data), 32) + struct.pack("<HH", 0xFFFF, rtype) + struct.pack("<HH", 0xFFFF, rid)
    header += struct.pack("<IHHII", 0, 0x1030, 0x0409, 0, 0)  # flags: moveable, pure, discardable; language: en-US
    return header + data + b"\0" * (-len(data) % 4)

res = struct.pack("<IIHHHHIHHII", 0, 32, 0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0)  # a .res file starts with an empty entry
group = struct.pack("<HHH", 0, 1, len(SIZES))
for i, (size, data) in enumerate(zip(SIZES, images), start=1):
    res += resource(3, i, data)  # RT_ICON, PNG-compressed
    s = size % 256  # 256 px is written as 0
    group += struct.pack("<BBBBHHIH", s, s, 0, 0, 1, 32, len(data), i)
res += resource(14, 1, group)  # RT_GROUP_ICON, id 1
# RT_MANIFEST 1: without its Windows 10 compatibility entry, DWM paints the bar's frosted glass black.
res += resource(24, 1, open(os.path.join(HERE, "..", "atelier.manifest"), "rb").read())
open(os.path.join(HERE, "atelier.res"), "wb").write(res)
print("atelier.ico, atelier.res (icons and manifest):", SIZES)
