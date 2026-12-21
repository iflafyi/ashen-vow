# Post-process: shrink assets/title.png to a 256-colour PNG (keeps it under ~400 KB).
# Run after render_title.py with the system Python (needs Pillow):  python3 blender/quantize_title.py assets/title.png
import sys
from PIL import Image

path = sys.argv[1] if len(sys.argv) > 1 else "assets/title.png"
im = Image.open(path).convert("RGB")
im.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(path, optimize=True)
print("QUANTIZED", path)
