# エージェント向けの手引き

音声から、2D キャラクターが話す動画を作るプログラムです。使い方は [README.md](README.md) にあります。この文書は、**別のキャラクターで同じものを作る手順**と、プログラムの仕組みをまとめたものです。

「このキャラクターで作って」と頼まれたら、下の手順 1 から進めます。画像を作るのは利用者、それ以外はあなたの仕事です。利用者に頼むのは手順 2 と 4 の画像生成だけです。

## 準備
Python 3.14、Rust 1.99、ffmpeg で確認しています。
```
python -m venv .venv
.venv/Scripts/python -m pip install -r requirements.txt     (Linux は .venv/bin/python)
```
以下の `python` は、この環境の Python を指します。確認用の画像は `check/` に出します。

## 手順

### 1. 立ち絵を合わせて、指示書を作る
必要なのは、**正面を向いた全身の立ち絵**です。背景が透明で、目は開き、口は閉じ、腕が胴体から離れているものを使います。合わない絵しかないときは、その絵を元に画像生成でこの条件の立ち絵を作ってもらいます。

1. `python tools/marks.py check 立ち絵.png` を実行し、`check/marks_head.png` の目盛りから両目の瞳の中心を読む。
2. 読んだ座標で次を実行する。左右は画面で見た向き。
   ```
   python tools/make_crops.py 立ち絵.png --name 名前 --eyes 左目x 左目y 右目x 右目y
   ```
   `gen_input/` に渡す画像が、`assets/character.json` に新しい設定ができる。
3. `python tools/marks.py check` を実行し、`check/marks_face.png` で印が両目の瞳の中心にあるか見る。ずれていたら 2 をやり直す。`marks_body.png` で、胸の前に垂れた髪が `upper_box end` の線より下まであるときは、`upper_box` を `[x, y, 幅, 高さ]`(正方形)で広げ、`python tools/make_crops.py` を引数なしで実行する。
4. `assets/character.json` の `words` に、服や髪を指す英語を立ち絵のとおりに書く。項目の意味は、次のコマンドが空欄とともに表示する。髪型や飾りは、一緒に動く部品に入れる。

   | 立ち絵にあるもの | 入れる項目 |
   |---|---|
   | 前髪、横髪、ツインテール、帽子・冠・ヘッドホン・髪飾り | `front_hair` |
   | 頭と肩の後ろに垂れる髪 | 01 の絵になる。`back_hair` には色や、`front_hair` に入れたので描かないものを書く |
   | 服、ベルト、背中の羽、しっぽ | `clothes` |
   | 袖、腕輪、手袋 | `sleeves` |
5. `python tools/make_prompts.py` を実行する。`生成指示書.md` がこのキャラクター用になる。

### 2. 利用者に1回目の画像を頼む
`生成指示書.md` の「1回目」を頼み、ここで止まります。置き場所が `gen_output/` であること、机にロゴを入れる場合はロゴ画像も必要なことを伝えます。前のキャラクターの絵が `gen_output/` に残っていたら、先に別のフォルダへ移します。

### 3. 1回目を点検して、2回目の材料を作る
1. `python tools/check_align.py` を実行し、★の付いた絵を確かめる。
2. 絵を1枚ずつ開き、`生成指示書.md` の「合格の条件」と比べる。合わない絵は、直す点を添えて作り直しを頼む。
3. `python tools/make_gesture_input.py` を実行する。

### 4. 利用者に2回目の画像を頼む
`生成指示書.md` の「2回目」を頼み、ここで止まります。届いたら、手順 3 の 1 と 2 を同じように行います。

### 5. 位置を測る
1. `python tools/measure.py --write` を実行する。目・口・あご・首・肩・机の位置と色が `assets/character.json` に入る。★が出たら、示された絵を見る。
2. `python tools/marks.py check` を実行し、`check/marks_*.png` を全部見る。印がずれている項目は、目盛りを読んで `assets/character.json` を直す。特に、ひじ・手首・眉は自動では測らないので必ず合わせる。

| 項目 | 合わせる場所 | 見る画像 |
|---|---|---|
| `rest_elbow` | 画面の右側の腕を下ろしたときの、ひじ | `marks_rest.png` |
| `show_elbow` `show_wrist` | 画面の右側の腕で説明するときの、ひじと手首 | `marks_show.png` |
| `wave_elbow` `wave_wrist` | 画面の左側の手を振るときの、ひじと手首 | `marks_wave.png` |
| `mouth` `chin` `neck` `shoulder` | 開いた口の上端、あご先、首の付け根、肩の高さ | `marks_face.png` |
| `waist` `foot` | 腰と足首の高さ | `marks_body.png` |
| `desk` | 机の上端の高さ | `marks_desk.png` |
| `head.brows` | 眉の線。左右それぞれ4点を、外側(L1、R1)から内側(L4、R4)へ並べる | `marks_brow.png` |

ゆったりした袖では、ひじは袖の中の、前腕が曲がる位置に置きます。

### 6. 部品にして、ビルドする
```
python tools/build_head.py check
python tools/build_arms.py check
cd renderer && cargo test && cargo build --release
```
`check/` の `face2.png` と `arms1.png`〜`arms3.png` を見て、次のように直します。

