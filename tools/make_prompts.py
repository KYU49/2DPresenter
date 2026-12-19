# assets/character.json の words から、このキャラクター用の「生成指示書.md」を作る。
# 使い方: python tools/make_prompts.py
from common import *
K = {"clothes": "腕と髪を除いた服装を、首から足まで順に(例: neck, white shirt, navy blazer, pleated skirt, legs, shoes)。羽など背中の飾りもここに入れる", "sleeves": "袖と袖口(例: navy sleeves with white cuffs。半袖なら short sleeves, bare forearms)",
     "front": "胸元(例: buttoned blazer front)", "lower": "腰のあたりの服(例: belt and skirt)", "bottom": "下半身の服(例: skirt、trousers)",
     "front_hair": "前から見える髪(例: the crown, the side-swept fringe, and the two braids lying on the chest)。ツインテールなど頭の横の髪と、帽子・冠・ヘッドホンなど頭と一緒に動く飾りもここに入れる", "back_hair": "後ろ髪の色、髪先の高さ、front_hair に入れたので描かないもの。なければ空", "desk": "机の高さ(例: its top lies a little below the waist)", "logo": "机に名前のロゴを入れるなら true、入れないなら false"}
w = CFG.get("words", {}); miss = [k for k in K if k not in w or (w[k] == "" and k != "back_hair") or w[k] is None]
if miss: sys.exit("assets/character.json の words に、立ち絵を見て英語で書き込んでください:\n"+"\n".join(f"  {k}: {K[k]}" for k in miss))
w = type("Words", (), w)
OUTP = "OUTPUT: one PNG with true alpha transparency, same canvas and same placement as the attached picture. Every empty pixel has alpha 0. Do not paint a checkerboard, a flat backdrop, or a light rim around the edges."
STYLE = "Keep the original drawing style, line weight and colors. No zooming, cropping or re-centering."
SAME = "LOCKED: everything I did not list stays pixel-for-pixel where it is, with the same drawing style, line weight and colors. No zooming, cropping or re-centering."
def ask(task, *p, lock): return "\n".join(["TASK: "+task, *("- "+q for q in p if q), lock, OUTP])
edit = lambda t, *p: ask(t, *p, lock=SAME)
part = lambda t, *p: ask(t, *p, lock=STYLE)
ARMS = f"Same {w.sleeves} and same nail color. Five fingers per hand."
CUT = "Nothing of either hand or sleeve may be cut off by the picture edge."
def explain(side, stand):
    o = {"left": "right", "right": "left"}[side]
    return edit(f"Give this presenter an explaining gesture with one arm. Only the arm at the {side.upper()} edge of the picture moves.",
        f"Elbow near the waist, forearm swung outward to the {side}, hand at the level of the chest or a little below.",
        "The hand is open and relaxed, palm facing up and slightly toward us, as if presenting a topic.",
        f"Hand, wrist and forearm sit over empty space beside the body. Leave a gap to the hair, the face and the {w.front}.",
        f"Same {w.sleeves}; loose fabric drops from the forearm by its own weight.",
        f"The other arm ({o} side) does not move: its hand keeps {'resting lightly at the front of the waist' if stand else 'lying relaxed on the desk'}. Draw the fingers that the moved hand used to cover, five in total.",
        f"Fill in the {w.lower}{'' if stand else ' and the desk surface'} that the moved arm used to cover.",
        CUT+(f" The {w.bottom} runs out of the bottom edge; add no legs and no desk." if stand else ""))
def arms(stand=True): return part("Extract both arms of this character as a separate layer.",
        f"Wanted: the two arms from the shoulder seam to the fingertips, with {w.sleeves}, each exactly where it is now.",
        "Not wanted: head, hair, neck, torso, clothing of the body, legs"+("." if stand else ", desk, shadows on the desk."),
        "Draw each arm whole, also where hair covers the shoulder now. Close it with a smooth round edge at the shoulder seam.",
        "The two arms are separate shapes; the area between them is empty.")
