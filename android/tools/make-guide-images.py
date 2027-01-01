#!/usr/bin/env python3
"""
Gambar panduan MuseRoom Android — render semirip tampilan asli dengan DATA CONTOH.
Tidak memakai akun/rahasia asli: email, API key, kata sandi, isi .conf semua
tersamar total (kotak buram / •••). Logo memakai crop berkas asli di assets/,
tidak digambar ulang. Anotasi: lingkaran nomor merah + panah + kotak sorot
pada tombol yang diketuk.

Output: app/src/main/assets/guide/*.jpg
  - layar HP MuseRoom : 720x1280
  - jendela browser   : 720x1000 (Webshare / Proton)
"""
import math
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
OUT = ROOT / "app" / "src" / "main" / "assets" / "guide"

# ---- palet terang MuseRoom ----
BG = (244, 246, 251)        # #F4F6FB
CARD = (255, 255, 255)
BLUE = (46, 107, 255)       # #2E6BFF
DARK = (20, 26, 38)         # #141A26
MUTED = (95, 107, 125)      # #5F6B7D
LINE = (222, 228, 240)
SOFT = (232, 238, 252)      # biru sangat muda
GREEN = (22, 163, 74)
GREEN_BG = (220, 252, 231)
RED = (220, 38, 38)
AMBER_BG = (254, 243, 199)
BLACK = (0, 0, 0)

FONT_DIR = "/usr/share/fonts/truetype"
_cache = {}


def F(size, bold=False, medium=False):
    key = (size, bold, medium)
    if key not in _cache:
        if bold:
            p = f"{FONT_DIR}/noto/NotoSans-Bold.ttf"
        elif medium:
            p = f"{FONT_DIR}/noto/NotoSans-Medium.ttf"
        else:
            p = f"{FONT_DIR}/noto/NotoSans-Regular.ttf"
        if not os.path.exists(p):
            p = f"{FONT_DIR}/dejavu/DejaVuSans{'-Bold' if bold else ''}.ttf"
        _cache[key] = ImageFont.truetype(p, size)
    return _cache[key]


def FS(size):  # simbol: DejaVu paling lengkap (◀ ▶ ● ○ ⋮ ✓ ⓘ)
    key = ("sym", size)
    if key not in _cache:
        _cache[key] = ImageFont.truetype(f"{FONT_DIR}/dejavu/DejaVuSans.ttf", size)
    return _cache[key]


# ---- logo asli (crop, bukan gambar ulang) ----
_logo = Image.open(ASSETS / "logo-museroom.png").convert("RGB")
LOGO_LOCKUP = _logo.crop((371, 595, 1280, 1014))          # bbox konten resmi
_door = Image.open(ASSETS / "museroom-door-icon-exact.png").convert("RGB")
DOOR_ICON = _door.crop((120, 60, 900, 840))               # ikon pintu, latar hitam


