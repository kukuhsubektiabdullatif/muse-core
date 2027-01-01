#!/usr/bin/env python3
"""Decode logo asli + gambar panduan dari base64 teks jadi aset aplikasi.
Konektor GitHub hanya bisa push teks; piksel logo tidak diubah."""
import base64
import io
import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
ASSETS = ROOT / "app" / "src" / "main" / "assets"

def decode(b64_name, out_path):
    src = ROOT / "assets" / b64_name
    if not src.exists():
        print(f"::warning title=decode::{b64_name} tidak ada")
        return
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(base64.b64decode(src.read_text()))
    print(f"decode {b64_name} -> {out_path.name}")

decode("logo-lockup-crop.png.b64", ASSETS / "logo_lockup.png")
decode("museroom-door-icon-exact.png.b64", ASSETS / "logo_door.png")

zip_b64 = ROOT / "assets" / "guide-images.zip.b64"
if zip_b64.exists():
    data = base64.b64decode(zip_b64.read_text())
    guide_dir = ASSETS / "guide"
    guide_dir.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in z.namelist():
            if name.endswith("/"):
                continue
            (guide_dir / pathlib.Path(name).name).write_bytes(z.read(name))
    print(f"decode guide-images.zip.b64 -> {len(list(guide_dir.glob('*.jpg')))} gambar")
print("::notice title=decode::logo dan panduan terdecode")
