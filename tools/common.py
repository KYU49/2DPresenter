# 画像の読み書きと座標合わせの共通処理。色は乗算済みアルファの float(0..1)で扱う。
# キャラクターごとの数値は assets/character.json にあり、ここでは CFG として読む。
import cv2, json, numpy as np, sys
from pathlib import Path
from PIL import Image
BASE = Path(__file__).resolve().parent.parent
IN, GEN, OUT = BASE/"gen_input", BASE/"gen_output", BASE/"assets"
JSON = OUT/"character.json"; CFG = json.loads(JSON.read_text(encoding="utf-8"))
W, H = CFG["canvas"]                    # 立ち絵の大きさ
TOP = CFG.get("top", 0)                 # 立ち絵の上端の y。頭の上に高い飾りがあるキャラクターでは負になる
FULL  = (0, TOP, W, H)
HEAD  = (518, 50, 500, 500)             # 両目の位置をそろえるので、頭の範囲はどのキャラクターも同じ
EYES  = (623, 170, 270, 270)
BOX   = (168, 20, 1200, 1200)           # 11〜18 の上半身の絵が写す範囲
UPPER = tuple(CFG["upper_box"])
EYE_AT = ((709.2, 306.1), (812.4, 306.1))   # 立ち絵を合わせるときの、両目の置き場所
# 基準の体つき(紗奇)からの高さのずれ: 口・首・肩
DM, DN, DS = CFG["mouth"]-366.6, CFG["neck"][1]-432, CFG["shoulder"]-470
# 生成した画像の大きさ(番号ごと)。違う大きさで届いたら、読むときにこの大きさへ直す
HALF = (W//2, H//2)
SIZE = {n: HALF for n in ("01", "02", "08", "09", "10", "19", "20", "21")} | {n: (1024, 1024) for n in ("03", "04", "05", "06", "07", "11", "12", "13", "14", "15", "16", "17", "18")}
def save_cfg(c):
    import re
    s = json.dumps(c, ensure_ascii=False, indent=2)
    JSON.write_text(re.sub(r"\[[^\[\]{}\"]*\]", lambda m: " ".join(m[0].split()).replace("[ ", "[").replace(" ]", "]"), s)+"\n", encoding="utf-8", newline="\n")
def load(p):
    im = Image.open(p).convert("RGBA"); want = SIZE.get(Path(p).name[:2]) if Path(p).parent == GEN else None
    if want and im.size != want: im = im.convert("RGBa").resize(want, Image.LANCZOS).convert("RGBA")
    a = np.asarray(im, np.float32)/255
    a = a.copy(); a[..., :3] *= a[..., 3:]; return a
def save(a, p):
    al = np.clip(a[..., 3:], 0, 1); rgb = np.where(al > 1/512, a[..., :3]/np.maximum(al, 1e-6), 0)
    Image.fromarray((np.clip(np.concatenate([rgb, al], -1), 0, 1)*255+.5).astype(np.uint8)).save(p)
def to_box(a, src, dst, size):
    """src の範囲を写した画像 a を、dst の範囲・size(w,h) の画像に写し直す"""
    h, w = a.shape[:2]; sx, sy = w/src[2], h/src[3]; dx, dy = size[0]/dst[2], size[1]/dst[3]
    k = max(sx/dx, sy/dy)
    if k > 1.01: a = cv2.GaussianBlur(a, (0, 0), 0.42*k)   # 縮小時の折り返しを防ぐ
    M = np.float32([[sx/dx, 0, (dst[0]-src[0])*sx + .5*sx/dx - .5], [0, sy/dy, (dst[1]-src[1])*sy + .5*sy/dy - .5]])
    r = cv2.warpAffine(a, M, size, flags=(cv2.INTER_CUBIC if k <= 1.01 else cv2.INTER_LINEAR)|cv2.WARP_INVERSE_MAP, borderValue=0)
    return np.clip(r, 0, 1)
def over(b, f): return f + b*(1-f[..., 3:])
def on(a, c=(0, .63, 1)):
    return (np.clip(a[..., :3] + np.float32(c)*(1-a[..., 3:]), 0, 1)*255).astype(np.uint8)
def rgb_of(a): return a[..., :3]/np.maximum(a[..., 3:], 1e-3)
def tint(c, axis): return c[..., 0]*axis[0]+c[..., 1]*axis[1]+c[..., 2]*axis[2]   # 服と髪などを見分ける、色の物差し
