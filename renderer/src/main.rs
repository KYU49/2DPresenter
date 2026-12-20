//! 音声ファイルから、キャラクターが話す動画を作る。画面は出さず、描画は CPU だけで行う。
mod character; mod cues; mod motion; mod raster; mod sound; mod voice;
use character::{way, who};
use cues::{Arm, Frame, Pose};
use raster::{compose, over, pack, render, Draw, Px, Tex};
use std::io::{Read, Write};
use std::process::{exit, Command, Stdio};
use motion::{smooth, Rng, State};

const HELP: &str = "使い方: tokiwa-render --audio 音声 --out 動画.mp4 [オプション]
  --audio FILE   話す音声(wav/mp3 など、ffmpeg が読める形式)。指示の audio で入れるなら省略できる
  --out FILE     出力する動画(.mp4)
  --cues FILE    動きの指示(JSON)
  --pose NAME    最初の姿勢   desk=机 / clasp=手を組む / down=腕を下ろす / open=腕を開く (既定 desk)
  --frame NAME   最初の映し方 wide=机の前面まで / bust=胸から上 / full=全身 (既定 wide)
  --x N          左右の位置   0=中央、-1 と 1 で体の中心が画面の左端と右端。その外へもはみ出せる (既定 0)
  --y N          上下の位置   1 で画面の半分だけ下、-1 で半分だけ上 (既定 0)
  --scale N      大きさの倍率 画面の下端を基準に伸び縮みする (既定 1)
  --bg VALUE     背景         画像ファイル、または #RRGGBB (既定は淡い無地)
  --size WxH     大きさ (既定 1920x1080)      --fps N    (既定 30)
  --crf N        画質。小さいほど高画質 (既定 18)  --preset NAME  x264 の速さ (既定 veryfast)
  --seed N       まばたきなどの出方を変える (既定 1)";
pub fn die(m: impl std::fmt::Display) -> ! { eprintln!("エラー: {m}"); exit(1) }

// 頭の部品が写す範囲と、目の高さ、顔の中心。どのキャラクターも、両目がこの位置に来るように立ち絵を合わせてある
const HEAD: [f32; 4] = [518., 50., 500., 500.];
const EYES_Y: f32 = 308.8;
const CX: f32 = 760.7;
const HEAD_Y: f32 = 285.; // 頭の中心の高さ
macro_rules! part { ($n:literal, $r:expr) => { Tex::load(include_bytes!(concat!("../../assets/", $n, ".png")), $r) } }
struct Parts { back: Tex, inner: Tex, face: Tex, sclera: Tex, iris: Tex, light: Tex, lash: Tex, closed: Tex, smile: Tex, m0: Tex, ma: Tex, mo: Tex, brow: Tex, hair: Tex, side: Tex, tail: Tex, gear: Tex }

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// 腕のない体・机・左右の腕。腕は [画面の左, 右]
struct Body { torso: Tex, desk: Tex, rest: [[Tex; 2]; 4], up: [Tex; 2], bye: Tex }
fn load_body() -> Body {
    let w = who(); let (ab, full) = (w.arm_box, [0., w.top, w.canvas.0, w.canvas.1]);
    macro_rules! pair { ($a:literal, $b:literal) => { [part!($a, ab), part!($b, ab)] } }
    Body { torso: part!("body", full), desk: part!("desk", full), up: pair!("arm_up_l", "arm_up_r"), bye: part!("arm_wave", ab),
        rest: [pair!("arm_rest_desk_l", "arm_rest_desk_r"), pair!("arm_rest_clasp_l", "arm_rest_clasp_r"), pair!("arm_down_l", "arm_down_r"), pair!("arm_open_l", "arm_open_r")] }
}
/// ひじ e を軸に、角度 deg と長さ len だけ前腕を動かす
fn bend(x: f32, y: f32, e: (f32, f32), deg: f32, len: f32) -> (f32, f32) {
    let (sn, cs) = deg.to_radians().sin_cos(); let (dx, dy) = ((x - e.0) * len, (y - e.1) * len); (e.0 + dx * cs - dy * sn, e.1 + dx * sn + dy * cs)
}
/// 下ろした腕を、上げ具合 u に合わせて外へ持ち上げる(右腕の座標で計算し、左腕は左右を返す)
/// hang は姿勢を替える途中の量で、1 のとき前腕が真下へ向く
fn rest_arm(x: f32, y: f32, side: f32, u: f32, hang: f32, pose: Pose) -> (f32, f32) {
    let q = (u / 0.55).min(1.); let turn = match pose { Pose::Desk | Pose::Clasp => -52., Pose::Down => -42., Pose::Open => -18. };
    let down = match pose { Pose::Desk | Pose::Clasp => -42., Pose::Down => 0., Pose::Open => 26. };
    let e = who().rest_elbow; let w = smooth(e.1 - 100., e.1 + 120., y); let (a, b) = bend(768. + (x - 768.) * side, y, e, (turn * q + down * hang) * w, 1. - 0.40 * q * w); (768. + (a - 768.) * side, b)
}
/// 上げた腕。上げ始めは手が低く、u=1 で絵のとおりの形になる。袖の垂れは動かさない
fn up_arm(x: f32, y: f32, side: f32, u: f32, wave: f32) -> (f32, f32) {
    let e = who().show_elbow; let (dx, dy, len) = way(e, who().show_wrist); let x = 768. + (x - 768.) * side; let t = ((x - e.0) * dx + (y - e.1) * dy) / len;
    let w = smooth(-0.35, 0.50, t) * smooth(e.0 - 6., e.0 + 94., x); let d = (1. - u) / 0.55; let (a, b) = bend(x, y, e, (70. * d - wave * u.min(1.)) * w, 1. - 0.25 * d.max(0.) * w); (768. + (a - 768.) * side, b)
}
/// 手を振る腕(絵は画面の左側)。swing は[前腕, 手首]の角度で、前腕は正、手首は負のとき内側(顔のほう)へ傾く
fn bye_arm(x: f32, y: f32, u: f32, swing: [f32; 2]) -> (f32, f32) {
    let flip = |p: (f32, f32)| (1536. - p.0, p.1); let (e, w) = (flip(who().wave_elbow), flip(who().wave_wrist)); let (dx, dy, len) = way(e, w); let x = 1536. - x; let t = ((x - e.0) * dx + (y - e.1) * dy) / len; let d = (1. - u) / 0.55;
    let near = 60. * (1. - smooth(w.1 - 117., w.1 - 62., y)); // 顔の高さでは、親指まで前腕と一緒に動かす
    let hand = smooth(0.94, 1.12, t) * smooth(e.0 - 33., e.0 + 17., x); let (x1, y1) = bend(x, y, w, swing[1] * hand, 1.); // 手首から先
    let k = smooth(-0.25, 0.60, t) * smooth(e.0 - 38. - near, e.0 + 47. - near, x); let (a, b) = bend(x1, y1, e, (92. * d - swing[0]) * k, 1. - 0.25 * d.max(0.) * k); (1536. - a, b)
}
/// これより下は動かない高さ(机の手元、または足首)
fn anchor(p: Pose) -> f32 { if p == Pose::Desk { who().desk - 1. } else { who().foot } }
/// 映す範囲の上端と下端
fn camera(f: Frame) -> [f32; 2] { let c = &who().camera; match f { Frame::Wide => c.wide, Frame::Bust => c.bust, Frame::Full => c.full } }