def paste_fit(img, src, box):
    """Tempel src pas di dalam box (x0,y0,x1,y1), jaga rasio, di tengah."""
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    s = min(w / src.width, h / src.height)
    nw, nh = max(1, int(src.width * s)), max(1, int(src.height * s))
    img.paste(src.resize((nw, nh), Image.LANCZOS),
              (x0 + (w - nw) // 2, y0 + (h - nh) // 2))


def paste_rounded(img, src, box, radius):
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    s = max(w / src.width, h / src.height)
    nw, nh = int(src.width * s), int(src.height * s)
    r = src.resize((nw, nh), Image.LANCZOS).crop(
        ((nw - w) // 2, (nh - h) // 2, (nw - w) // 2 + w, (nh - h) // 2 + h))
    mask = Image.new("L", (w, h), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w - 1, h - 1), radius, fill=255)
    img.paste(r, (x0, y0), mask)


# ---- primitif gambar ----
def rr(d, box, radius, fill=None, outline=None, width=1):
    d.rounded_rectangle(box, radius, fill=fill, outline=outline, width=width)


def shadow_card(img, box, radius=28, fill=CARD):
    x0, y0, x1, y1 = box
    sh = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(sh).rounded_rectangle(
        (x0, y0 + 6, x1, y1 + 6), radius, fill=(20, 26, 38, 28))
    img.paste(Image.alpha_composite(img.convert("RGBA"),
              sh.filter(ImageFilter.GaussianBlur(8))).convert("RGB"), (0, 0))
    rr(ImageDraw.Draw(img), box, radius, fill=fill)
    return ImageDraw.Draw(img)


def text(d, xy, s, size=26, color=DARK, bold=False, medium=False, anchor="la"):
    d.text(xy, s, font=F(size, bold, medium), fill=color, anchor=anchor)


def wrap(d, s, size, max_w, bold=False):
    words, lines, cur = s.split(), [], ""
    for w in words:
        t = (cur + " " + w).strip()
        if d.textlength(t, font=F(size, bold)) <= max_w or not cur:
            cur = t
        else:
            lines.append(cur)
            cur = w
    if cur:
        lines.append(cur)
    return lines


def para(d, x, y, s, size=25, color=DARK, max_w=560, lh=36, bold=False):
    for ln in wrap(d, s, size, max_w, bold):
        text(d, (x, y), ln, size, color, bold)
        y += lh
    return y


def button(d, box, label, fill=BLUE, fg=(255, 255, 255), size=25, bold=True):
    rr(d, box, (box[3] - box[1]) // 2, fill=fill)
    text(d, ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2 - 2),
         label, size, fg, bold, anchor="mm")
    return box


def chip(d, box, label, fill=SOFT, fg=BLUE, size=22):
    rr(d, box, (box[3] - box[1]) // 2, fill=fill)
    cy = (box[1] + box[3]) // 2
    if label[:1] in ("●", "○"):  # titik digambar, bukan glyph (tofu di Noto)
        filled = label[0] == "●"
        label = label[1:].strip()
        tw = d.textlength(label, font=F(size, medium=True))
        x0 = (box[0] + box[2] - tw - 26) // 2
        d.ellipse((x0, cy - 7, x0 + 14, cy + 7),
                  fill=fg if filled else None, outline=fg, width=3)
        text(d, (x0 + 26, cy - 1), label, size, fg, medium=True, anchor="lm")
    else:
        text(d, ((box[0] + box[2]) // 2, cy - 1),
             label, size, fg, medium=True, anchor="mm")
    return box


def input_box(d, box, value, placeholder=False, masked=False):
    rr(d, box, 18, fill=(248, 250, 253), outline=LINE, width=2)
    if masked:
        # kotak buram + titik: rahasia tidak pernah terbaca
        rr(d, (box[0] + 16, box[1] + 14, box[2] - 16, box[3] - 14), 10,
           fill=(203, 213, 225))
        text(d, ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2 - 2),
             "• • • • • • • • • •", 24, MUTED, anchor="mm")
    else:
        text(d, (box[0] + 20, (box[1] + box[3]) // 2 - 2), value, 25,
             MUTED if placeholder else DARK, anchor="lm")
    return box


def switch(d, x, y, on=True, w=76, h=44):
    rr(d, (x, y, x + w, y + h), h // 2, fill=BLUE if on else (203, 213, 225))
    cx = x + w - h // 2 - 4 if on else x + h // 2 + 4
    d.ellipse((cx - 17, y + 5, cx + 17, y + h - 5), fill=(255, 255, 255))
    return (x, y, x + w, y + h)


def avatar(d, cx, cy, r, letter="A", fill=BLUE):
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=fill)
    text(d, (cx, cy - 2), letter, int(r * 0.95), (255, 255, 255), True, anchor="mm")


def status_bar(d, dark_text=True, time="09.41"):
    c = DARK if dark_text else (255, 255, 255)
    text(d, (36, 18), time, 24, c, True)
    for i in range(4):  # sinyal
        h = 8 + i * 5
        rr(d, (560 + i * 11, 42 - h, 567 + i * 11, 42), 2, fill=c)
    rr(d, (612, 22, 664, 42), 6, outline=c, width=2)      # baterai
    rr(d, (616, 26, 650, 38), 3, fill=c)
    rr(d, (666, 27, 671, 37), 2, fill=c)


def contoh_tag(d, w=720, y=None):
    """Penanda jujur: ini render data contoh, bukan tangkapan akun asli."""
    label = "DATA CONTOH"
    tw = d.textlength(label, font=F(17, True)) + 26
    y = y if y is not None else 8
    rr(d, (w - tw - 14, y, w - 14, y + 30), 15, fill=(254, 226, 226))
    text(d, (w - tw // 2 - 14, y + 14), label, 17, RED, True, anchor="mm")


def annotate(d, box, num, circle):
    """Kotak sorot merah + panah + lingkaran nomor pada tombol yang diketuk."""
    pad = 9
    b = (box[0] - pad, box[1] - pad, box[2] + pad, box[3] + pad)
    rr(d, b, 22, outline=RED, width=6)
    cx, cy = circle
    # titik ujung panah: sisi kotak terdekat dari lingkaran
    tx = min(max(cx, b[0]), b[2])
    ty = min(max(cy, b[1]), b[3])
    if b[0] <= cx <= b[2] and b[1] <= cy <= b[3]:
        tx, ty = b[2], cy
    ang = math.atan2(ty - cy, tx - cx)
    sx, sy = cx + 34 * math.cos(ang), cy + 34 * math.sin(ang)
    ex, ey = tx - 14 * math.cos(ang), ty - 14 * math.sin(ang)
    if math.hypot(ex - sx, ey - sy) > 18:
        d.line((sx, sy, ex, ey), fill=RED, width=7)
        for da in (2.65, -2.65):
            d.line((ex, ey, ex + 26 * math.cos(ang + da),
                    ey + 26 * math.sin(ang + da)), fill=RED, width=7)
    d.ellipse((cx - 30, cy - 30, cx + 30, cy + 30), fill=RED,
              outline=(255, 255, 255), width=4)
    text(d, (cx, cy - 2), str(num), 32, (255, 255, 255), True, anchor="mm")


def phone():
    img = Image.new("RGB", (720, 1280), BG)
    d = ImageDraw.Draw(img)
    status_bar(d)
    return img, d


def dim(img, alpha=110):
    ov = Image.new("RGBA", img.size, (15, 20, 32, alpha))
    img.paste(Image.alpha_composite(img.convert("RGBA"), ov).convert("RGB"), (0, 0))
    return ImageDraw.Draw(img)


def save(img, name):
    OUT.mkdir(parents=True, exist_ok=True)
    img.save(OUT / name, "JPEG", quality=88)
    print(name, img.size)


# ============================================================ layar bersama
def home_screen(img, d):
    """Beranda MuseRoom. Mengembalikan dict kotak tombol penting."""
    # banner logo asli (lockup putih di hitam)
    rr(d, (36, 64, 684, 252), 32, fill=BLACK)
    paste_fit(img, LOGO_LOCKUP, (120, 82, 600, 234))
    d = ImageDraw.Draw(img)
    # baris judul + switch tema + info
    text(d, (36, 282), "Akun kamu", 34, DARK, True)
    text(d, (430, 292), "Tema", 22, MUTED, medium=True)
    sw = switch(d, 492, 284, on=False)
    d.ellipse((592, 282, 640, 330), fill=CARD, outline=LINE, width=2)
    d.text((616, 304), "i", font=F(28, True), fill=BLUE, anchor="mm")
    info = (592, 282, 640, 330)
    # tombol tambah
    b_add = button(d, (36, 356, 316, 428), "+ Tambah akun", BLUE, size=26)
    b_proxy = button(d, (332, 356, 500, 428), "+ Proxy", DARK, size=26)
    b_vpn = button(d, (516, 356, 684, 428), "+ VPN", DARK, size=26)
    # kartu akun contoh
    d = shadow_card(img, (36, 460, 684, 700), 32)
    avatar(d, 104, 540, 38, "A", BLUE)
    text(d, (162, 502), "Akun Contoh", 30, DARK, True)
    chip(d, (162, 548, 300, 592), "● Bangun", GREEN_BG, GREEN, 21)
    chip(d, (312, 548, 478, 592), "VPN Jepang", SOFT, BLUE, 21)
    text(d, (64, 616), "IP keluar terakhir 212.102.51.61", 23, MUTED)
    rr(d, (36, 460, 684, 700), 32, outline=LINE, width=1)
    button(d, (420, 612, 612, 672), "Buka chat", DARK, size=24)
    d.text((646, 640), "⋮", font=FS(36), fill=MUTED, anchor="mm")
    # kartu kedua (tidur, proxy)
    d = shadow_card(img, (36, 728, 684, 920), 32)
    avatar(d, 104, 796, 38, "B", (124, 58, 237))
    text(d, (162, 758), "Akun Contoh 2", 30, DARK, True)
    chip(d, (162, 804, 272, 848), "○ Tidur", (241, 245, 249), MUTED, 21)
    chip(d, (284, 804, 478, 848), "Proxy Webshare", SOFT, BLUE, 21)
    text(d, (64, 866), "Kuota proxy contoh: sisa 812 MB", 23, MUTED)
    d.text((646, 824), "⋮", font=FS(36), fill=MUTED, anchor="mm")
    # navigasi bawah
    rr(d, (0, 1172, 720, 1280), 0, fill=CARD)
    d.line((0, 1172, 720, 1172), fill=LINE, width=2)
    for i, (lab, act) in enumerate([("Beranda", True), ("Panduan", False),
                                    ("Tentang", False)]):
        cx = 120 + i * 240
        d.ellipse((cx - 13, 1196, cx + 13, 1222),
                  fill=BLUE if act else (203, 213, 225))
        text(d, (cx, 1246), lab, 21, BLUE if act else MUTED, act, anchor="mm")
    contoh_tag(d, y=1088)
    return {"add": b_add, "proxy": b_proxy, "vpn": b_vpn, "switch": sw,
            "info": info, "menu1": (620, 612, 672, 672)}


def route_options(d, x, y, w, selected="VPN Jepang"):
    """Pilihan jalur berkotak. Mengembalikan dict nama -> kotak."""
    opts = [("Proxy Webshare", "Lewat proxy dari Webshare"),
            ("VPN Jepang", "Lewat VPN Proton Jepang"),
            ("Tanpa proxy", "Ikut jaringan / VPN HP")]
    boxes = {}
    for name, sub in opts:
        sel = name == selected
        box = (x, y, x + w, y + 92)
        rr(d, box, 20, fill=SOFT if sel else (248, 250, 253),
           outline=BLUE if sel else LINE, width=3 if sel else 2)
        d.ellipse((x + 22, y + 28, x + 58, y + 64), outline=BLUE, width=3)
        if sel:
            d.ellipse((x + 31, y + 37, x + 49, y + 55), fill=BLUE)
            d.text((x + w - 42, y + 44), "✓", font=FS(34), fill=BLUE, anchor="mm")
        text(d, (x + 76, y + 14), name, 26, DARK, True)
        text(d, (x + 76, y + 50), sub, 21, MUTED)
        boxes[name] = box
        y += 108
    return boxes


def dialog(img, box):
    d = dim(img)
    d = shadow_card(img, box, 36)
    return d


def chat_screen(img, d, ip="212.102.51.61", banner=None):
    """Kepala chat sempit: ◀ avatar ▶ nama + IP. Mengembalikan kotak IP."""
    rr(d, (0, 0, 720, 168), 0, fill=CARD)
    d.line((0, 168, 720, 168), fill=LINE, width=2)
    status_bar(d)
    d.text((52, 112), "◀", font=FS(30), fill=DARK, anchor="mm")
    avatar(d, 118, 112, 30, "A", BLUE)
    d.text((168, 112), "▶", font=FS(24), fill=MUTED, anchor="mm")
    text(d, (204, 78), "Akun Contoh", 28, DARK, True)
    ip_box = chip(d, (204, 118, 560, 158), f"VPN Jepang · IP {ip}", SOFT, BLUE, 21)
    d.text((676, 112), "⋮", font=FS(36), fill=MUTED, anchor="mm")
    y = 196
    if banner:
        rr(d, (36, y, 684, y + 64), 20, fill=GREEN_BG)
        d.text((70, y + 30), "✓", font=FS(30), fill=GREEN, anchor="mm")
        text(d, (100, y + 16), banner, 24, (21, 101, 52), True)
        y += 88
    # isi chat contoh
    bubbles = [
        ("left", "Halo! Ini contoh isi chat.\nAkun ini lewat VPN Jepang."),
        ("right", "Siap, lanjutkan contohnya."),
        ("left", "Kalau keluar lalu buka MuseRoom\nlagi, kamu kembali ke chat ini."),
    ]
    for side, msg in bubbles:
        lines = msg.split("\n")
        w = max(d.textlength(l, font=F(24)) for l in lines) + 44
        h = len(lines) * 34 + 30
        x0 = 36 if side == "left" else 684 - w
        rr(d, (x0, y, x0 + w, y + h), 24,
           fill=CARD if side == "left" else BLUE)
        for i, l in enumerate(lines):
            text(d, (x0 + 22, y + 14 + i * 34), l, 24,
                 DARK if side == "left" else (255, 255, 255))
        y += h + 26
    # kotak ketik
    rr(d, (0, 1156, 720, 1280), 0, fill=CARD)
    d.line((0, 1156, 720, 1156), fill=LINE, width=2)
    input_box(d, (36, 1184, 596, 1252), "Tulis pesan…", placeholder=True)
    d.ellipse((616, 1184, 684, 1252), fill=BLUE)
    d.text((650, 1216), "▲", font=FS(28), fill=(255, 255, 255), anchor="mm")
    contoh_tag(d, y=1088)
    return ip_box


def browser(url):
    img = Image.new("RGB", (720, 1000), (255, 255, 255))
    d = ImageDraw.Draw(img)
    rr(d, (0, 0, 720, 104), 0, fill=(241, 245, 249))
    for i, c in enumerate([(248, 113, 113), (251, 191, 36), (74, 222, 128)]):
        d.ellipse((28 + i * 36, 36, 52 + i * 36, 60), fill=c)
    rr(d, (150, 24, 660, 80), 28, fill=(255, 255, 255), outline=LINE, width=2)
    d.ellipse((172, 42, 188, 58), fill=GREEN)
    text(d, (208, 38), url, 23, DARK, medium=True)
    d.line((0, 104, 720, 104), fill=LINE, width=2)
    contoh_tag(d, y=916)
    return img, d


def masked_field(d, box, label=None):
    if label:
        text(d, (box[0], box[1] - 38), label, 22, MUTED, medium=True)
    return input_box(d, box, "", masked=True)


# ============================================================ 1) CARA PAKAI
def pakai_1():
    img, d = phone()
    b = home_screen(img, d)
    annotate(d, b["add"], 1, (372, 500))
    save(img, "pakai-1-beranda.jpg")


def pakai_2():
    img, d = phone()
    home_screen(img, d)
    d = dialog(img, (56, 250, 664, 1050))
    text(d, (96, 292), "Tambah akun", 34, DARK, True)
    text(d, (96, 344), "Nama akun", 23, MUTED, medium=True)
    input_box(d, (96, 382, 624, 458), "Akun Contoh")
    text(d, (96, 488), "Pilih jalur akun ini", 23, MUTED, medium=True)
    route_options(d, 96, 528, 528, selected="VPN Jepang")
    button(d, (96, 924, 330, 996), "Batal", (241, 245, 249), DARK)
    simpan = button(d, (356, 924, 624, 996), "Simpan", BLUE)
    annotate(d, simpan, 2, (560, 1090))
    save(img, "pakai-2-tambah-akun.jpg")


def pakai_3():
    img, d = phone()
    home_screen(img, d)
    d = dialog(img, (56, 330, 664, 1010))
    text(d, (96, 372), "Ganti jalur", 34, DARK, True)
    para(d, 96, 424, "Akun Contoh akan keluar lewat jalur yang dipilih.",
         23, MUTED, 520, 32)
    boxes = route_options(d, 96, 496, 528, selected="VPN Jepang")
    button(d, (96, 880, 330, 952), "Batal", (241, 245, 249), DARK)
    button(d, (356, 880, 624, 952), "Pakai jalur ini", BLUE, size=23)
    annotate(d, boxes["VPN Jepang"], 3, (110, 1090))
    save(img, "pakai-3-jalur.jpg")


def pakai_4():
    img, d = phone()
    ip = chat_screen(img, d)
    annotate(d, ip, 4, (610, 300))
    save(img, "pakai-4-chat.jpg")


def pakai_5():
    # layar home HP
    img = Image.new("RGB", (720, 1280), (30, 41, 82))
    d = ImageDraw.Draw(img)
    for i in range(1280):  # gradasi wallpaper sederhana
        t = i / 1280
        d.line((0, i, 720, i), fill=(int(30 + 40 * t), int(41 + 20 * t),
                                     int(82 + 90 * t)))
    status_bar(d, dark_text=False)
    text(d, (360, 120), "09.41", 76, (255, 255, 255), True, anchor="ma")
    text(d, (360, 216), "Jumat, 1 Januari", 26, (219, 234, 254), anchor="ma")
    apps = [("Kamera", (71, 85, 105)), ("Foto", (245, 158, 11)),
            ("Pesan", (22, 163, 74)), ("Browser", (14, 165, 233)),
            ("Jam", (20, 26, 38)), ("Catatan", (234, 179, 8)),
            ("Peta", (16, 185, 129)), ("Musik", (219, 39, 119))]
    icon_box = None
    for idx in range(12):
        col, row = idx % 4, idx // 4
        x, y = 56 + col * 164, 330 + row * 196
        if idx == 5:  # MuseRoom: ikon pintu asli
            paste_rounded(img, DOOR_ICON, (x, y, x + 118, y + 118), 28)
            d = ImageDraw.Draw(img)
            text(d, (x + 59, y + 128), "MuseRoom", 22, (255, 255, 255),
                 True, anchor="ma")
            icon_box = (x, y, x + 118, y + 118)
        else:
            name, c = apps[idx % len(apps)]
            rr(d, (x, y, x + 118, y + 118), 28, fill=c)
            d.ellipse((x + 34, y + 34, x + 84, y + 84),
                      fill=(255, 255, 255))
            text(d, (x + 59, y + 128), name, 22, (255, 255, 255), anchor="ma")
    # kartu penjelas: kembali ke chat yang sama
    d = shadow_card(img, (56, 960, 664, 1148), 30)
    avatar(d, 122, 1032, 32, "A", BLUE)
    text(d, (174, 992), "Kembali ke chat yang sama", 27, DARK, True)
    para(d, 174, 1034, "Akun Contoh · VPN Jepang · IP 212.102.51.61",
         22, MUTED, 440, 30)
    contoh_tag(d, y=1180)
    annotate(d, icon_box, 5, (104, 676))
    save(img, "pakai-5-kembali.jpg")


def account_menu(img, d, highlight="Ganti jalur", num=6):
    home_screen(img, d)
    d = dim(img)
    d = shadow_card(img, (120, 560, 664, 1120), 32)
    avatar(d, 192, 640, 34, "A", BLUE)
    text(d, (244, 608), "Akun Contoh", 29, DARK, True)
    text(d, (244, 648), "Bangun · VPN Jepang", 22, MUTED)
    items = ["Buka chat", "Ganti jalur", "Tes kecepatan", "Tidurkan", "Hapus akun"]
    boxes = {}
    y = 706
    for it in items:
        box = (152, y, 632, y + 70)
        if it == highlight:
            rr(d, box, 18, fill=SOFT)
        text(d, (184, y + 16), it, 26, RED if it.startswith("Hapus") else DARK,
             medium=True)
        boxes[it] = box
        y += 78
    annotate(d, boxes[highlight], num, (80, 1030))
    return boxes


def pakai_6():
    img, d = phone()
    account_menu(img, d, "Ganti jalur", 6)
    save(img, "pakai-6-menu.jpg")


def pakai_7():
    img, d = phone()
    home_screen(img, d)
    d = dialog(img, (56, 270, 664, 1040))
    text(d, (96, 312), "Tes kecepatan", 34, DARK, True)
    text(d, (96, 362), "Akun Contoh · VPN Jepang", 23, MUTED)
    stats = [("Unduh", "48,2", "Mbps", 0.72), ("Unggah", "21,7", "Mbps", 0.38),
             ("Ping", "38", "ms", 0.22)]
    y = 428
    for lab, val, unit, frac in stats:
        text(d, (96, y), lab, 24, MUTED, medium=True)
        text(d, (624, y - 8), f"{val} {unit}", 34, DARK, True, anchor="ra")
        rr(d, (96, y + 48, 624, y + 66), 9, fill=(226, 232, 240))
        rr(d, (96, y + 48, 96 + int(528 * frac), y + 66), 9, fill=BLUE)
        y += 112
    rr(d, (96, y + 4, 624, y + 84), 20, fill=GREEN_BG)
    text(d, (120, y + 24), "IP keluar: 212.102.51.61 (Jepang)", 24,
         (21, 101, 52), True)
    selesai = button(d, (356, 918, 624, 990), "Selesai", BLUE)
    button(d, (96, 918, 330, 990), "Tes lagi", (241, 245, 249), DARK)
    annotate(d, selesai, 7, (560, 1090))
    save(img, "pakai-7-tes.jpg")


def pakai_8():
    img, d = phone()
    b = home_screen(img, d)
    # kartu Tentang di bawah kartu akun (logo/ikon asli)
    d = shadow_card(img, (36, 948, 684, 1152), 30)
    paste_rounded(img, DOOR_ICON, (64, 976, 160, 1072), 22)
    d = ImageDraw.Draw(img)
    text(d, (188, 976), "Tentang MuseRoom", 27, DARK, True)
    para(d, 188, 1018, "Ketuk tombol i untuk info aplikasi, versi, dan panduan.",
         22, MUTED, 450, 30)
    annotate(d, b["switch"], 1, (372, 500))
    annotate(d, b["info"], 2, (640, 500))
    save(img, "pakai-8-tema-info.jpg")


# ============================================================ 2) WEBSHARE
def webshare_header(d, title="Webshare"):
    rr(d, (0, 104, 720, 190), 0, fill=(255, 255, 255))
    d.ellipse((36, 126, 78, 168), fill=(124, 58, 237))
    text(d, (92, 128), title, 30, DARK, True)
    d.ellipse((612, 124, 664, 176), fill=(241, 245, 249))
    text(d, (638, 148), "•••", 20, MUTED, anchor="mm")  # akun tersamar
    d.line((0, 190, 720, 190), fill=LINE, width=2)


def webshare_1():
    img, d = browser("webshare.io")
    d = shadow_card(img, (86, 210, 634, 820), 28)
    d.ellipse((316, 258, 404, 346), fill=(124, 58, 237))
    text(d, (360, 360), "Log in to Webshare", 32, DARK, True, anchor="ma")
    masked_field(d, (136, 478, 584, 554), "Email (tersamar)")
    masked_field(d, (136, 618, 584, 694), "Kata sandi (tersamar)")
    login = button(d, (136, 724, 584, 796), "Log in", (124, 58, 237), size=27)
    annotate(d, login, 1, (640, 880))
    save(img, "webshare-1-login.jpg")


def webshare_2():
    img, d = browser("dashboard.webshare.io")
    webshare_header(d)
    text(d, (36, 222), "Pengaturan", 30, DARK, True)
    items = ["Profil", "Langganan", "Penagihan", "API Keys", "Keamanan"]
    boxes = {}
    y = 286
    for it in items:
        box = (36, y, 420, y + 76)
        rr(d, box, 18, fill=SOFT if it == "API Keys" else (248, 250, 253),
           outline=BLUE if it == "API Keys" else LINE,
           width=3 if it == "API Keys" else 2)
        text(d, (64, y + 20), it, 26, DARK, it == "API Keys")
        boxes[it] = box
        y += 92
    para(d, 36, y + 16, "Email akun tersamar: ••••@contoh.id", 22, MUTED, 600)
    annotate(d, boxes["API Keys"], 2, (560, 620))
    save(img, "webshare-2-api-keys.jpg")


def webshare_3():
    img, d = browser("dashboard.webshare.io/api-keys")
    webshare_header(d)
    text(d, (36, 222), "API Keys", 34, DARK, True)
    para(d, 36, 272, "Kunci ini dipakai MuseRoom untuk mengambil proxy kamu.",
         23, MUTED, 620, 32)
    create = button(d, (356, 356, 684, 430), "+ Create API key",
                    (124, 58, 237), size=25)
    d = shadow_card(img, (36, 472, 684, 700), 24)
    text(d, (64, 500), "Kunci yang sudah ada", 24, DARK, True)
    masked_field(d, (64, 556, 656, 632))
    text(d, (64, 648), "Isi kunci tidak ditampilkan di panduan.", 21, MUTED)
    annotate(d, create, 3, (238, 393))
    save(img, "webshare-3-create.jpg")


def webshare_4():
    img, d = browser("dashboard.webshare.io/api-keys")
    webshare_header(d)
    d = dialog(img, (56, 300, 664, 760))
    text(d, (96, 342), "API key baru", 32, DARK, True)
    para(d, 96, 396, "Salin sekarang, lalu tempel di MuseRoom lewat tombol + Proxy.",
         23, MUTED, 520, 32)
    masked_field(d, (96, 500, 440, 576))
    copy = button(d, (456, 500, 624, 576), "Copy", BLUE, size=26)
    rr(d, (96, 606, 624, 686), 18, fill=AMBER_BG)
    para(d, 120, 622, "Jangan kirim kunci ini ke siapa pun.", 23,
         (146, 64, 14), 480, 30)
    annotate(d, copy, 4, (620, 830))
    save(img, "webshare-4-copy.jpg")


# ============================================================ 3) PROTON
def proton_header(d):
    rr(d, (0, 104, 720, 190), 0, fill=(255, 255, 255))
    d.ellipse((36, 126, 78, 168), fill=(109, 74, 255))
    text(d, (92, 128), "Proton VPN", 30, DARK, True)
    d.ellipse((612, 124, 664, 176), fill=(241, 245, 249))
    text(d, (638, 148), "•••", 20, MUTED, anchor="mm")
    d.line((0, 190, 720, 190), fill=LINE, width=2)


def proton_1():
    img, d = browser("account.protonvpn.com")
    proton_header(d)
    text(d, (36, 222), "Akun Proton", 30, DARK, True)
    items = ["Dashboard", "Langganan", "Downloads", "Keamanan", "Pengaturan"]
    boxes = {}
    y = 286
    for it in items:
        box = (36, y, 420, y + 76)
        sel = it == "Downloads"
        rr(d, box, 18, fill=SOFT if sel else (248, 250, 253),
           outline=BLUE if sel else LINE, width=3 if sel else 2)
        text(d, (64, y + 20), it, 26, DARK, sel)
        boxes[it] = box
        y += 92
    para(d, 36, y + 16, "Email akun tersamar: ••••@contoh.id", 22, MUTED, 600)
    annotate(d, boxes["Downloads"], 1, (560, 620))
    save(img, "proton-1-downloads.jpg")


def proton_2():
    img, d = browser("account.protonvpn.com/downloads")
    proton_header(d)
    text(d, (36, 222), "Downloads", 34, DARK, True)
    cards = [("Aplikasi Proton VPN", "Windows · macOS · Android · iOS", False),
             ("WireGuard configuration", "Buat berkas .conf untuk MuseRoom", True),
             ("OpenVPN configuration", "Pilihan lain (tidak dipakai)", False)]
    boxes = {}
    y = 292
    for title, sub, sel in cards:
        box = (36, y, 684, y + 128)
        d = shadow_card(img, box, 24)
        if sel:
            rr(d, box, 24, outline=BLUE, width=3)
        text(d, (64, y + 24), title, 27, DARK, True)
        text(d, (64, y + 68), sub, 22, MUTED)
        d.text((636, y + 62), "›", font=FS(38), fill=MUTED, anchor="mm")
        boxes[title] = box
        y += 152
    annotate(d, boxes["WireGuard configuration"], 2, (640, 800))
    save(img, "proton-2-wireguard.jpg")


def proton_form_top(d, title="WireGuard configuration"):
    proton_header(d)
    text(d, (36, 222), title, 32, DARK, True)


def proton_3():
    img, d = browser("account.protonvpn.com/downloads")
    proton_form_top(d)
    text(d, (36, 292), "Nama konfigurasi", 23, MUTED, medium=True)
    name = input_box(d, (36, 330, 684, 406), "museroom-jepang")
    text(d, (36, 440), "Platform", 23, MUTED, medium=True)
    plats = ["Windows", "macOS", "Android", "iOS", "Linux"]
    boxes = {}
    x, y = 36, 480
    for p in plats:
        w = int(d.textlength(p, font=F(24, True))) + 52
        if x + w > 684:
            x, y = 36, y + 84
        sel = p == "Android"
        box = (x, y, x + w, y + 66)
        rr(d, box, 33, fill=BLUE if sel else (241, 245, 249),
           outline=BLUE if sel else LINE, width=2)
        text(d, ((x + x + w) // 2, y + 31), ("✓ " if sel else "") + p, 24,
             (255, 255, 255) if sel else DARK, True, anchor="mm")
        boxes[p] = box
        x += w + 16
    para(d, 36, y + 104, "Nama bebas, yang penting mudah dikenali saat memilih berkas.",
         22, MUTED, 620, 30)
    annotate(d, name, 1, (640, 250))
    annotate(d, boxes["Android"], 2, (620, 720))
    save(img, "proton-3-nama.jpg")


def proton_4():
    img, d = browser("account.protonvpn.com/downloads")
    proton_form_top(d)
    text(d, (36, 292), "Opsi konfigurasi", 26, DARK, True)
    rows = [("NAT-PMP (Port Forwarding)", "Biarkan mati", False),
            ("VPN Accelerator", "Nyalakan", True),
            ("Moderate NAT", "Biarkan mati", False)]
    boxes = {}
    y = 348
    for title, sub, on in rows:
        box = (36, y, 684, y + 116)
        d = shadow_card(img, box, 24)
        text(d, (64, y + 22), title, 26, DARK, True)
        text(d, (64, y + 64), sub, 22, GREEN if on else MUTED, on)
        boxes[title] = switch(d, 572, y + 36, on=on)
        y += 140
    annotate(d, boxes["NAT-PMP (Port Forwarding)"], 1, (470, 298))
    annotate(d, boxes["VPN Accelerator"], 2, (500, 700))
    save(img, "proton-4-opsi.jpg")


def proton_5():
    img, d = browser("account.protonvpn.com/downloads")
    proton_form_top(d)
    text(d, (36, 292), "Pilih server Jepang (gratis)", 26, DARK, True)
    servers = [("JP-FREE#1", "Tokyo · beban 42%", True),
               ("JP-FREE#2", "Tokyo · beban 57%", False),
               ("JP-FREE#3", "Osaka · beban 63%", False),
               ("NL-FREE#1", "Belanda · bukan Jepang", False)]
    boxes = {}
    y = 348
    for name, sub, sel in servers:
        box = (36, y, 684, y + 104)
        rr(d, box, 20, fill=SOFT if sel else (248, 250, 253),
           outline=BLUE if sel else LINE, width=3 if sel else 2)
        d.ellipse((62, y + 32, 102, y + 72), outline=BLUE, width=3)
        if sel:
            d.ellipse((73, y + 43, 91, y + 61), fill=BLUE)
            d.text((636, y + 50), "✓", font=FS(32), fill=BLUE, anchor="mm")
        text(d, (124, y + 18), name, 27, DARK, True)
        text(d, (124, y + 58), sub, 21, MUTED)
        boxes[name] = box
        y += 122
    annotate(d, boxes["JP-FREE#1"], 5, (640, 300))
    save(img, "proton-5-server.jpg")


def proton_6():
    img, d = browser("account.protonvpn.com/downloads")
    proton_form_top(d)
    para(d, 36, 286, "Dua ketukan terakhir: buat konfigurasinya, lalu unduh berkasnya.",
         23, MUTED, 620, 32)
    create = button(d, (36, 378, 684, 458), "1 · Create", (109, 74, 255), size=27)
    d.text((360, 492), "↓", font=FS(40), fill=MUTED, anchor="mm")
    dl = button(d, (36, 532, 684, 612), "2 · Download .conf", BLUE, size=27)
    rr(d, (36, 650, 684, 790), 22, fill=(241, 245, 249), outline=LINE, width=2)
    text(d, (64, 672), "museroom-jepang.conf", 25, DARK, True)
    para(d, 64, 714, "Isi berkas tidak ditampilkan — di dalamnya ada kunci rahasia.",
         22, MUTED, 580, 30)
    annotate(d, create, 1, (640, 330))
    annotate(d, dl, 2, (640, 700))
    save(img, "proton-6-unduh.jpg")


# ============================================================ 4) PASANG
def pasang_1():
    img, d = phone()
    home_screen(img, d)
    d = dialog(img, (56, 330, 664, 920))
    text(d, (96, 372), "+ Proxy Webshare", 32, DARK, True)
    para(d, 96, 424, "Tempel API key dari Webshare. Kunci tersimpan aman di HP ini.",
         23, MUTED, 520, 32)
    text(d, (96, 516), "API key (tersamar)", 23, MUTED, medium=True)
    masked_field(d, (96, 554, 624, 638))
    button(d, (96, 688, 330, 760), "Batal", (241, 245, 249), DARK)
    simpan = button(d, (356, 688, 624, 760), "Simpan proxy", BLUE, size=24)
    para(d, 96, 792, "Setelah tersimpan, proxy bisa dipilih di Ganti jalur.",
         22, MUTED, 520, 30)
    annotate(d, simpan, 1, (560, 1010))
    save(img, "pasang-1-proxy.jpg")


def pasang_2():
    img, d = phone()
    rr(d, (0, 0, 720, 190), 0, fill=CARD)
    status_bar(d)
    d.text((52, 122), "◀", font=FS(30), fill=DARK, anchor="mm")
    text(d, (96, 96), "Pilih berkas .conf", 30, DARK, True)
    text(d, (96, 140), "Unduhan", 23, MUTED)
    d.line((0, 190, 720, 190), fill=LINE, width=2)
    files = [("museroom-jepang.conf", "Baru saja diunduh · 1,2 KB", True),
             ("catatan-contoh.txt", "Kemarin · 4 KB", False),
             ("foto-contoh.jpg", "Kemarin · 812 KB", False),
             ("dokumen-contoh.pdf", "Minggu lalu · 240 KB", False)]
    boxes = {}
    y = 228
    for name, sub, sel in files:
        box = (36, y, 684, y + 118)
        d = shadow_card(img, box, 24)
        if sel:
            rr(d, box, 24, outline=BLUE, width=3)
        rr(d, (64, y + 28, 126, y + 90), 16, fill=SOFT if sel else (241, 245, 249))
        text(d, (95, y + 57), ".conf" if sel else "···", 17 if sel else 24, BLUE if sel else MUTED, True, anchor="mm")
        text(d, (150, y + 24), name, 26, DARK, sel)
        text(d, (150, y + 66), sub, 21, MUTED)
        boxes[name] = box
        y += 140
    para(d, 36, y + 20, "Ketuk berkas .conf dari Proton. Isinya tidak perlu dibuka.",
         23, MUTED, 620, 32)
    annotate(d, boxes["museroom-jepang.conf"], 2, (640, 560))
    save(img, "pasang-2-vpn.jpg")


def pasang_3():
    img, d = phone()
    home_screen(img, d)
    d = dialog(img, (56, 330, 664, 1010))
    text(d, (96, 372), "Ganti jalur", 34, DARK, True)
    para(d, 96, 424, "Pilih VPN Jepang untuk Akun Contoh.", 23, MUTED, 520, 32)
    boxes = route_options(d, 96, 496, 528, selected="VPN Jepang")
    button(d, (96, 880, 330, 952), "Batal", (241, 245, 249), DARK)
    button(d, (356, 880, 624, 952), "Pakai jalur ini", BLUE, size=23)
    annotate(d, boxes["VPN Jepang"], 3, (110, 1090))
    save(img, "pasang-3-ganti-jalur.jpg")


def pasang_4():
    img, d = phone()
    ip = chat_screen(img, d, banner="IP Jepang — VPN Proton jalan")
    annotate(d, ip, 4, (610, 380))
    save(img, "pasang-4-ip.jpg")


# ============================================================ 5) NOTIFIKASI
def shade_bg(img, d):
    for i in range(1280):
        t = i / 1280
        d.line((0, i, 720, i), fill=(int(24 + 26 * t), int(32 + 22 * t),
                                     int(58 + 60 * t)))
    status_bar(d, dark_text=False)
    text(d, (36, 84), "09.41", 54, (255, 255, 255), True)
    text(d, (36, 152), "Jumat, 1 Januari", 24, (219, 234, 254))


def notif_head(d, x, y, when="sekarang"):
    paste_rounded_cache = None
    text(d, (x + 64, y + 2), "MuseRoom", 23, MUTED, True)
    text(d, (x + 64, y + 32), f"· {when}", 20, MUTED)


def notif_1():
    img = Image.new("RGB", (720, 1280), (24, 32, 58))
    d = ImageDraw.Draw(img)
    shade_bg(img, d)
    d = shadow_card(img, (36, 240, 684, 430), 32)
    paste_rounded(img, DOOR_ICON, (64, 268, 116, 320), 14)
    d = ImageDraw.Draw(img)
    notif_head(d, 64, 270)
    d.text((636, 296), "⌄", font=FS(36), fill=MUTED, anchor="mm")
    text(d, (64, 336), "Akun butuh persetujuan", 28, DARK, True)
    text(d, (64, 380), "3 permintaan dari 2 akun contoh. Ketuk untuk detail.", 22, MUTED)
    # notifikasi lain yang redup (konteks)
    rr(d, (36, 462, 684, 580), 32, fill=(226, 232, 240))
    text(d, (64, 490), "Aplikasi lain", 22, MUTED, True)
    text(d, (64, 526), "Notifikasi contoh lainnya.", 23, MUTED)
    contoh_tag(d, y=1180)
    annotate(d, (36, 240, 684, 430), 1, (640, 560))
    save(img, "notif-1.jpg")


def notif_2():
    img = Image.new("RGB", (720, 1280), (24, 32, 58))
    d = ImageDraw.Draw(img)
    shade_bg(img, d)
    d = shadow_card(img, (36, 240, 684, 900), 32)
    paste_rounded(img, DOOR_ICON, (64, 268, 116, 320), 14)
    d = ImageDraw.Draw(img)
    notif_head(d, 64, 270)
    d.text((636, 296), "⌃", font=FS(36), fill=MUTED, anchor="mm")
    text(d, (64, 336), "Persetujuan dibutuhkan", 29, DARK, True)
    rows = [("Akun Contoh", "2 permintaan", "A"),
            ("Akun Contoh 2", "1 permintaan", "B")]
    y = 396
    for name, n, letter in rows:
        avatar(d, 96, y + 28, 26, letter, BLUE)
        text(d, (140, y + 2), name, 25, DARK, True)
        text(d, (140, y + 38), n, 21, MUTED)
        y += 88
    d.line((64, y + 6, 656, y + 6), fill=LINE, width=2)
    text(d, (64, y + 24), "Total", 26, MUTED, medium=True)
    text(d, (656, y + 18), "3 permintaan", 28, DARK, True, anchor="ra")
    b1 = button(d, (64, 716, 656, 788), "Izinkan", BLUE, size=26)
    b2 = button(d, (64, 804, 360, 872), "Selalu izinkan",
                (241, 245, 249), DARK, size=23)
    b3 = button(d, (376, 804, 656, 872), "Tolak", (254, 226, 226), RED, size=24)
    contoh_tag(d, y=1180)
    annotate(d, b1, 2, (640, 990))
    save(img, "notif-2.jpg")


def notif_3():
    img, d = phone()
    chat_screen(img, d)
    d = dim(img)
    d = shadow_card(img, (56, 330, 664, 1060), 32)
    text(d, (96, 372), "Log persetujuan", 32, DARK, True)
    text(d, (96, 420), "Riwayat keputusan dari notifikasi", 22, MUTED)
    logs = [("09.41", "Izinkan", "Akun Contoh · 3 permintaan", GREEN, GREEN_BG),
            ("09.12", "Selalu izinkan", "Akun Contoh 2", BLUE, SOFT),
            ("Kemarin", "Tolak", "Akun Contoh", RED, (254, 226, 226))]
    boxes = {}
    y = 478
    for when, act, sub, fg, bg in logs:
        box = (96, y, 624, y + 118)
        rr(d, box, 20, fill=(248, 250, 253), outline=LINE, width=2)
        chip(d, (120, y + 20, 120 + int(d.textlength(act, font=F(21, True))) + 40,
                 y + 62), act, bg, fg, 21)
        text(d, (600, y + 24), when, 21, MUTED, anchor="ra")
        text(d, (120, y + 74), sub, 22, MUTED)
        boxes[act] = box
        y += 138
    tutup = button(d, (356, 924, 624, 996), "Tutup", DARK)
    annotate(d, boxes["Izinkan"], 3, (110, 1090))
    save(img, "notif-3.jpg")


ALL = [
    pakai_1, pakai_2, pakai_3, pakai_4, pakai_5, pakai_6, pakai_7, pakai_8,
    webshare_1, webshare_2, webshare_3, webshare_4,
    proton_1, proton_2, proton_3, proton_4, proton_5, proton_6,
    pasang_1, pasang_2, pasang_3, pasang_4,
    notif_1, notif_2, notif_3,
]

if __name__ == "__main__":
    for fn in ALL:
        fn()
    files = sorted(OUT.glob("*.jpg"))
    total = sum(f.stat().st_size for f in files)
    print(f"\n{len(files)} berkas, total {total} byte ({total/1024:.1f} KB)")
