# 立ち絵から、画像生成に渡す絵を gen_input/ に作る。
# 新しいキャラクター: python tools/make_crops.py 立ち絵.png --name 名前 --eyes 左目x 左目y 右目x 右目y
#   両目の瞳の中心(立ち絵の px。左右は画面で見た向き)が決まった位置に来るように拡大・移動し、assets/character.json を初期値で作り直す。
# 範囲だけ変えて作り直す: python tools/make_crops.py      (gen_input/full_body.png から切り出す)
import argparse
from common import *
import common
ap = argparse.ArgumentParser(); ap.add_argument("src", nargs="?"); ap.add_argument("--name"); ap.add_argument("--eyes", nargs=4, type=float); a = ap.parse_args()
IN.mkdir(exist_ok=True); GEN.mkdir(exist_ok=True)
HIDDEN = (140, 136, 131)   # 透明な画素の下に入れておく色。黒髪とも白い服とも区別できる灰色
def clean(im):
    q = np.array(im); q[q[..., 3] == 0] = (*HIDDEN, 0); return Image.fromarray(q)
def specks(im, limit=16):  # 本体から離れた、ほぼ透明な点を消す
    q = np.array(im); n, lab, st, _ = cv2.connectedComponentsWithStats((q[..., 3] > 0).astype(np.uint8), connectivity=8)
    if n <= 2: return im
    main = 1+int(np.argmax(st[1:, cv2.CC_STAT_AREA])); peak = np.zeros(n, np.int32); np.maximum.at(peak, lab.ravel(), q[..., 3].ravel().astype(np.int32))
    q[np.array([i not in (0, main) and peak[i] <= limit for i in range(n)])[lab]] = 0; return Image.fromarray(q)
im = Image.open(a.src or IN/"full_body.png").convert("RGBA")
if np.asarray(im)[..., 3].min() > 0: sys.exit("背景が透明ではありません。背景を透明にした立ち絵を使ってください")
im = specks(im)
if a.eyes:
    x0, y0, x1, y1 = a.eyes; k = (EYE_AT[1][0]-EYE_AT[0][0])/np.hypot(x1-x0, y1-y0)
    cx, cy = (EYE_AT[0][0]+EYE_AT[1][0])/2, EYE_AT[0][1]; tx, ty = cx-k*(x0+x1)/2, cy-k*(y0+y1)/2
    box = im.getchannel("A").point(lambda v: 255 if v > 16 else 0).getbbox(); l, t, r, b = box[0]*k+tx, box[1]*k+ty, box[2]*k+tx, box[3]*k+ty
    top = min(0, int(np.floor((t-24)/4)*4))   # 頭の上に高い飾りがあれば、上に余白を足す
    h = 2048 if b+24-top <= 2048 else int(np.ceil((b+76-top)/4)*4); print(f"{k:.3f}倍。体の範囲: 左{l:.0f} 上{t:.0f} 右{r:.0f} 下{b:.0f}、キャンバス {W}x{h}、上端 {top}")
    if l < 0 or r > W: print("★立ち絵が横の端からはみ出す。腕を体に近づけた立ち絵にするか、目の位置を確かめる")
    if k > 1.6: print("★立ち絵が小さい。もっと大きな絵のほうがきれいに仕上がる")
    q = np.asarray(im, np.float32)/255; q = q.copy(); q[..., :3] *= q[..., 3:]
    q = to_box(q, (tx, ty, im.width*k, im.height*k), (0, top, W, h), (W, h)); save(q, IN/"full_body.png"); im = Image.open(IN/"full_body.png")
    # 口・首などの高さは、標準の体つきの比率で仮に置く。絵ができたら measure.py と目で直す
    f = (b-432)/(2480-432); y = lambda v: round(432+(v-432)*f); c = dict(CFG, name=a.name or "名前", canvas=[W, h], top=top, desk=y(1082), waist=y(1000), foot=y(2280))
    c.update(eyes=[list(p) for p in EYE_AT], mouth=366.6, chin=416, neck=[760, 432], shoulder=470, mirror=761, upper_box=[353, min(12, int(t)-8), 830, 830], back_hair_box=[0, top, W, h], hair_end=640,
             rest_elbow=[1028, y(820)], show_elbow=[991, y(820)], show_wrist=[1139, y(625)], wave_elbow=[543, y(793)], wave_wrist=[479, y(547)], arm_box=[0, 300, W, min(h+top, y(1480))-300],
             camera={"wide": [min(10, int(t)-40), y(2110)], "bust": [min(25, int(t)-40), y(1275)], "full": [min(-20, int(t)-40), int(b)+100]}, back_hair_cut=None, not_arm=[], plain_desk=None)
    c["head"] = dict(CFG["head"], mouth_closed=[440, 648, 560, 700], mouth_a=[430, 640, 568, 735], mouth_o=[445, 640, 552, 735], ear_cut=None, mirror_lower_lash=False, match_skin=True, face_line=1)
    c["colors"] = dict(skin_min=CFG["colors"]["skin_min"], inner_hair=None, brow=CFG["colors"]["brow"]); c["words"] = dict.fromkeys(CFG["words"], None); save_cfg(c); U = tuple(c["upper_box"]); TOP = top; print("assets/character.json を作り直しました。次は words を書き換えて make_prompts.py")
else: U = UPPER
for name, (x, y, w, h), o in (("crop_head", HEAD, 2048), ("crop_upper", U, 2048), ("crop_eyes", EYES, 1536)):
    clean(im.crop((x, y-TOP, x+w, y-TOP+h)).convert("RGBa").resize((o, o), Image.LANCZOS).convert("RGBA")).save(IN/f"{name}.png")
clean(im).save(IN/"full_body.png"); print("gen_input/ に4枚を作りました")