| 様子 | 直すところ |
|---|---|
| 眉の形や色が元の絵と違う | `head.brows` と `colors.brow` |
| まつ毛が途中で切れる | `head.eye_scale`([横, 縦]の倍率)を大きくする |
| 口が欠ける、口の周りが四角く見える | `head.mouth_closed` `mouth_a` `mouth_o`([左, 上, 右, 下]) |
| 顔の輪郭線が元の絵より濃い | `head.face_line` を小さくする(1 で生成した絵のまま、0 で線なし) |
| 顔の肌にむらがある | `colors.skin_min`(元の絵の肌とみなす RGB の下限)を下げる |
| 耳が髪からはみ出す | `head.ear_cut`。`y` に、耳のすぐ上とすぐ下の高さ [上, 下] を書く(頭の画像の px)。その間の輪郭は、上下の頬の線を自動でつないだ形になる |
| 首の横が抜けて見える | `colors.inner_hair`。髪を見分ける色の式で、`axis` と RGB の積の和が `cut` を超えた画素を使う |
| ツインテールやヘッドホンが、横を向いても頭に貼り付いて見える | `hair_split`。`tails`(頭の後ろから出る髪)、`bangs`(前髪)、`gear`(耳当てなど形の変わらない硬い飾り)の範囲を、立ち絵の座標の多角形で囲む。残りは横髪になる。層の重なる所は自動で描き足す |
| 頭の上に浮く冠や輪が、髪と一緒にゆがむ | `ring`(冠だけを囲む [左, 上, 右, 下]) |
| 後ろ髪が腕の絵に重なって見苦しい | `back_hair_cut`。`left` と `right` は残す範囲の縁を [y, x] で並べ、`bottom` は下端 |
| うなずくと、後ろ髪が頭の上にはみ出す | `back_hair_cut` の `top`。この高さより上の後ろ髪を消す |
| 腕が端で切れる(★が出る) | `arm_box` を広げる |

`head` の座標は、立ち絵の (518, 50) から 500 四方を 1024×1024 に広げた px です。ほかは立ち絵の px です。

### 7. 動画で確かめる
```
tokiwa-render --audio 音声.wav --cues 指示.json --frame bust --out check/a.mp4
ffmpeg -i check/a.mp4 -vf "fps=4,scale=400:-1,tile=6x4" -frames:v 1 check/a.png
```
1. `turn` を 1 と -1、`bow`: 髪と顔の間にすき間がなく、耳や後ろ髪がはみ出さない
2. あいうえおを話す音声: 口の形が変わり、閉じた口に自然に戻る
3. 4つの姿勢で左右の `gesture` と `wave`: ひじで曲がり、肩が切れない
4. 8つの `face`、`blink`、`smile`: まぶたとまつ毛がずれない
5. `--frame` の3種類: 動いたときも、頭の飾りや足元が切れない。合わなければ `camera` の上端と下端を直す

できた動画を利用者に見せます。配布用の実行ファイルは `python tools/build_release.py` で `dist/` に作ります。`sample/preview.png` も新しいキャラクターの画像に替えます。

## 座標の決まり
位置はすべて立ち絵の px で、幅は 1536、高さはキャラクターごとに違います(`canvas`)。縦の 0 は立ち絵の上端です。ただし、頭の上に高い飾りがあるキャラクターでは上に余白を足すので、上端が負の値になります(`top`)。`make_crops.py` が、どのキャラクターも両目が同じ場所に来るように立ち絵を合わせます。左右は画面で見た向きなので、キャラクターの右手は画面の左側です。

設定は `assets/character.json` だけにあり、Python の道具と Rust の両方が読みます。絵か設定を変えたら、ビルドし直すと反映されます。

## プログラムの仕組み
| ファイル | 役割 |
|---|---|
| `renderer/src/sound.rs` | 音声を読み込んで 16kHz に直し、口を動かす音声だけを `voice.rs` に渡す。動画に入れる音声の重ね方と切り替えも決める |
| `renderer/src/voice.rs` | 音量から口の開き、声の響き(LPC で求めた F1・F2)から母音を決める |
| `renderer/src/motion.rs` | 話の区切りと強調を見つけ、姿勢・うなずき・息・視線・口・髪・腕の動きを決める |
| `renderer/src/cues.rs` | `cues.json` を読み、その時刻の指示を返す。動きや表情を増やすときはここから |
| `renderer/src/character.rs` | `assets/character.json` を読む |
| `renderer/src/main.rs` | 部品を変形して重ね、ffmpeg に渡して動画にする |
| `renderer/src/raster.rs` | 部品を細かい三角形に分けて、CPU だけで描く |
| `tools/build_head.py` | 顔・目・口・眉・髪の部品を作る |
| `tools/build_body.py` `tools/build_arms.py` | 体・机・腕の部品を作る |

重ねる順番(奥から): 机 → 後ろ髪 → 内側の髪 → 体 → 腕(画面の右側、左側) → ツインテール → 耳当て → 顔 → 頬の赤み → 目 → 口 → 横髪 → 前髪 → 冠 → 眉 → 振っている腕。

- **動き**: 値はすべて「ばね」で目標に近づけます。周期のないゆらぎも足しています。
- **頭**: 丸い立体とみなして回します。毛先は、頭に付いていく割合を小さくしています。
- **口**: 幅が狭ければ「お」、広ければ「あ」の絵を、目標の幅と高さに伸び縮みさせます。
- **腕**: 下ろした絵と上げた絵を、ひじを軸に近づけ、最も速く動く瞬間に差し替えます。
- **手を振る動き**: 1枚の絵の前腕と手首を、少しずらした時間で揺らします。反対の手は左右を返して使います。

環境変数 `TOKIWA_TRACE=ファイル名` を付けると、毎フレームの動きの値を CSV で書き出します。

## キャラクターの権利
`assets/` の常葉紗奇は、試す目的でだけ使えます([LICENSE-CHARACTER.md](LICENSE-CHARACTER.md))。公開する動画には、差し替えたキャラクターを使ってください。
