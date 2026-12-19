# 2DPresenter

音声ファイルを渡すと、2D のキャラクターがその音声どおりに話す動画(MP4)を作るプログラムです。口の動き、うなずき、視線、まばたき、髪の揺れは音声から自動で付き、手ぶりや表情は JSON で指示できます。
画面を出さず、GPU もブラウザも使わないので、サーバーやエージェントの作業環境でもそのまま動きます。プログラムは Rust 製です。

![できる動画の例](sample/preview.png)

> **プログラムは MIT ライセンスですが、入っているキャラクター「常葉紗奇」は対象外です。** 紗奇は、このソフトウェアを試す目的でだけ使えます。作った動画の公開はできません。公開する動画には、自分のキャラクターに差し替えて使ってください。詳しくは [LICENSE-CHARACTER.md](LICENSE-CHARACTER.md) にあります。

## 自分のキャラクターで作る
Claude Code などのエージェントでこのレポジトリを開き、正面を向いた全身の立ち絵(背景は透明)を渡して、次のように頼みます。

> このレポジトリを見て、このキャラクターで同じものを作って。立ち絵は 〇〇.png

エージェントが、そのキャラクター専用の画像の指示書を作ります。あなたは指示書のとおりに画像を作って(2回に分けて23枚)、フォルダに置くだけです。残りの仕上げとビルドはエージェントが行います。画像生成には Gemini の Nano Banana 3 を使います。手順の全文は [AGENTS.md](AGENTS.md) にあります。