/// 髪の層。奥から順に、後ろ髪・内側の髪・ツインテール・(顔)・横髪・前髪
#[derive(Clone, Copy, PartialEq)]
enum Hair { Back, Inner, Tail, Side, Front }
struct Cam { s: f32, ox: f32, oy: f32 }
fn lens(s: &State, a: &Args) -> Cam {
    let (w, h, [x, y, k]) = (a.w as f32, a.h as f32, s.at); let z = h / (s.cam[1] - s.cam[0]) * k; // 大きさを変えても、画面の下端に来る所は変わらない
    Cam { s: z, ox: (1. + x) * w / 2. - 768. * z, oy: -s.cam[0] * z + (1. - k) * (s.cam[1] - s.cam[0]) * z / k + y * h / 2. }
}
/// 動かない部分(机、または足元)
fn still<'a>(s: &State, c: &'a Cam, body: &'a Body) -> Vec<Draw<'a>> {
    let an = anchor(s.pose); let part = |t: &'a Tex, top: f32, end: f32| { let b = t.bbox; let v = t.view(c.s);
        Draw::image(v, [b[0], b[1].max(top), b[2], b[3].min(end)], 1, 1, |x, y| (x * c.s + c.ox, y * c.s + c.oy), 1., |_, c| c) };
    // 机の奥に入る体も描く。細い机では、服の端が机の横に見えるため
    if s.pose == Pose::Desk { vec![part(&body.torso, an, an + 130.), part(&body.desk, f32::MIN, f32::MAX)] } else { vec![part(&body.torso, an, f32::MAX)] }
}
fn moving<'a>(s: &State, c: &'a Cam, p: &'a Parts, body: &'a Body) -> Vec<Draw<'a>> {
    let s = *s; let an = anchor(s.pose); let w = who(); let pivot = w.neck;
    // 首・口・肩の高さが、基準の体つきからどれだけずれているか
    let (dn, dm, ds) = (w.neck.1 - 432., w.mouth - 366.6, w.shoulder - 470.); let waist = w.waist;
    let scr = move |x: f32, y: f32| (x * c.s + c.ox, y * c.s + c.oy);
    let (desk, tw) = (s.pose == Pose::Desk, (s.twist * 1.1).to_radians().sin());
    // plant は、机に置いた手をその場に残す度合い。1 では、ひじまでは体に付いていき、手元は動かない
    let body_at = move |x: f32, y: f32, plant: f32| {
        // 上体は腰を支点に傾き、息で肩が上がって胸が少し広がる。足元を残して重心も移る。机では机の縁で上下には動かず、縁に沿って左右に動く
        let k = 1. - smooth(470. + ds, if desk { an } else { waist + 500. }, y); let hip = if desk { s.hip } else { s.hip * (1. - smooth(waist, an, y)) };
        let side = (s.lean * if desk { 1. - smooth(470. + ds, an + 650., y) } else { k } + hip) * (1. - plant * smooth(w.rest_elbow.1 - 50., an, y));
        let chest = (-((y - 600. - ds) / 150.).powi(2)).exp() * 0.006 * s.breath;
        // 体をひねると、胸の前側ほど大きくずれる
        let round = (1. - ((x - 768.) / 190.).powi(2)).max(0.) * (-((y - 640. - ds) / 230.).powi(2)).exp() * s.twist * 11.;
        let bow = s.pitch.clamp(-1., 2.) * k * k; let near = 1. + 0.014 * bow; // お辞儀では上体も少し前へ倒れ、近づいて見える
        (768. + (x - 768.) * near + side + round + (x - 768.) * chest, y + 9. * bow - s.breath * 5.5 * k + (x - 768.) * tw * k)
    };
    let torso = move |x: f32, y: f32| body_at(x, y, 0.);
    let (sn, cs) = (s.roll.to_radians().sin(), s.roll.to_radians().cos());
    // 頭の向き。turn は 0=正面、1=約20度。計算は顔が画面の右を向く形で行い、左向きでは左右を返す
    let (turn, flip) = (s.yaw.abs().min(1.25), if s.yaw < 0. { -1. } else { 1. }); let down = s.pitch.clamp(-1.6, 2.2) * 0.5; // 1 で深いお辞儀
    let chin = w.chin; let level = move |y: f32| (y - EYES_Y) / (chin - EYES_Y); // 0=目、1=あご先
    // 目や口の横ずれ。奥(d > 0)ほど詰まり、奥の目は細くなる
    let slide = |d: f32| { let d = d.clamp(-110., 110.); if d > 0. { 22. - 0.0018 * d * d } else { 22. - 0.0009 * d * d } };
    // 首を軸に、うつむくと頭全体が前へ出て少し大きくなる
    let lean = move |x: f32, y: f32| { let k = 1. + 0.035 * down; (CX + (x - CX) * k + s.yaw * 8., HEAD_Y + (y - HEAD_Y) * k) };
    let place = move |x1: f32, y1: f32, hang: f32| {
        // 肩より下の毛先は頭の傾きに付いていかず、下へ垂れる
        let yr = if hang > 0. { let d = (y1 - 400. - dn).max(0.); y1 - d * hang * smooth(0., 170., d) } else { y1 };
        let (dx, dy) = (x1 - pivot.0, yr - pivot.1);
        torso(pivot.0 + dx * cs - dy * sn, pivot.1 + dx * sn + dy * cs + (y1 - yr))
    };
    // 顔の面での上下のずれ。うつむくと、顔の面が倒れて目が一番大きく下がり、口、あごの順に小さくなる
    let dip = move |y: f32| { let v = level(y); if down > 0. { down * (52. - 19. * v.clamp(0., 1.)) } else { down * (26. + 3. * smooth(0., 0.55, v) - 13. * smooth(0.6, 1., v)) } };
    let skin = move |x: f32, y: f32, dz: f32| { let d = (x - CX) * flip; let nose = 13. * (-(d / 13.).powi(2) - ((y - 338.) / 20.).powi(2)).exp();
        let (a, b) = lean(CX + flip * (d + turn * (slide(d) + (nose + dz) * 0.5)), y + dip(y) + nose * 0.3 * down); place(a, b, 0.) };
    // 顔の輪郭。1行ごとの幅をもとに、縁に近い点ほど輪郭のずれに従い、内側は目や口と一緒に動く。
    // 縁のずれは高さに比例させ、頬の丸みを正面の絵のまま保つ。奥の縁は手前ほど動かず、横を向くと顔の幅が少し狭くなる。あごは口より少し遅れる
    let contour = move |x: f32, y: f32, row: f32| { let v = level(y).clamp(0., 1.); let d = (x - CX) * flip; let nose = 13. * (-(d / 13.).powi(2) - ((y - 338.) / 20.).powi(2)).exp(); let tip = 17.;
        let near = mix(12., tip, v); let far = mix(4., tip, v);
        let (l, r) = p.face.edges(row.min(chin - 3.)).map_or((60., 60.), |(a, b)| if flip > 0. { (CX - a, b - CX) } else { (b - CX, CX - a) });
        let (edge, size) = if d > 0. { (far, r.max(12.)) } else { (near, l.max(12.)) }; let k = smooth(0.4, 1., d.abs() / size);
        let core = mix(slide(d) + nose * 0.5, tip, smooth(0.6, 1., v)); let slim = 1. - 0.12 * down.max(0.) * v;
        let (a, b) = lean(CX + flip * (d * slim + turn * mix(core, edge, k)), y + dip(y) + nose * 0.3 * down); place(a, b, 0.) };
    // 首は襟元を体に残し、首をかしげると上のほうだけ半分ほど付いていく。横を向くだけでは、ほとんど傾かない
    let collar = move |x: f32, y: f32| { let k = (1. - smooth(chin - 25., pivot.1 + 10., y)) * (1. - smooth(46., 100., (x - pivot.0).abs())); if k <= 0. { return (x, y); }
        let (dx, dy) = (x - pivot.0, y - pivot.1 - 10.); (x + k * (s.yaw * 3. - dy * sn * 0.5), y + k * (down * 12. + dx * sn * 0.5)) };
    let strand = move |x: f32, y: f32, kind: Hair| {
        // 目の高さ(ツインテールは結び目)より下の髪は、そこから真下へ垂れる。横の動きは、毛先ほど小さくする
        let y0 = y.min(if kind == Hair::Tail { 200. } else { 300. }); let d = (x - CX) * flip;
        // 頭の外形はほとんど動かず、内側の髪だけが面に沿って回る
        let round = (1. - (d / 140.).powi(2)).max(0.); let high = smooth(95., 200., y0); let face = 29. * round * (0.25 + 0.75 * high) * (1. - 0.5 * smooth(40., 125., d) * smooth(150., 280., y0));
        let rear = if d > 0. { -18. * smooth(60., 130., d) } else { 8. * smooth(90., 130., -d) };
        let dx = match kind { Hair::Front => face + 4. * round * smooth(200., 300., y0), Hair::Side => face, Hair::Tail => rear, Hair::Inner => -8., Hair::Back => mix(face, -6., smooth(170., 420., y)) };
        // うつむくと、頭のてっぺんの髪が多く見え、前髪は顔の前へ下がる
        let drop = down * if down > 0. { mix(14., 51., smooth(100., 290., y0)) } else { mix(20., 30., high) }; let dy = match kind { Hair::Front => drop, Hair::Side => drop * 0.94, Hair::Tail => drop * 0.82, Hair::Inner => drop * 0.5, Hair::Back => mix(drop, down * 14., smooth(150., 300., y)) };
        let (a, b) = lean(CX + flip * (d + turn * dx), y0 + dy); let keep = 1. - 0.55 * smooth(420. + dn, 640. + dn, y); place(x + (a - x) * keep, b + y - y0, 0.6)
    };
    // 硬い飾り(耳当てなど)は、付け根を軸に形を崩さず動く。手前の側は少し大きく、奥の側は細くなって顔の陰に入る
    let gear = move |x: f32, y: f32| { let side = if x > CX { 1. } else { -1. }; let root = (CX + side * 128., 300.); let near = -side * flip * turn;
        let wide = if near > 0. { 1. + 0.06 * near } else { 1. + 0.24 * near }; let tall = 1. + 0.05 * near; let go = flip * turn * if near > 0. { 8. } else { -8. };
        let (a, b) = lean(root.0 + (x - root.0) * wide + go, root.1 + (y - root.1) * tall + down * if down > 0. { 41. } else { 29. }); let hard = place(a, b, 0.);
        let soft = strand(x, y, Hair::Side); let k = smooth(222., 262., y).max(smooth(136., 146., (x - CX).abs())); (mix(soft.0, hard.0, k), mix(soft.1, hard.1, k)) }; // 頭のバンドとは、なめらかにつなぐ
    // 頭の上に浮く輪(冠など)。両端はほとんど動かず、手前の面だけが回る
    let ring = move |x: f32, y: f32| { let q = w.ring.unwrap_or_default(); let rx = (q[2] - q[0]) * 0.5; let u = ((x - (q[0] + q[2]) * 0.5) / rx).clamp(-1., 1.); let k = 1. - u * u; let (a, b) = lean(x + s.yaw * (19. * k + 3.), y + down * (18. + 20. * k)); place(a, b, 0.) };
    // 毛束ごとに少しずつずれて揺れる
    let flow = move |x: f32, y: f32, k: f32| smooth(380. + dn, 640. + dn, y) * k * ((s.t * 1.5 + x * 0.030 - y * 0.010).sin() + 0.5 * (s.t * 2.3 - x * 0.017).sin());
    let mut d = Vec::with_capacity(14);
    let sway = move |y: f32, a: [f32; 2], top: f32| { let (p, q) = (smooth(top, 470. + dn, y), smooth(380. + dn, 640. + dn, y)); a[0] * p * 0.45 + a[1] * q * 0.75 };
    macro_rules! add { ($t:expr, $nx:expr, $ny:expr, $o:expr, $m:expr) => {{ let t: &Tex = $t; let v = t.view(c.s); d.push(Draw::image(v, t.bbox, $nx, $ny, $m, $o, |_, c| c)); }} }
    add!(&p.back, 14, 20, 1., |x, y| { let (a, b) = strand(x, y, Hair::Back); scr(a + sway(y, s.back, 240.) + flow(x, y, 2.4), b) });
    add!(&p.inner, 8, 8, 1., |x, y| { let (a, b) = strand(x, y, Hair::Inner); scr(a + sway(y, s.back, 240.) * 0.5, b) });
    { let b = body.torso.bbox; let v = body.torso.view(c.s); d.push(Draw::image(v, [b[0], b[1], b[2], an], 64, if desk { 60 } else { 110 }, |x, y| { let (x, y) = collar(x, y);
        // 肩より外にある背中の飾り(羽など)は奥にあるので、ひねりと反対へずれる
        let far = smooth(170., 270., (x - 768.).abs()) * (1. - smooth(590. + ds, 680. + ds, y)); let (x, y) = torso(x, y); scr(x - far * s.twist * 14., y - far * s.pitch * 4.) }, 1., |_, c| c)); }
    let mut front = vec![]; // 振る手は髪より手前に描く
    for k in [1, 0] { let (side, u, wave) = (k as f32 * 2. - 1., s.arm[k], s.wave[k]);
        // 下ろした絵と上げた絵は、動きの一番速いところで入れ替える(重ねると腕が二重に写る)
        let (low, high) = if u < 0.5 { (1., 0.) } else { (0., 1.) };
        // 姿勢の切り替え: 前の腕を振り下ろし、途中で次の腕に替えて、次の形へ収める
        let e = smooth(0., 1., s.swap); let (q, hang) = if e < 0.5 { (s.prev, e * 2.) } else { (s.pose, (1. - e) * 2.) };
        let plant = if desk { 1. - smooth(0., 0.5, u) } else { 0. };
        if low > 0. { add!(&body.rest[q as usize][k], 10, 16, 1., |x, y| { let (x, y) = rest_arm(x, y, side, u, hang, q); let (x, y) = body_at(x, y, plant); scr(x, y) }); }
        if high > 0. && s.kind[k] == Arm::Wave { let (flip, swing) = (k == 1, s.bye[k]); let m = move |x: f32| if flip { 2. * w.mirror - x } else { x };
            add!(&body.bye, 26, 30, 1., |x, y| { let (x, y) = bye_arm(x, y, u, swing); let (x, y) = torso(m(x), y); scr(x, y) }); front.extend(d.pop()); }
        else if high > 0. { add!(&body.up[k], 24, 18, high, |x, y| { let (x, y) = up_arm(x, y, side, u, wave); let (x, y) = torso(x, y); scr(x, y) }); }
    }
    let f = s.look; let jaw = s.mh / 48. * 3.4; // 口を開くと、あごも下がる
    add!(&p.tail, 30, 34, 1., |x, y| { let (a, b) = strand(x, y, Hair::Tail); scr(a + sway(y, s.tail, 200.) + flow(x, y, 3.2), b) });
    add!(&p.gear, 30, 30, 1., |x, y| { let (a, b) = gear(x, y); scr(a, b) });
    add!(&p.face, 30, 130, 1., |x, y| { let (a, b) = contour(x, y + jaw * smooth(368. + dm, w.chin, y), y); scr(a, b) });
    if f.blush > 0.02 { let k = f.blush.min(1.) * 0.42; // 頬の赤み
        d.push(Draw::new([CX - 100., 318. + dm * 0.6, CX + 100., 372. + dm * 0.6], 14, 6, |x, y| { let (a, b) = skin(x, y, 1.); scr(a, b) }, 1., move |x, y| {
            let g = (1. - (((x - CX).abs() - 62.) / 30.).powi(2) - ((y - 345. - dm * 0.6) / 17.).powi(2)).max(0.); let a = g * g * (3. - 2. * g) * k * 255.; [a * 0.96, a * 0.36, a * 0.38, a] })); }
    // 目: 左右別々に開き具合を持つ。閉じるときは上下につぶし、ほぼ閉じたら閉じ目の絵に替える
    let open = s.eye * (1. + f.lid * s.eye) * (1. - smooth(0.15, 0.85, s.smile)); let e = [open * (1. - f.wink.clamp(0., 1.)), open];
    let shut = e.map(|e| 1. - smooth(0.20, 0.34, e)); let of = |v: [f32; 2]| move |x: f32| if x < CX { v[0] } else { v[1] };
    macro_rules! eyes { ($t:expr, $ny:expr, $o:expr, $m:expr) => {{ let t: &Tex = $t; let v = t.view(c.s); let o = of($o); if $o[0] + $o[1] > 0. { d.push(Draw::image(v, t.bbox, 14, $ny, $m, 1., move |x, c| { let k = o(x); if k <= 0. { [0.; 4] } else { c.map(|c| c * k) } })); } }} }
    let white = shut.map(|k| 1. - k);
    if white[0] + white[1] > 0. {
        let (ex, o) = (of(e), of(white)); let sq = move |x: f32, y: f32| EYES_Y + (y - EYES_Y) * ex(x).max(0.2); let (gx, gy, big) = (s.gx * 4.6, s.gy * 2.4, 1. / (1. + f.iris));
        let (a, b, l) = (p.sclera.view(c.s), p.iris.view(c.s), p.light.view(c.s));
        d.push(Draw::new(p.sclera.bbox, 14, 4, |x, y| { let (a, b) = skin(x, sq(x, y), -4.); scr(a, b) }, 1., move |x, y| {
            let white = a.at(x, y); let k = o(x); if white[3] == 0. || k <= 0. { return [0.; 4]; }
            let m = if x < CX { w.eyes[0] } else { w.eyes[1] }; let z = |gx: f32, gy: f32| (m.0 + (x - gx - m.0) * big, m.1 + (y - gy - m.1) * big); let (i, h) = (z(gx, gy), z(gx * 0.8, gy * 0.8));
            over(over(white, b.at(i.0, i.1), white[3] / 255.), l.at(h.0, h.1), white[3] / 255.).map(|c| c * k) }));
        eyes!(&p.lash, 6, white, |x, y| { let (a, b) = skin(x, sq(x, y), 0.); scr(a, b) });
    }
    if shut[0] + shut[1] > 0. { let arch = of([s.smile.max(f.wink), s.smile]); let (l, r) = (arch(0.) > 0.15, arch(9999.) > 0.15); // にっこり目か、ふつうの閉じ目か
        eyes!(&p.smile, 4, [if l { shut[0] } else { 0. }, if r { shut[1] } else { 0. }], |x, y| { let (a, b) = skin(x, y, 0.); scr(a, b) });
        eyes!(&p.closed, 4, [if l { 0. } else { shut[0] }, if r { 0. } else { shut[1] }], |x, y| { let (a, b) = skin(x, y, 0.); scr(a, b) }); }
    // 口: 幅に近いほうの絵を選び、幅と高さを合わせて伸び縮みさせる。口角は表情で上下する
    let curl = move |x: f32| { let c = ((x - CX) / 22.).powi(2).min(1.6); f.corner * 2.6 * (0.45 - c) };
    if s.mh < 4.5 { let wide = 1. + 0.08 * f.corner.max(0.); add!(&p.m0, 10, 2, 1., |x, y| { let (a, b) = skin(CX + (x - CX) * wide, y + curl(x), 2.); scr(a, b) }); }
    else {
        let round = s.mw < 64.; let (kx, ky) = if round { (s.mw / 45., s.mh / 39.) } else { (s.mw / 90., s.mh / 50.) }; let (seam, ky1) = ((p.m0.bbox[1] + p.m0.bbox[3]) * 0.5, ky.min(1.)); // 閉じた口の線を中心に開く。上唇はあまり上がらず、下へ大きく開く
        let grin = if round { 0. } else { 2.4 * (1. - smooth(6., 30., s.mh)) }; // 閉じかけの口は、閉じた口と同じ微笑みの形にする
        add!(if round { &p.mo } else { &p.ma }, 10, 5, 1., |x, y| { let c = ((x - CX) / 22.).powi(2); let (a, b) = skin(CX + (x - CX) * kx, seam + (y - seam) * ky + 3. * ky1 + grin * (0.35 - c) + curl(x) * 0.7, 2.); scr(a, b) });
    }
    add!(&p.side, 30, 30, 1., |x, y| { let (a, b) = strand(x, y, Hair::Side); scr(a + sway(y, s.front, 250.) + flow(x, y, 2.4), b) });
    let cut = w.ring.map_or(f32::MIN, |q| q[3]); let v = p.hair.view(c.s); let bb = p.hair.bbox;
    d.push(Draw::image(v, [bb[0], bb[1].max(cut), bb[2], bb[3]], 30, 34, |x, y| { let (a, b) = strand(x, y, Hair::Front); scr(a + sway(y, s.front, 250.) + flow(x, y, 2.8), b) }, 1., |_, c| c));
    if let Some(q) = w.ring { let v = p.hair.view(c.s); d.push(Draw::image(v, q, 24, 10, |x, y| { let (a, b) = ring(x, y); scr(a, b) }, 1., |_, c| c)); }
    let up = (s.brow + f.brow) * 5.; add!(&p.brow, 14, 2, 1., |x, y| { let inner = 1. - (x - CX).abs() / 52.; let (a, b) = skin(x, y - up - f.slant * 6. * inner, 15.); scr(a, b) });
    d.append(&mut front); d
}

