# 生成した画像を点検する: 大きさ、本物の透明か、渡した画像からのずれ(元の絵の座標での拡大率・回転・移動量)。
# 使い方: python tools/check_align.py   (gen_output/ の 01〜21 を全部調べる)
from common import *
SRC = {"01": "full_body", "02": "full_body", "03": "crop_upper", "04": "crop_head", "05": "crop_eyes", "06": "crop_head", "07": "crop_head",
       "08": "full_body", "09": "full_body", "10": "full_body", "11": "pose_desk_upper", "12": "pose_clasp_upper", "13": "pose_clasp_upper"}
# 14〜21 は、それぞれの元にした生成画像と比べる
FROM = {"14": "11_pose_desk_explain.png", "15": "11_pose_desk_explain_right.png", "16": "12_pose_stand_explain.png", "17": "12_pose_stand_explain_right.png", "18": "13_pose_wave.png", "19": "09_pose_down.png", "21": "10_pose_desk_b.png"}
SRC |= {k: None for k in FROM} | {"20": "full_body"}
def gray(a):
    al = a[..., 3:4]/255.; return cv2.cvtColor((a[..., :3]*al+160*(1-al)).astype(np.uint8), cv2.COLOR_RGB2GRAY)
for p in sorted(GEN.glob("*.png")):
    if p.name[:2] not in SRC: continue
    g = np.array(Image.open(p).convert("RGBA")); h, w = g.shape[:2]; warn = []
    clear = float((g[..., 3] == 0).mean())
    if clear < .05 and p.name[:2] != "05": warn.append("透明な部分がほとんどない")
    ew, eh = SIZE[p.name[:2]]
    if abs(w/h-ew/eh) > .01: warn.append("縦横比が違う")
    r = Image.open(GEN/FROM[p.name[:2]] if p.name[:2] in FROM else IN/f"{SRC[p.name[:2]]}.png").convert("RGBa").resize((w, h), Image.LANCZOS).convert("RGBA"); r = np.array(r)
    s = cv2.SIFT_create(6000, contrastThreshold=0.01)
    k1, d1 = s.detectAndCompute(gray(g), (g[..., 3] > 200).astype(np.uint8)*255); k2, d2 = s.detectAndCompute(gray(r), None)
    m = [a for a, b in cv2.BFMatcher().knnMatch(d1, d2, k=2) if a.distance < .75*b.distance] if d1 is not None and d2 is not None else []
    M = cv2.estimateAffinePartial2D(np.float32([k1[i.queryIdx].pt for i in m]), np.float32([k2[i.trainIdx].pt for i in m]), ransacReprojThreshold=2, maxIters=8000)[0] if len(m) >= 6 else None
    if M is None: pos = "対応点が足りず、ずれは測れない(04 のように目鼻を消した絵では普通)"
    else:
        z = float(np.hypot(M[0, 0], M[1, 0])); c = np.array([w/2, h/2, 1]); d = M@c-c[:2]
        pos = f"拡大率{z:.4f} 回転{np.degrees(np.arctan2(M[1, 0], M[0, 0])):.2f}度 ずれ({d[0]:.1f},{d[1]:.1f})px"
        if abs(z-1) > .005 or np.abs(d).max() > w/500: warn.append("位置がずれている")
    print(f"{p.name}: {w}x{h} 透明{clear:.0%} {pos}" + ("  ★" + "、".join(warn) if warn else "  合格"))