P = {
"01": ("後ろ髪", "01_back_hair", "full_body", part("Extract the back hair of this character as a separate layer.",
    "Wanted: only the hair that falls behind the head and shoulders.", "Not wanted: face, fringe, hair in front of the shoulders, body, clothing, limbs.",
    "The area that the head and torso were covering must be filled with hair too, from the top of the head to the ends, so the layer has no gap when the head moves.",
    "Fill that area with the shadowed tone of the hair's underside and quiet strand lines. "+w.back_hair), "頭と体のあった所も髪で埋まり、穴や顔の輪郭が残っていない"),
"02": ("体(腕なし)", "02_body", "full_body", part("Extract the body of this character without head, hair and arms.",
    f"Wanted: {w.clothes}.", "Not wanted: head, any hair, both arms with their sleeves and hands.", "Close each shoulder with a smooth round edge at the sleeve seam.",
    "Redraw the clothing that hair and sleeves were covering so that seams, patterns and shading run on without a break.", "Let the neck continue a little higher, under the place where the chin was."), "腕・袖・髪が残っていない。服の柄が途切れていない"),
"03": ("前髪と横髪", "03_front_hair", "crop_upper", part("Extract the front hair of this character as a separate layer.",
    f"Wanted: {w.front_hair}.", "Every lock is drawn whole, from its root to its tip.", "Not wanted: skin, ears, back hair, neck, clothing, arms."), "肌や後ろ髪が混ざっていない。毛先が切れていない"),
"04": ("目鼻のない顔", "04_face_base", "crop_head", part("Make a blank face layer from this portrait.",
    "Wanted: the skin of the face with its contour and chin, the blush if there is any, and both ears drawn whole.", "Delete the eyes, lashes, brows, nose, lips, hair and neck without leaving any trace lines.",
    "Cover the deleted spots, and the forehead and temples behind the fringe, with even skin in the same soft shading."), "目・鼻・口の線が残っていない"),
"05": ("白目と瞳", "05_eyes", "crop_eyes", part("Make an eyeball layer from this close-up.",
    "Wanted: the two eye whites and the two irises with pupils, nothing else.", "Draw each eye white in its entire shape, also where a lid or lashes lie over it now. A light gray shade runs along its upper edge.",
    "Draw each iris as an entire circle, also where the upper lid cuts it off now.", "Delete lashes, lid lines and lid shade. Delete the white light spots and fill them with the surrounding iris color.", "Delete skin, hair, nose and lips."), "瞳が上まで丸い。まつ毛と白い光の点が消えている"),
"06": ("閉じた目と「あ」の口", "06_head_closed_ah", "crop_head", edit("Change the eyes and the mouth of this portrait.",
    "Eyes: closed as in a calm blink. Draw one curved lash line per eye that bows downward, placed halfway between the present upper and lower lid. Plain skin replaces the rest of the eye.",
    "Mouth: open, saying a Japanese A (あ). Keep the present mouth width; the opening is slightly less high than wide and grows downward from the present lip line. Inside: dark red, a narrow strip of the top teeth, and the tongue below."), "目と口のほかが変わっていない"),
"07": ("笑った目と「お」の口", "07_head_smile_oh", "crop_head", edit("Change the eyes and the mouth of this portrait.",
    "Eyes: shut in a joyful smile. Draw one lash line per eye that bows upward like an arch, where the eye is now. Plain skin replaces the rest of the eye.",
    "Mouth: saying a Japanese O (お). A small, round, dark opening in the place of the present mouth, half its width."), "目と口のほかが変わっていない"),
"08": ("立ち姿・手を組む", "08_pose_clasp", "full_body", edit("Change the pose of both arms: hands joined in front.",
    "Both arms hang down and meet in front of the waist; one hand rests softly on the other, like a polite host.", ARMS), "腕と袖のほかが変わっていない。指が5本ずつ"),
"09": ("立ち姿・腕を下ろす", "09_pose_down", "full_body", edit("Change the pose of both arms: arms at the sides.",
    "Both arms hang loosely next to the body, hands open and at ease beside the thighs.", ARMS), "腕と袖のほかが変わっていない。指が5本ずつ"),
"10": ("机に手を置く", "10_pose_desk_b", "full_body", edit("Seat this character's hands on a news desk."+(" The second attached picture is the name logo." if w.logo else ""),
    f"Draw a white, softly rounded presenter desk in front of the character. Seen from the front, {w.desk}; it is clearly wider than the character and reaches the lower part of the picture.",
    "The front is a light panel framed by a thin warm glowing line"+(", with the attached logo centered on it. Copy the logo exactly." if w.logo else ". No text."),
    "Both forearms lie on the desk top, hands relaxed, one over the other. "+ARMS, "The desk covers the lower body. Head, face, hair and upper body do not move."), "頭と上半身の位置が元の絵と同じ。机の上端が水平"+("。ロゴの字が崩れていない" if w.logo else "")),
"19": ("腕だけ・腕を下ろす", "19_arms_down", "gen_output/09_pose_down", arms(), "腕だけ"),
"20": ("腕だけ・元の立ち絵", "20_arms_open", "full_body", arms(), "腕だけ"),
"21": ("机だけ", "21_desk", "gen_output/10_pose_desk_b", part("Extract the desk of this picture as a separate layer.",
    "Wanted: the whole desk, top surface and front panel, exactly where it is now.", "Not wanted: the character, hands, sleeves, and the shadows they cast.", "Redraw the desk surface that arms and hands were covering, with a straight rear edge."), "腕・手・影が残っていない。机の位置が変わっていない"),
"11-1": ("机・画面の右側の手で説明", "11_pose_desk_explain", "pose_desk_upper", explain("right", False), "手"), "11-2": ("机・画面の左側の手で説明", "11_pose_desk_explain_right", "pose_desk_upper", explain("left", False), "手"),
"12-1": ("立ち姿・画面の右側の手で説明", "12_pose_stand_explain", "pose_clasp_upper", explain("right", True), "手"), "12-2": ("立ち姿・画面の左側の手で説明", "12_pose_stand_explain_right", "pose_clasp_upper", explain("left", True), "手"),
"13": ("手を振る", "13_pose_wave", "pose_clasp_upper", edit("Let this character wave goodbye with one arm. Only the arm at the LEFT edge of the picture moves.",
    "Elbow bent, a little away from the body, between waist and chest. The forearm goes up, almost vertical, leaning slightly outward.", "The hand is next to the face, between chin and cheek. Palm toward us, five fingers up, loosely apart.",
    "Draw the middle moment of the wave: wrist straight, no motion lines, no extra hand.", "Hand, wrist and forearm stay over empty space. Leave a clear gap to the hair, because the arm will be swung left and right later.",
    f"Same {w.sleeves}; loose fabric slips down slightly and hangs from the forearm.", "The other arm (right side) does not move: its hand stays at the front of the waist. Draw the fingers that the moved hand used to cover, five in total.",
    f"Fill in the {w.lower} that the moved arm used to cover. The {w.bottom} runs out of the bottom edge; add no legs and no desk.", CUT), "手と髪の間にすき間がある。ほかは手"),
"14": ("腕だけ・11-1 から", "14_arms_desk", "gen_output/11_pose_desk_explain", arms(False), "腕だけ"), "15": ("腕だけ・11-2 から", "15_arms_desk_right", "gen_output/11_pose_desk_explain_right", arms(False), "腕だけ"),
"16": ("腕だけ・12-1 から", "16_arms_stand", "gen_output/12_pose_stand_explain", arms(), "腕だけ"), "17": ("腕だけ・12-2 から", "17_arms_stand_right", "gen_output/12_pose_stand_explain_right", arms(), "腕だけ"), "18": ("腕だけ・13 から", "18_arms_wave", "gen_output/13_pose_wave", arms(), "腕だけ")}
def item(n):
    t, f, g, p, c = P[n]; g = "`"+(g if "/" in g else "gen_input/"+g)+".png`"+(" と、机に入れる名前のロゴ画像" if n == "10" and w.logo else "")
    c = c.replace("ほかは手", "ほかは下の「手の絵の条件」").replace("腕だけ", "下の「腕だけの絵の条件」") if c != "手" else "下の「手の絵の条件」"
    return f"### {n} {t} → `gen_output/{f}.png`\n渡す画像: {g}\n\n```text\n{p}\n```\n\n合格の条件: {c}。\n"