## 動かすのに必要なもの
実行ファイルを [Releases](https://github.com/KYU49/2DPresenter/releases/latest) からダウンロードして展開し、`ffmpeg` を入れます。

| OS | ダウンロードするもの | ffmpeg |
|---|---|---|
| Linux(x86_64) | `2DPresenter-linux-x64.tar.gz` | libx264 入りのもの。Ubuntu なら `apt install ffmpeg` |
| Windows | `2DPresenter-windows-x64.zip` | libx264 入りのもの。`PATH` の通った場所に置く |

キャラクターの絵は実行ファイルの中に入っています。

## 使い方
```
./tokiwa-render --audio news.wav --cues sample/cues.json --out news.mp4
```
Windows では `.\tokiwa-render.exe` です。音声は、読み上げソフトなどで作ったファイルを使います(ffmpeg が読める形式なら何でも可)。`sample/cues.json` は約20秒の音声に合わせた見本です。

成功すると終了コード 0、失敗すると 1 です。失敗の理由は標準エラーに出ます。

| オプション | 内容 | 既定 |
|---|---|---|
| `--audio` | 話す音声。`cues.json` の `audio` で入れるなら省略できる | |
| `--out` | 出力する動画(必須。同名のファイルは上書き) | |
| `--cues` | 動きの指示(下記) | なし |
| `--pose` | 最初の姿勢。`desk` 机に手を置く / `clasp` 手を組む / `down` 腕を下ろす / `open` 腕を開く | `desk` |
| `--frame` | 最初の映し方。`wide` 机の前面まで / `bust` 上半身 / `full` 全身 | `wide` |
| `--x` | 左右の位置。`0` が中央、`-1` と `1` で体の中心が画面の左端と右端に来る。その外へはみ出してもよい | `0` |
| `--y` | 上下の位置。`1` で画面の半分だけ下、`-1` で半分だけ上へ動く | `0` |
| `--scale` | 大きさの倍率。画面の下端を基準に伸び縮みする | `1` |
| `--bg` | 背景。画像ファイル、または `#RRGGBB` | 淡い無地 |
| `--size` / `--fps` | 大きさ / 1秒のコマ数 | `1920x1080` / `30` |
| `--crf` / `--preset` | 画質(小さいほど高画質)/ x264 の速さ | `18` / `veryfast` |
| `--seed` | まばたきなどの出方を変える番号。同じ番号なら同じ動き | `1` |

## 自動で付く動き
音声から話の区切りと強調を読み取って動きます。指示がなくても自然に話します。
- 話し始めや長い話の途中で顔の向きと姿勢を変え、しばらく保つ。頭が先に動き、体が遅れてついてくる
- 強く話したところと文の終わりでうなずく。話す直前に息を吸い、話しながら吐く
- 口の形(あいうえお)、あごの動き、まばたき、視線、眉、髪の揺れ
- 顔の向きに合わせて輪郭・目鼻・髪が別々に動き、奥の側は細く、手前の側は広く見える

手ぶりは自動では付きません。`cues.json` の `gesture` か `wave` で指示します。

## 動きの指示(cues.json)
`t` は動画の先頭からの秒数です。順番は自由で、同時に重ねることもできます。**左右は画面で見た向き**で、右が正、左が負です。`amount` は -1〜1、`duration` は秒です。位置・背景・音声の切り替えは[次の節](#位置背景音声の切り替え)にあります。

```json
[
  {"t": 0.3, "action": "bow", "amount": 0.8, "duration": 1.4},
  {"t": 0.4, "action": "smile", "duration": 1.6},
  {"t": 5.0, "action": "tilt", "amount": -1, "duration": 2.5},
  {"t": 12.0, "action": "pose", "name": "clasp"},
  {"t": 12.0, "action": "frame", "name": "bust"}
]
```

| action | 動き | 指定できる値(省略時) |
|---|---|---|
| `tilt` | 首を傾げる | `amount`(1) `duration`(2) |
| `turn` | 顔を左右に向ける | `amount`(1) `duration`(2) |
| `look` | 視線を動かす。`y` は下が正 | `x`(0) `y`(0) `duration`(2) |
| `nod` | うなずく | `amount`(1) `count`(1回) |
| `bow` | 頭を下げて軽くお辞儀 | `amount`(1) `duration`(2) |
| `smile` | 目を閉じた笑顔 | `duration`(2) |
| `brow` | 眉を上げる(負で下げる) | `amount`(1) `duration`(2) |
| `gesture` | 手を上げて説明する | `side`(`left`=画面の左側、キャラクターの右手。`right` `both` も可) `duration`(2) |
| `wave` | 手を振る(バイバイ) | `side`(`left`=画面の左側、キャラクターの右手。`right` `both` も可) `duration`(2) |
| `face` | 表情を変え、時間が来たら戻る。`happy` うれしい / `serious` 真剣 / `sad` 悲しい / `angry` 怒り / `surprise` 驚き / `shy` 照れ / `doubt` いぶかしむ / `wink` ウインク | `name` `duration`(3) |
| `blink` | まばたき1回 | |
| `pose` | 姿勢を切り替える(以後そのまま)。立ち姿どうしは腕を振ってなめらかに、机との間は瞬時に替わる | `name` |
| `frame` | 映し方を変える(以後そのまま)。`duration` を付けるとなめらかに寄る | `name` `duration`(0=瞬時) |

### 位置・背景・音声の切り替え
同じ `cues.json` に書きます。

| action | 内容 | 指定できる値(省略時) |
|---|---|---|
| `move` | 位置と大きさを変える(以後そのまま)。値の意味は `--x` `--y` `--scale` と同じ。書かなかった値は変わらない | `x` `y` `scale` `duration`(0=瞬時) |
| `bg` | 背景を替える(以後そのまま)。`duration` を付けると、前の背景から溶けるように替わる | `image`(画像ファイルか `#RRGGBB`。省略すると淡い無地) `duration`(0=瞬時) |
| `audio` | `t` から音声を流す。何本でも重ねられる | `file` `lipsync`(true) `volume`(1) `cut`(false) |
| `end` | その時刻で動画を終える | |

- `lipsync` を `false` にすると、その音声では口もうなずきも動きません。BGM や、ほかの人の声に使います。
- `cut` を `true` にすると、それまで流れていた音声のうち、`lipsync` の設定が同じものを止めて切り替えます。話す声を切り替えても、BGM は続きます。
- 画像と音声の場所は、`cues.json` があるフォルダから見た位置で書きます。
- 動画の長さは、いちばん遅く終わる音声に合わせます。長い BGM を使うときは、`end` で終わりを決めます。
- 足元や机の下端を見せたくないときは、`y` を 0 以上にします。

次の例では、BGM を流しながら図を切り替え、途中でほかの人の声を挟みます。
```json
[
  {"t": 0, "action": "audio", "file": "bgm.mp3", "lipsync": false, "volume": 0.15},
  {"t": 0, "action": "bg", "image": "opening.png"},
  {"t": 0.5, "action": "audio", "file": "news1.wav"},
  {"t": 6, "action": "bg", "image": "chart.png", "duration": 0.8},
  {"t": 6, "action": "move", "x": 0.65, "scale": 0.7, "duration": 0.8},
  {"t": 15, "action": "audio", "file": "interview.wav", "lipsync": false},
  {"t": 24, "action": "audio", "file": "news2.wav"},
  {"t": 40, "action": "end"}
]
```
音声をすべて `cues.json` に書いたときは、`--audio` は要りません。
```
./tokiwa-render --cues cues.json --out news.mp4
```

知らない動きや範囲外の値があると、何番目の指示が誤りかを表示して止まります。

## ビルド
[Rust](https://rustup.rs/)(1.99 で確認)が必要です。絵は `assets/` から実行ファイルに組み込まれるので、絵を替えたときもビルドし直します。
```
cd renderer
cargo test
cargo build --release
```
実行ファイルは `renderer/target/release/` にできます。Windows 版と Linux 版の配布用ファイルをまとめて `dist/` に作るときは、次を実行します。
```
rustup target add x86_64-unknown-linux-musl
python tools/build_release.py
```

## 構成
| 場所 | 内容 |
|---|---|
| `renderer/` | 動画を作る Rust のプログラム |
| `assets/` | キャラクターの部品と設定(`character.json`) |
| `tools/` | 生成した絵を部品に仕上げる Python の道具 |
| `sample/` | 動きの指示の見本と、動画の例 |

## ライセンス
- プログラムと文書: [MIT](LICENSE)
- 常葉紗奇(絵・名前・ロゴ・デザイン): [試す目的でだけ利用可](LICENSE-CHARACTER.md)
- 実行ファイルに組み込んだ部品: 配布用ファイルに入っている `THIRD_PARTY_LICENSES.txt` と `LICENSES-rust-std.html`
