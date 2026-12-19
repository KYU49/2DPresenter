//! 動きの指示。時刻つきの JSON の並びを読み、その時点の姿勢・向き・表情を求める。
use serde::Deserialize;
#[derive(Deserialize, Clone, Copy, PartialEq, Default, Debug)] #[serde(rename_all = "lowercase")]
pub enum Pose { #[default] Desk, Clasp, Down, Open }
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)] #[serde(rename_all = "lowercase")]
pub enum Frame { Wide, Bust, Full }
/// 手ぶりをする腕(画面で見た左右)
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)] #[serde(rename_all = "lowercase")]
pub enum Side { Left, Right, Both }
/// 手を上げるのは、ふだんはキャラクターの右手(画面の左側)
fn left() -> Side { Side::Left }
fn three() -> f32 { 3. }
fn one() -> f32 { 1. }
fn two() -> f32 { 2. }
/// amount は -1〜1。左右は「画面で見て」右が正。
#[derive(Deserialize, Debug)] #[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Act {
    Tilt { #[serde(default = "one")] amount: f32, #[serde(default = "two")] duration: f32 },
    Turn { #[serde(default = "one")] amount: f32, #[serde(default = "two")] duration: f32 },
    Look { #[serde(default)] x: f32, #[serde(default)] y: f32, #[serde(default = "two")] duration: f32 },
    Nod { #[serde(default = "one")] amount: f32, #[serde(default = "one")] count: f32 },
    Bow { #[serde(default = "one")] amount: f32, #[serde(default = "two")] duration: f32 },
    Smile { #[serde(default = "two")] duration: f32 },
    Brow { #[serde(default = "one")] amount: f32, #[serde(default = "two")] duration: f32 },
    Blink {},
    Face { name: Mood, #[serde(default = "three")] duration: f32 },
    Gesture { #[serde(default = "left")] side: Side, #[serde(default = "two")] duration: f32 },
    Wave { #[serde(default = "left")] side: Side, #[serde(default = "two")] duration: f32 },
    Pose { name: Pose },
    Frame { name: Frame, #[serde(default)] duration: f32 },
}
#[derive(Deserialize)] struct Raw { t: f32, #[serde(flatten)] rest: serde_json::Map<String, serde_json::Value> }
pub struct Cue { pub t: f32, act: Act }
impl Cue { pub fn is_blink(&self) -> bool { matches!(self.act, Act::Blink {}) } }

pub fn parse(s: &str) -> Result<Vec<Cue>, String> {
    let raw: Vec<Raw> = serde_json::from_str(s).map_err(|e| e.to_string())?;
    let mut v = raw.into_iter().enumerate().map(|(i, r)| {
        let act: Act = serde_json::from_value(r.rest.into()).map_err(|e| format!("{}番目の指示: {e}", i + 1))?;
        let (a, d) = match &act { Act::Tilt { amount, duration } | Act::Turn { amount, duration } | Act::Bow { amount, duration } | Act::Brow { amount, duration } => (*amount, *duration),
            Act::Look { x, y, duration } => (x.abs().max(y.abs()), *duration), Act::Nod { amount, count } => (*amount, *count), Act::Smile { duration } | Act::Gesture { duration, .. } | Act::Wave { duration, .. } | Act::Face { duration, .. } => (0., *duration), Act::Frame { duration, .. } => (0., duration + 1.), _ => (0., 1.) };
        if !(r.t >= 0. && a.abs() <= 1. && d > 0.) { return Err(format!("{}番目の指示: t は0以上、amount・x・y は -1〜1、duration は正の数にしてください", i + 1)); }
        Ok(Cue { t: r.t, act }) }).collect::<Result<Vec<_>, _>>()?;
    v.sort_by(|a, b| a.t.total_cmp(&b.t)); Ok(v)
}
pub fn load(p: &str) -> Vec<Cue> {
    let s = std::fs::read_to_string(p).unwrap_or_else(|e| crate::die(format!("動きの指示 {p} を読めません: {e}")));
    parse(&s).unwrap_or_else(|e| crate::die(format!("動きの指示 {p} が正しくありません\n{e}")))
}
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Arm { #[default] Rest, Show, Wave }
/// 表情の名前
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)] #[serde(rename_all = "lowercase")]
pub enum Mood { Happy, Serious, Sad, Angry, Surprise, Shy, Doubt, Wink }
/// 顔の各部の量。0 がふだんの顔
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Look { pub brow: f32, /** 眉の内側を上げる(困り顔)。負で下げる(怒り顔) */ pub slant: f32, /** 目の開き */ pub lid: f32, /** 口角 */ pub corner: f32, /** 瞳の大きさ */ pub iris: f32, pub blush: f32, pub wink: f32 }
impl Look { pub fn parts(&self) -> [f32; 7] { [self.brow, self.slant, self.lid, self.corner, self.iris, self.blush, self.wink] }
    pub fn from(v: [f32; 7]) -> Look { Look { brow: v[0], slant: v[1], lid: v[2], corner: v[3], iris: v[4], blush: v[5], wink: v[6] } } }
impl Mood { fn look(self) -> Look { let z = Look::default(); match self {
    Mood::Happy => Look { brow: 0.7, slant: 0.2, lid: -0.16, corner: 0.9, blush: 0.5, ..z }, Mood::Serious => Look { brow: -0.5, slant: -0.6, lid: -0.08, corner: -1.0, ..z },
    Mood::Sad => Look { brow: 0.2, slant: 1.3, lid: -0.22, corner: -1.7, iris: 0.03, ..z }, Mood::Angry => Look { brow: -1.0, slant: -1.5, lid: -0.14, corner: -1.8, iris: -0.05, ..z },
    Mood::Surprise => Look { brow: 1.8, slant: 0.2, lid: 0.12, corner: -0.8, iris: -0.16, ..z }, Mood::Shy => Look { brow: 0.3, slant: 1.0, lid: -0.24, corner: 0.4, blush: 1.0, ..z },
    Mood::Doubt => Look { brow: -0.5, slant: -0.3, lid: -0.42, corner: -1.3, ..z }, Mood::Wink => Look { brow: 0.6, corner: 1.0, blush: 0.4, wink: 1.0, ..z } } } }
pub struct Now { pub look: Look, pub yaw: f32, pub pitch: f32, pub roll: f32, pub gx: f32, pub gy: f32, pub smile: f32, pub brow: f32, pub pose: Pose, pub since: f32, pub prev: Pose, pub arm: [Arm; 2], pub cam: [f32; 2] }
fn ease(x: f32) -> f32 { let x = x.clamp(0., 1.); x * x * (3. - 2. * x) }
/// duration 秒のあいだ動きを保ち、前後はなめらかにつなぐ
fn hold(d: f32, dur: f32, r: f32) -> f32 { let r = r.min(dur / 2.); ease(d / r) * ease((dur - d) / r) }
/// 動いている間は 1。戻る時間を見込んで、終わりの少し前に切る
fn on(d: f32, dur: f32) -> f32 { if d < (dur - 0.4).max(dur * 0.6) { 1. } else { 0. } }
pub fn eval(cues: &[Cue], t: f32, pose: Pose, frame: Frame) -> Now {
    let mut n = Now { look: Look::default(), yaw: 0., pitch: 0., roll: 0., gx: 0., gy: 0., smile: 0., brow: 0., pose, since: 9., prev: pose, arm: [Arm::Rest; 2], cam: crate::camera(frame) };
    for c in cues.iter().take_while(|c| c.t <= t) {
        let d = t - c.t;
        match &c.act {
            Act::Tilt { amount, duration } => n.roll += amount * 8. * on(d, *duration),
            Act::Turn { amount, duration } => { let k = amount * on(d, *duration); n.yaw += k; n.gx += k * 0.5; }
            Act::Look { x, y, duration } => { let k = on(d, *duration); n.gx += x * k; n.gy += y * k; n.yaw += x * 0.25 * k; }
            Act::Nod { amount, count } => { let p = d / 0.5; if p < *count { n.pitch += amount * 1.3 * (std::f32::consts::PI * p.fract()).sin().powi(2); } }
            Act::Bow { amount, duration } => { let k = amount * on(d, *duration); n.pitch += k * 2.2; n.gy += k * 0.6; }
            Act::Smile { duration } => n.smile = n.smile.max(hold(d, *duration, 0.2)),
            Act::Brow { amount, duration } => n.brow += amount * hold(d, *duration, 0.2),
            Act::Face { name, duration } => if d < *duration { n.look = name.look(); }
            Act::Blink {} => {}
            Act::Gesture { side, duration } | Act::Wave { side, duration } => if d < *duration {
                let k = if matches!(c.act, Act::Wave { .. }) { Arm::Wave } else { Arm::Show };
                if *side != Side::Right { n.arm[0] = k; } if *side != Side::Left { n.arm[1] = k; } }
            Act::Pose { name } => if n.pose != *name { n.prev = n.pose; n.pose = *name; n.since = d; }
            Act::Frame { name, duration } => { let (k, to) = (if *duration > 0. { ease(d / duration) } else { 1. }, crate::camera(*name)); for i in 0..2 { n.cam[i] += (to[i] - n.cam[i]) * k; } }
        }
    }
    n.yaw = n.yaw.clamp(-1.2, 1.2); n.roll = n.roll.clamp(-10., 10.); n.pitch = n.pitch.clamp(-2.4, 2.4); n
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn 指示を時刻順に読む() { let c = parse(r#"[{"t":5,"action":"pose","name":"clasp"},{"t":1,"action":"tilt","amount":-1}]"#).unwrap(); assert_eq!(c[0].t, 1.);
        assert!(eval(&c, 2., Pose::Desk, Frame::Wide).roll < -7.9); assert_eq!(eval(&c, 0.5, Pose::Desk, Frame::Wide).roll, 0.); assert_eq!(eval(&c, 6., Pose::Desk, Frame::Wide).pose, Pose::Clasp); }
    #[test] fn 手ぶりの左右() { let c = parse(r#"[{"t":1,"action":"gesture","side":"left"},{"t":2,"action":"gesture","side":"both","duration":3}]"#).unwrap(); let a = |t| eval(&c, t, Pose::Desk, Frame::Wide).arm;
        assert_eq!((a(0.5), a(1.5), a(2.5), a(5.5)), ([Arm::Rest; 2], [Arm::Show, Arm::Rest], [Arm::Show; 2], [Arm::Rest; 2])); }
    #[test] fn 手を振るのは右手() { let c = parse(r#"[{"t":1,"action":"wave"}]"#).unwrap(); assert_eq!(eval(&c, 2., Pose::Desk, Frame::Wide).arm, [Arm::Wave, Arm::Rest]); }
    #[test] fn 表情は時間が来たら戻る() { let c = parse(r#"[{"t":1,"action":"face","name":"sad","duration":2}]"#).unwrap(); assert!(eval(&c, 2., Pose::Desk, Frame::Wide).look.slant > 1.); assert_eq!(eval(&c, 3.1, Pose::Desk, Frame::Wide).look, Look::default()); }
    #[test] fn 誤った指示を断る() { for s in [r#"[{"t":1,"action":"dance"}]"#, r#"[{"t":1,"action":"tilt","amount":9}]"#, r#"[{"t":1,"action":"tilt","amout":1}]"#, r#"[{"t":-1,"action":"blink"}]"#, r#"[{"action":"blink"}]"#] { assert!(parse(s).is_err(), "{s}"); } }
}