struct Args { audio: String, out: String, cues: Option<String>, pose: Pose, frame: Frame, at: [f32; 3], bg: String, w: usize, h: usize, fps: u32, crf: String, preset: String, seed: u64 }
fn args() -> Args {
    let mut a = Args { audio: String::new(), out: String::new(), cues: None, pose: Pose::Desk, frame: Frame::Wide, at: [0., 0., 1.], bg: String::new(), w: 1920, h: 1080, fps: 30, crf: "18".into(), preset: "veryfast".into(), seed: 1 };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        if k == "-h" || k == "--help" { println!("{HELP}"); exit(0) }
        let v = it.next().unwrap_or_else(|| die(format!("{k} に値がありません\n{HELP}")));
        let bad = || -> ! { die(format!("{k} の値が正しくありません: {v}")) };
        match k.as_str() {
            "--audio" => a.audio = v, "--out" => a.out = v, "--cues" => a.cues = Some(v), "--bg" => a.bg = v, "--crf" => a.crf = v, "--preset" => a.preset = v,
            "--pose" => a.pose = serde_json::from_value(v.clone().into()).unwrap_or_else(|_| bad()),
            "--frame" => a.frame = serde_json::from_value(v.clone().into()).unwrap_or_else(|_| bad()),
            "--x" | "--y" | "--scale" => { a.at[match k.as_str() { "--x" => 0, "--y" => 1, _ => 2 }] = v.parse().unwrap_or_else(|_| bad()); if !cues::fits(a.at[0], a.at[1], a.at[2]) { bad() } }
            "--fps" => a.fps = v.parse().ok().filter(|f| (10..=60).contains(f)).unwrap_or_else(|| bad()),
            "--seed" => a.seed = v.parse().unwrap_or_else(|_| bad()),
            "--size" => (a.w, a.h) = v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).filter(|&(w, h): &(usize, usize)| w % 2 == 0 && h % 2 == 0 && (64..=7680).contains(&w) && (64..=7680).contains(&h)).unwrap_or_else(|| bad()),
            _ => die(format!("知らないオプションです: {k}\n{HELP}")),
        }
    }
    if a.out.is_empty() || (a.audio.is_empty() && a.cues.is_none()) { die(format!("--out と、--audio か --cues が必要です\n{HELP}")) }
    a
}
fn ffmpeg() -> Command { let mut c = Command::new("ffmpeg"); c.args(["-v", "error", "-nostdin"]); c }
fn capture(c: &mut Command, what: &str) -> Vec<u8> {
    let o = c.stderr(Stdio::piped()).output().unwrap_or_else(|e| die(format!("ffmpeg を起動できません: {e}")));
    if !o.status.success() || o.stdout.is_empty() { die(format!("{what}を読めません\n{}", String::from_utf8_lossy(&o.stderr))) } o.stdout
}
/// 背景1枚。v は画像ファイルか #RRGGBB。空なら淡い無地
fn background(v: &str, w: usize, h: usize) -> Vec<Px> {
    if let Some(x) = v.strip_prefix('#') {
        let v = u32::from_str_radix(x, 16).ok().filter(|_| x.len() == 6).unwrap_or_else(|| die("背景の色は #RRGGBB で書いてください"));
        return vec![[(v >> 16) as f32, (v >> 8 & 255) as f32, (v & 255) as f32, 0.]; w * h];
    }
    if !v.is_empty() {
        let f = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
        let b = capture(ffmpeg().args(["-i", v, "-frames:v", "1", "-vf", &f, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]), &format!("背景画像 {v} "));
        if b.len() != w * h * 3 { die("背景画像の大きさを合わせられません") }
        return b.chunks_exact(3).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32, 0.]).collect();
    }
    let mut r = Rng(7); (0..w * h).map(|i| { let (x, y) = ((i % w) as f32 / w as f32 - 0.5, (i / w) as f32 / h as f32 - 0.4);
        let k = (1. - (x * x * 1.6 + y * y * 1.2)).clamp(0., 1.); let n = r.f() - 0.5; // わずかな粒で縞を防ぐ
        [mix(176., 238., k) + n, mix(164., 230., k) + n, mix(176., 234., k) + n, 0.] }).collect()
}