one, two = [list(P)[i:j] for i, j in ((0, 13), (13, None))]
size = f"{HALF[0]}×{HALF[1]}"
DOC = f"""# 画像の生成指示書({CFG['name']})

立ち絵から、動画に必要な部品の絵を作るための指示書です。全部で{len(P)}枚あり、2回に分けて作ります。画像生成には Gemini の Nano Banana 3 を使います。
渡す画像と、できた絵を仕上げる手順は [AGENTS.md](AGENTS.md) にあります。

## 頼み方
- 1枚ごとに新しい会話を開き、「渡す画像」を付けて、英文をそのまま貼ります。
- できた絵はダウンロードボタンで保存し、見出しに書いた名前で置きます。コピーやスクリーンショットでは透明が消えます。
- 大きさは、`full_body.png` から作る絵と 19・21 が {size}、ほかが 1024×1024 です。縦横比が同じなら、違う大きさでも使えます。

## 1回目({len(one)}枚)

{chr(10).join(item(n) for n in one)}
1回目がそろったら `python tools/make_gesture_input.py` を実行します。2回目に渡す `pose_desk_upper.png` と `pose_clasp_upper.png` が `gen_input/` にできます。

## 2回目({len(two)}枚)

{chr(10).join(item(n) for n in two)}
## 手の絵の条件(11〜13)
- 上げた手と袖が、髪・顔・胸元に重なっていない。
- 両手とも指が5本で、手や袖が画像の端で切れていない。
- 顔・髪・胴体が、渡した画像から変わっていない。
- 頼んだ側の手が上がっている。

## 腕だけの絵の条件(14〜20)
- 左右の腕だけが残り、体・髪・机が消えている。
- 腕の形と位置が、渡した画像と同じ。
- 左右の腕がつながっていない。

## うまくいかないとき
| 様子 | 直し方 |
|---|---|
| 市松模様や白い背景が描かれた | 新しい会話でやり直す |
| 頼んでいない所まで描き直された | LOCKED の行に、変わってしまった部分の名前を足す |
| 位置がずれた | `python tools/check_align.py` が合格ならそのまま使える |
| 消したはずのものが残った | その部分の名前を挙げて、もう一度消すよう頼む |
"""
(BASE/"生成指示書.md").write_text(DOC.replace(" \n", "\n"), encoding="utf-8", newline="\n"); print(f"生成指示書.md を作りました({len(P)}枚)")
