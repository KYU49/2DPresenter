# gen_output/ の絵から、目・口・あご・首・机の位置と、肌と眉の色を測り、assets/character.json に書き込む。
# 使い方: python tools/measure.py          (測った値を表示するだけ)
#         python tools/measure.py --write  (書き込む)
from common import *
from scipy import ndimage as ndi
C = json.loads(JSON.read_text(encoding="utf-8")); N = {}; note = []; K = 500/1024
ys, xs = np.mgrid[0:1024, 0:1024]
# --- 瞳の中心 ---
e = to_box(load(GEN/"05_eyes.png"), EYES, HEAD, (1024, 1024)); c = rgb_of(e); on_ = e[..., 3] > .5; iris = on_ & ((c.max(-1)-c.min(-1) > .16) | (c.max(-1) < .45))
lab, n = ndi.label(iris); z = ndi.sum(iris, lab, range(1, n+1)) if n else []
if n >= 2:
    two = sorted((np.argwhere(lab == i+1) for i in np.argsort(-z)[:2]), key=lambda p: p[:, 1].mean())
    N["eyes"] = [[round(518+float(p[:, 1].min()+p[:, 1].max())/2*K, 1), round(50+float(p[:, 0].min()+p[:, 0].max())/2*K, 1)] for p in two]
else: note.append("瞳を見つけられない。05 の絵を確かめる")
w = [np.where(q.any(a))[0] for q in (on_[:, :497], on_[:, 497:]) for a in (0, 1) if q.any()]
if len(w) == 4: N["head"] = {"eye_scale": [round(max(1.0, float(w[i].size+w[i+2].size)/2/s), 2) for i, s in enumerate((116.0, 67.0))]}
# --- 口 ---
src = to_box(load(IN/"full_body.png"), FULL, HEAD, (1024, 1024)); boxes = {}
for k, f in (("mouth_a", "06_head_closed_ah.png"), ("mouth_o", "07_head_smile_oh.png")):
    d = cv2.GaussianBlur(np.abs(load(GEN/f)-src).max(-1), (0, 0), 2) > .12; d &= (ys > 600) & (abs(xs-497) < 130); lab, n = ndi.label(d)
    if not n: note.append(f"{f} の口が閉じたままに見える"); continue
    i = int(np.argmax(ndi.sum(d, lab, range(1, n+1))))+1; q = np.argwhere(lab == i); boxes[k] = (q[:, 1].min(), q[:, 0].min(), q[:, 1].max(), q[:, 0].max())
if len(boxes) == 2:
    a = boxes["mouth_a"]; N["mouth"] = round(50+a[1]*K, 1); m = lambda b, s: [int(b[0]-s), int(b[1]-8), int(b[2]+s), int(b[3]+26)]
    N["head"] = dict(N.get("head", {}), mouth_a=m(a, 22), mouth_o=m(boxes["mouth_o"], 26), mouth_closed=[int(a[0]-14), int(a[1]-2), int(a[2]+16), int(a[1]+48)])
f = load(GEN/"04_face_base.png"); r = np.where((f[:, 440:560, 3] > .5).any(1))[0]; N["chin"] = round(50+r.max()*K-2)
sk = rgb_of(f)[(f[..., 3] > .99) & (ys > 560)]; N["colors"] = dict(skin_min=[round(float(v), 2) for v in np.median(sk, 0)*[.83, .64, .61]])
# --- 首・肩・足元 ---
body = to_box(load(GEN/"02_body.png"), FULL, FULL, (W, H)); A = body[..., 3] > .5; mid = A[:, 600:920]; wid = mid.sum(1); top = int(np.argmax(wid > 20)); first = np.median(wid[top+4:top+34])   # 羽などを避けて、顔の幅の中だけを見る
neck = int(np.argmax(wid[top+4:top+200] > np.median(wid[top+4:top+12])*1.2))+4
if not (wid[top+4:top+200] > first*1.2).any(): neck = 46
elif neck < 25:   # 首の横に襟が見えている服では、肌が終わる所を首の付け根とする
    c = rgb_of(body)[top:top+200, 600:920]; skin = (mid[top:top+200] & (c[..., 0] > .75) & (c[..., 1] > .4) & (c[..., 0]-c[..., 2] > .02)).sum(1); neck = int(np.argmax(skin[12:] < np.median(skin[4:34])*.7))+12
y = top+neck; cx = np.where(mid[top+4])[0].mean()+600; N["neck"] = [round(float(cx)), y+TOP]; N["shoulder"] = y+TOP+38; N["mirror"] = round(float(np.where(A[y+60:y+260].any(0))[0][[0, -1]].mean()))
# --- 机の上端 ---
p = next(iter(sorted(GEN.glob("21_*.png"))), None)
if p:
    k = to_box(load(p), FULL, FULL, (W, H))[..., 3] > .5; x = np.where(k.any(0))[0]; w = x[-1]-x[0]; t = [int(np.argmax(k[:, q])) for q in range(x[0]+w//4, x[-1]-w//4, 10) if k[:, q].any()]
    N["desk"] = int(np.median(t))+TOP
    if max(t)-min(t) > 12: note.append(f"21 の机の上端がまっすぐでない({min(t)+TOP}〜{max(t)+TOP})")
# --- 髪の色から眉の色を決める ---
h = np.vstack([q[q[..., 3] > .98][:, :3] for q in (load(GEN/"01_back_hair.png"), load(GEN/"03_front_hair.png"))]); N["colors"]["brow"] = [round(float(q), 2) for q in np.clip(np.median(h, 0)*.9, .05, .6)]
for k, v in N.items():
    for kk, vv in (v.items() if isinstance(v, dict) else [(None, v)]):
        old = C[k][kk] if kk else C[k]
        if old != vv: print(f"{k}{'.'+kk if kk else ''}: {old} → {vv}")
for m in note: print("★"+m)
if "--write" in sys.argv: save_cfg({**C, **{k: {**C[k], **v} if isinstance(v, dict) else v for k, v in N.items()}}); print("assets/character.json に書き込みました")