/// 背景の切り替え。画像は最初に全部読み、使うときに広げる
struct Backdrop { w: usize, h: usize, list: Vec<(f32, f32, String)>, load: std::collections::HashMap<String, Vec<[u8; 3]>>, have: [(usize, Vec<Px>); 2], key: Option<(usize, usize, u32)>, view: Vec<Px> }
impl Backdrop {
    fn new(a: &Args, cues: &[cues::Cue]) -> Backdrop {
        let mut list = vec![(0., 0., a.bg.clone())]; list.extend(cues.iter().filter_map(|c| c.bg().map(|(f, d)| (c.t, d, f.to_string()))));
        let mut load = std::collections::HashMap::new();
        for (_, _, f) in &list { if !f.is_empty() && !load.contains_key(f) { load.insert(f.clone(), background(f, a.w, a.h).iter().map(|p| [0, 1, 2].map(|i| p[i] as u8)).collect()); } }
        Backdrop { w: a.w, h: a.h, list, load, have: [(usize::MAX, vec![]), (usize::MAX, vec![])], key: None, view: vec![] }
    }
    /// 時刻 t の背景を view に用意する。前と変わったら true
    fn update(&mut self, t: f32) -> bool {
        let to = self.list.iter().rposition(|l| l.0 <= t).unwrap_or(0); let (at, dur, _) = self.list[to]; let k = if dur > 0. { smooth(0., 1., (t - at) / dur) } else { 1. };
        let from = if k < 1. { to.saturating_sub(1) } else { to }; let key = Some((from, to, k.to_bits())); if key == self.key { return false; } self.key = key;
        for i in [from, to] { if self.have.iter().all(|h| h.0 != i) {
            let old = if self.have[0].0 == from || self.have[0].0 == to { 1 } else { 0 }; let f = &self.list[i].2;
            self.have[old] = (i, self.load.get(f).map_or_else(|| background("", self.w, self.h), |v| v.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, 0.]).collect())); } }
        let get = |i: usize| &self.have.iter().find(|h| h.0 == i).unwrap().1; let (x, y) = (get(from), get(to));
        self.view = if from == to { y.clone() } else { x.iter().zip(y).map(|(a, b)| std::array::from_fn(|c| mix(a[c], b[c], k))).collect() }; true
    }
}

