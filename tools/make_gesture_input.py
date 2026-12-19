# 手ぶりの画像(11〜13)の生成に渡す、上半身の切り抜きを作る。背景は透明のまま。
import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import *
HIDDEN = np.float32([140, 136, 131])    # 透明な画素の下の色。黒髪と区別できる灰色(make_crops.py と同じ)
src = load(IN/"full_body.png"); lo = to_box(src, FULL, FULL, HALF); sc = []
for g, o in (("10_pose_desk_b.png", "pose_desk_upper.png"), ("08_pose_clasp.png", "pose_clasp_upper.png")):
    a = load(GEN/g); u = to_box(a, FULL, FULL, (W, H))
    u = np.clip(u+.55*(u-cv2.GaussianBlur(u, (0, 0), 1.6)), 0, 1); u[..., :3] = np.minimum(u[..., :3], u[..., 3:])
    d = (cv2.GaussianBlur(np.abs(a-lo).max(-1), (0, 0), 1.2) < .03).astype(np.uint8)   # 元の絵と同じ部分は元の絵の画素を使う
    m = cv2.resize(cv2.morphologyEx(d, cv2.MORPH_OPEN, np.ones((9, 9), np.uint8)), (W, H), interpolation=cv2.INTER_NEAREST)
    k = cv2.GaussianBlur(cv2.erode(m, np.ones((9, 9), np.uint8)).astype(np.float32), (0, 0), 1.5)[..., None]
    c = to_box(u*(1-k)+src*k, FULL, BOX, (2048, 2048)); save(c, IN/o)
    q = np.array(Image.open(IN/o)); q[q[..., 3] < 3] = 0; q[q[..., 3] == 0, :3] = HIDDEN.astype(np.uint8); Image.fromarray(q).save(IN/o)
    print(o, q.shape, "透明", round(float((q[..., 3] == 0).mean()), 3), "四隅の透明度", q[0, 0, 3], q[0, -1, 3], q[-1, 0, 3], q[-1, -1, 3]); sc.append(cv2.resize(on(load(IN/o), (.75, .9, .75)), (1000, 1000), interpolation=cv2.INTER_AREA))
if len(sys.argv) > 1: Image.fromarray(np.hstack(sc)).save(sys.argv[1]+"/gesture_in.png")
