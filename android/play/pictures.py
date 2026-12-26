"""Draws Google Play's feature graphic (1024 x 500) and icon (512 x 512) into android/play/pictures/. Needs Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

here = Path(__file__).resolve().parent
root = here.parent.parent
out = here / "pictures"
out.mkdir(exist_ok=True)
Image.open(root / "src-tauri/engine/src/phone-icon-512.png").convert("RGB").resize((512, 512)).save(out / "icon-512.png")

ground = (17, 19, 23)
page = Image.new("RGB", (1024, 500), ground)
logo = Image.open(root / "android/res/drawable-nodpi/icon_round.png").convert("RGBA").resize((360, 360), Image.LANCZOS)
mask = Image.new("L", (1440, 1440), 0)
ImageDraw.Draw(mask).ellipse((0, 0, 1439, 1439), fill=255)
page.paste(logo.convert("RGB"), (70, 70), mask.resize((360, 360), Image.LANCZOS))
draw = ImageDraw.Draw(page)
def font(size, bold):
    return ImageFont.truetype("/System/Library/Fonts/HelveticaNeue.ttc", size, index=1 if bold else 0)
draw.text((490, 150), "HouseLights", font=font(82, True), fill=(255, 255, 255))
draw.text((494, 250), "Your church's lights,", font=font(38, False), fill=(174, 182, 193))
draw.text((494, 298), "from your phone.", font=font(38, False), fill=(255, 182, 77))
page.save(out / "feature-1024x500.png")