fn main() {
    let a = args(); let start = std::time::Instant::now();
    let cues = a.cues.as_ref().map(|p| cues::load(p)).unwrap_or_default();
    let (clips, long) = sound::gather(&a.audio, &cues, cues.iter().find(|c| c.is_end()).map(|c| c.t));
    let n = (long * a.fps as f32).ceil().max(1.) as usize;
    let states = motion::animate(&sound::mouths(&clips, a.fps as f32, n), &cues, &a);
    let p = Parts { back: part!("back_hair", who().back_hair_box), inner: part!("inner_hair", HEAD), face: part!("face", HEAD), sclera: part!("sclera", HEAD), iris: part!("iris", HEAD), light: part!("highlight", HEAD),
        lash: part!("lash", HEAD), closed: part!("eye_closed", HEAD), smile: part!("eye_smile", HEAD), m0: part!("mouth_closed", HEAD), ma: part!("mouth_a", HEAD), mo: part!("mouth_o", HEAD), brow: part!("brow", HEAD), hair: part!("front_hair", who().upper_box), side: part!("hair_side", who().upper_box), tail: part!("hair_tail", who().upper_box), gear: part!("head_gear", who().upper_box) };
    let body = load_body();
    let mut sets = Backdrop::new(&a, &cues);
    let (size, fps, dur) = (format!("{}x{}", a.w, a.h), a.fps.to_string(), format!("{:.4}", n as f32 / a.fps as f32));
    let (files, blend) = sound::mixer(&clips, n as f32 / a.fps as f32);
    let mut enc = ffmpeg().args(["-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &size, "-r", &fps, "-i", "-"]).args(&files).args(["-filter_complex", &blend, "-map", "0:v", "-map", "[a]", "-t", &dur,
        "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-c:v", "libx264", "-preset", &a.preset, "-crf", &a.crf, "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
        "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", &a.out]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap_or_else(|e| die(format!("ffmpeg を起動できません: {e}")));
    let mut pipe = enc.stdin.take().unwrap();
    let mut err = enc.stderr.take().unwrap(); let log = std::thread::spawn(move || { let mut s = String::new(); let _ = err.read_to_string(&mut s); s });
    // 書き出しは別スレッドにして、描画と同時に進める
    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(3);
    let (back, used) = std::sync::mpsc::channel(); // 書き終えた入れ物は、次のコマに使い回す
    let wr = std::thread::spawn(move || rx.iter().all(|f| { let ok = pipe.write_all(&f).is_ok(); back.send(f).ok(); ok }));
    let (mut base, mut flat, mut key) = (vec![[0.; 4]; a.w * a.h], vec![0; a.w * a.h * 3], None);
    for s in &states {
        let c = lens(s, &a);
        let k = (s.pose, s.cam.map(f32::to_bits), s.at.map(f32::to_bits)); let new = sets.update(s.t);
        if new || key != Some(k) { render(&sets.view, a.w, &still(s, &c, &body), &mut base); pack(&base, &mut flat); key = Some(k); } // 動かない部分は描き直さない
        let mut out = used.try_recv().unwrap_or_else(|_| vec![0; flat.len()]); compose(&base, &flat, a.w, &moving(s, &c, &p, &body), &mut out);
        if tx.send(out).is_err() { break; }
    }
    drop(tx); wr.join().ok();
    let st = enc.wait().unwrap(); let log = log.join().unwrap();
    if !st.success() { die(format!("動画を書き出せません\n{log}")) }
    let (d, e) = (n as f32 / a.fps as f32, start.elapsed().as_secs_f32());
    eprintln!("完了: {} ({d:.1}秒の動画を{e:.1}秒で作成、実時間の{:.1}倍の速さ)", a.out, d / e);
}
