# 目盛りと、character.json に書いた位置を重ねた確認画像を作る。数字は立ち絵の座標。
# 使い方: python tools/marks.py 出力フォルダ          (gen_output/ にある絵から作れるだけ作る)
#         python tools/marks.py 出力フォルダ 画像.png  (任意の画像に px の目盛りを付ける。目の位置を読むときに使う)
from common import *
from PIL import ImageDraw, ImageFont
out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True); font = ImageFont.load_default(20)
def draw(im, area, scale, step, marks, name, top=0):   # top: 画像の上端の y
    x, y, w, h = area; bg = Image.new("RGBA", im.size, (150, 190, 215, 255)); bg.alpha_composite(im)
    g = bg.convert("RGB").crop((int(x), int(y-top), int(x+w), int(y-top+h))).resize((int(w*scale), int(h*scale)), Image.LANCZOS); d = ImageDraw.Draw(g)
    for i in range(int(np.ceil(x/step)), int((x+w)/step)+1):
        p = (i*step-x)*scale; d.line([(p, 0), (p, g.height)], fill=(255, 255, 0) if i % 5 == 0 else (90, 140, 255), width=1)
        if i % 5 == 0: d.text((p+3, 2), str(i*step), fill=(200, 0, 0), font=font)
    for i in range(int(np.ceil(y/step)), int((y+h)/step)+1):
        p = (i*step-y)*scale; d.line([(0, p), (g.width, p)], fill=(255, 255, 0) if i % 5 == 0 else (90, 140, 255), width=1)
        if i % 5 == 0: d.text((2, p+2), str(i*step), fill=(200, 0, 0), font=font)
    for label, p in marks.items():
        if np.ndim(p) == 0: q = (p-y)*scale; d.line([(0, q), (g.width, q)], fill=(255, 0, 160), width=3); d.text((g.width*.55, q+2), label, fill=(255, 0, 160), font=font)
        else: a, b = (p[0]-x)*scale, (p[1]-y)*scale; d.ellipse([a-9, b-9, a+9, b+9], outline=(255, 0, 160), width=4); d.text((a+12, b-12), label, fill=(255, 0, 160), font=font)
    g.save(out/name); print(out/name)
if len(sys.argv) > 2:
    im = Image.open(sys.argv[2]).convert("RGBA"); k = 1400/max(im.size); draw(im, (0, 0, *im.size), k, max(10, round(max(im.size)/60/10)*10), {}, "marks.png"); b = im.getchannel("A").getbbox()
    w = (b[2]-b[0])*.8; draw(im, ((b[0]+b[2]-w)/2, b[1], w, w), 1400/w, max(5, round(w/50/5)*5), {}, "marks_head.png"); sys.exit()
C = CFG; full = Image.open(IN/"full_body.png").convert("RGBA")
def pic(n, box):
    f = GEN/n
    if not f.exists(): return None
    a = to_box(load(f), box, FULL, (W, H)); t = out/"_t.png"; save(a, t); im = Image.open(t).convert("RGBA"); im.load(); t.unlink(); return im
eyes = {"eye": C["eyes"][0], "eye ": C["eyes"][1]}
draw(full, HEAD, 2.4, 10, {**eyes, "mouth": C["mouth"], "chin": C["chin"], "neck": C["neck"], "shoulder": C["shoulder"]}, "marks_face.png", TOP)
h = C["head"]; big = full.crop((518, 50-TOP, 1018, 550-TOP)).convert("RGBa").resize((1024, 1024), Image.LANCZOS).convert("RGBA")
pts = {f"{n}{i+1}": p for n, b in zip("LR", h["brows"]) for i, p in enumerate(b)} | {f"{k}{s}": h[k][i:i+2] for k in ("mouth_closed", "mouth_a") for s, i in (("", 0), (" ", 2))}
draw(big, (230, 380, 540, 400), 2.6, 10, pts, "marks_brow.png")   # 頭の座標(1024px)。眉の点と、口を切り取る範囲
draw(full, FULL, 1400/H, 50, {"shoulder": C["shoulder"], "waist": C["waist"], "foot": C["foot"], "upper_box end": C["upper_box"][1]+C["upper_box"][3]}, "marks_body.png", TOP)
for n, box, name, m in (("08_pose_clasp.png", FULL, "marks_rest.png", {"rest_elbow": C["rest_elbow"]}), ("10_pose_desk_b.png", FULL, "marks_desk.png", {"desk": C["desk"], "rest_elbow": C["rest_elbow"]}),
        ("12_pose_stand_explain.png", BOX, "marks_show.png", {"show_elbow": C["show_elbow"], "show_wrist": C["show_wrist"]}), ("13_pose_wave.png", BOX, "marks_wave.png", {"wave_elbow": C["wave_elbow"], "wave_wrist": C["wave_wrist"], "mirror": [C["mirror"], C["shoulder"]]})):
    im = pic(n, box)
    if im: draw(im, (168, 20, 1200, 1200) if box == BOX or "rest" in name else (0, 600, W, min(H, 1600)-600 if H < 1600 else 1000), 1.1, 20, m, name, TOP)
