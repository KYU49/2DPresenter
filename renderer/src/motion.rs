//! 動きの計算。話の区切りと声の強弱から、姿勢の変化・うなずき・息継ぎ・視線・口・髪の揺れを作る。
use crate::{cues::{self, Arm, Cue, Look, Pose}, voice::{Mouth, Vowel}, Args};

/// 1フレーム分の姿
#[derive(Clone, Copy, Default)]
pub struct State {
    pub yaw: f32, pub pitch: f32, pub roll: f32, pub gx: f32, pub gy: f32, pub eye: f32, pub smile: f32, pub brow: f32,
    /// 口の幅と高さ(頭の画像での px)
    pub mw: f32, pub mh: f32,
    pub breath: f32, pub lean: f32, pub twist: f32, pub hip: f32,
    /// 髪の揺れ [根元側, 毛先]
    pub front: [f32; 2], pub back: [f32; 2], pub tail: [f32; 2],
    pub pose: Pose, pub cam: [f32; 2], pub at: [f32; 3], pub look: Look, pub t: f32,
    /// 直前の姿勢と、切り替えの進み(0〜1)
    pub prev: Pose, pub swap: f32,
    /// 腕 [画面の左, 右]: 上げ具合(0=下ろす, 1=上げる)と、上げた手の揺れ(度)
    pub arm: [f32; 2], pub wave: [f32; 2],
    /// 上げている腕の形と、バイバイの振り[前腕, 手首](度)
    pub kind: [Arm; 2], pub bye: [[f32; 2]; 2],
}
pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 40) as f32 / (1u64 << 24) as f32 }
    fn r(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    /// 0 の近くが出やすい -1〜1 の値
    fn n(&mut self) -> f32 { (self.f() + self.f() + self.f()) * 2. / 3. - 1. }
}
pub fn smooth(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
/// 周期のない、なめらかなゆらぎ
fn drift(seed: u64, t: f32) -> f32 {
    let v = |i: i64| { let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed.wrapping_mul(0xD1B5_4A32_D192_ED03); x ^= x >> 31; x = x.wrapping_mul(0x94D0_49BB_1331_11EB); x ^= x >> 29; (x >> 40) as f32 / (1u64 << 23) as f32 - 1. };
    let i = t.floor(); let f = t - i; let k = f * f * f * (f * (f * 6. - 15.) + 10.); v(i as i64) * (1. - k) + v(i as i64 + 1) * k
}
/// ばね。目標へ向かって、ゆっくり動き出し、自然に止まる
#[derive(Clone, Copy, Default)]
struct Spring { x: f32, v: f32 }
impl Spring { fn to(&mut self, goal: f32, w: f32, z: f32, dt: f32) -> f32 { for _ in 0..4 { let h = dt / 4.; self.v += (w * w * (goal - self.x) - 2. * z * w * self.v) * h; self.x += self.v * h; } self.x } }

/// 声のあるひと続きの区間(秒)。0.16 秒以上の間で区切る
fn phrases(v: &[Mouth], fps: f32) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = vec![]; let mut s = None;
    for i in 0..=v.len() { let on = i < v.len() && v[i].energy > 0.12;
        match (on, s) { (true, None) => s = Some(i), (false, Some(a)) => { let (a, b) = (a as f32 / fps, i as f32 / fps);
            match out.last_mut() { Some(l) if a - l.1 < 0.16 => l.1 = b, _ => out.push((a, b)) } s = None; } _ => {} } }
    out.retain(|p| p.1 - p.0 > 0.1); out
}
/// 声が強まる山(時刻, 強さ)
fn accents(v: &[Mouth], fps: f32) -> Vec<(f32, f32)> {
    let r = (fps * 0.10) as isize; let at = |i: isize| v[i.clamp(0, v.len() as isize - 1) as usize].energy;
    let e: Vec<f32> = (0..v.len() as isize).map(|i| (-r..=r).map(|k| at(i + k)).sum::<f32>() / (2 * r + 1) as f32).collect();
    let w = (fps * 0.35) as usize; let mut out: Vec<(f32, f32)> = vec![];
    for i in 1..e.len().saturating_sub(1) {
        if e[i] < e[i - 1] || e[i] <= e[i + 1] { continue; }
        let lo = e[i.saturating_sub(w)..i].iter().copied().fold(1., f32::min); let p = e[i] - lo; let t = i as f32 / fps;
        if p > 0.18 && out.last().is_none_or(|l| t - l.0 > 0.5) { out.push((t, (p * 1.4).min(1.))); }
    }
    out
}
struct Posture { t: f32, yaw: f32, pitch: f32, roll: f32, lean: f32, twist: f32 }

pub fn animate(voice: &[Mouth], cues: &[Cue], a: &Args) -> Vec<State> {
    let (fps, n) = (a.fps as f32, voice.len()); let dt = 1. / fps; let end = n as f32 / fps;
    let mut g = Rng(a.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1); for _ in 0..8 { g.f(); }
    let ph = phrases(voice, fps); let ac = accents(voice, fps);

    // 姿勢: 話し始めや長い話の途中で向きを変え、しばらく保つ。ときどき正面に戻る
    let mut ps = vec![Posture { t: -1., yaw: 0., pitch: 0., roll: 0., lean: 0., twist: 0. }]; let mut side = if g.f() < 0.5 { 1. } else { -1. };
    let mut put = |t: f32, big: f32, g: &mut Rng| {
        if t - ps.last().unwrap().t < 0.9 { return; }
        let yaw = if g.f() < 0.28 { g.n() * 0.20 } else { side *= if g.f() < 0.72 { -1. } else { 1. }; side * g.r(0.40, 1.0) } * big;
        ps.push(Posture { t, yaw, pitch: g.r(-0.30, 0.30) * big, roll: yaw * g.r(-1.6, 4.4) + g.n() * 4.2 * big, lean: yaw * g.r(7., 15.) + g.n() * 6. * big, twist: yaw * 0.8 + g.n() * 0.8 * big });
    };
    for (i, &(s, e)) in ph.iter().enumerate() {
        put((s + g.r(-0.16, 0.10)).max(0.), if i == 0 { 0.7 } else { 1. }, &mut g);
        let mut t = s + g.r(1.5, 2.9); while t < e - 0.6 { let near = ac.iter().map(|x| x.0 - 0.12).min_by(|p, q| (p - t).abs().total_cmp(&(q - t).abs())).filter(|x| (x - t).abs() < 0.5); put(near.unwrap_or(t), 0.85, &mut g); t += g.r(1.5, 2.9); }
        if ph.get(i + 1).is_none_or(|q| q.0 - e > 0.9) { put(e + 0.25, 0.25, &mut g); }
    }
    // うなずき: 強調の一部と、文の終わり。(時刻, 深さ, 長さ)
    let mut nods: Vec<(f32, f32, f32)> = vec![];
    for &(t, p) in &ac { if g.f() < 0.62 { nods.push((t - 0.10, p * g.r(0.40, 0.95), g.r(0.36, 0.54))); } }
    for (i, &(s, e)) in ph.iter().enumerate() { if e - s > 0.7 && ph.get(i + 1).is_none_or(|q| q.0 - e > 0.3) { nods.push((e - 0.22, g.r(0.70, 1.15), g.r(0.54, 0.74))); } }
    let brows: Vec<(f32, f32)> = ac.iter().filter(|x| x.1 > 0.3).filter_map(|x| (g.f() < 0.30).then(|| (x.0 - 0.12, g.r(0.35, 0.8)))).collect();
    // まばたき: 話の切れ目と姿勢を変える瞬間に出やすい
    let mut bl: Vec<f32> = cues.iter().filter(|c| c.is_blink()).map(|c| c.t).collect();
    let mut cand: Vec<f32> = ph.iter().map(|p| p.1 + 0.04).chain(ps.iter().skip(1).map(|p| p.t + 0.06)).filter(|_| g.f() < 0.5).collect(); cand.sort_by(f32::total_cmp); cand.push(end + 9.);
    let mut t = g.r(0.9, 2.2);
    for c in cand { while t < c - 0.8 && t < end { bl.push(t); t += g.r(1.9, 4.8); } if c < end && c > t - 2.6 && bl.iter().all(|b| (b - c).abs() > 0.9) { bl.push(c); if g.f() < 0.14 { bl.push(c + 0.30); } t = c + g.r(1.9, 4.8); } }
    // 視線: 小さく素早い動き
    let mut eyes = vec![(0., 0., 0.)]; let mut t = g.r(0.5, 1.2); while t < end { eyes.push((t, g.n() * 0.13, g.n() * 0.10)); t += g.r(0.5, 2.0); }

    let sd = a.seed.wrapping_mul(16);
    let [mut yaw, mut pitch, mut roll, mut lean, mut twist, mut hip, mut gx, mut gy, mut br, mut mw, mut mh, mut bw] = [Spring::default(); 12];
    let (mut cy, mut cp, mut cr, mut hf, mut hb) = (Spring::default(), Spring::default(), Spring::default(), Spring::default(), Spring::default());
    let mut arm = [Spring::default(); 2]; let mut beat = [Spring::default(); 2]; let mut kind = [Arm::Show; 2]; let mut clock = [0f32; 2]; let mut swing = [[Spring::default(); 2]; 2];
    let mut face = [Spring::default(); 7];
    mw.x = 88.; let (mut pi, mut ei) = (0, 0); let (mut vow, mut run, mut cand) = (Vowel::A, 0, Vowel::A);
    let mut st: Vec<State> = Vec::with_capacity(n); let mut sway: Vec<(f32, f32)> = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / fps; let c = cues::eval(cues, t, a.pose, a.frame, a.at);
        while pi + 1 < ps.len() && ps[pi + 1].t <= t { pi += 1; } while ei + 1 < eyes.len() && eyes[ei + 1].0 <= t { ei += 1; }
        let p = &ps[pi]; let busy = 1. - 0.8 * (c.yaw.abs().max(c.roll.abs() / 8.).max(c.pitch.abs() / 2.)).min(1.); // 指示の動きがあるあいだは自動の動きを控える
        let mut s = State { t, prev: c.prev, swap: if c.pose == Pose::Desk || c.prev == Pose::Desk { 1. } else { (c.since / 0.42).min(1.) }, pose: c.pose, smile: c.smile, cam: c.cam, at: c.at, ..Default::default() };
        let mut nod: f32 = nods.iter().map(|&(a, k, d)| { let u = (t - a) / d; if u <= 0. || u >= 1. { 0. } else { k * smooth(0., 0.36, u) * (1. - smooth(0.36, 1., u)) } }).fold(0., f32::max);
        nod *= busy * 0.18; // 話しながらのうなずきは、指示の nod よりずっと浅くする
        // 腕: ばねで上げ下げし、上げている間は強調に合わせて手を軽く振る
        let hit: f32 = ac.iter().map(|&(at, p)| { let u = (t - at + 0.12) / 0.42; if u <= 0. || u >= 1. { 0. } else { p * (std::f32::consts::PI * u).sin().powi(2) } }).fold(0., f32::max);
        let mut sway_by = 0.; // 手を振る勢いで、体もわずかに揺れる
        for k in 0..2 { // 手を上げるのは、指示があるときだけ。別の形へ替えるときは、いったん下ろしてから上げ直す
            if c.arm[k] != Arm::Rest && arm[k].x < 0.45 { if kind[k] != c.arm[k] { clock[k] = 0.; } kind[k] = c.arm[k]; } let up = if c.arm[k] != Arm::Rest && c.arm[k] == kind[k] { 1. } else { 0. };
            s.kind[k] = kind[k]; let on = if kind[k] == Arm::Wave { smooth(0.45, 0.95, arm[k].x) } else { 0. };
            if up == 0. && arm[k].x < 0.1 { clock[k] = 0.; } clock[k] += dt * on; // 上がりきってから振り始める
            let ph = std::f32::consts::TAU * (1.6 * clock[k] + 0.12 * drift(sd + 11, t * 0.8)); let big = on * (1. + 0.22 * drift(sd + 10, t * 1.1)); // 速さと幅に少しむらをつける
            s.bye[k] = [swing[k][0].to((ph.sin() * 12. - 5.) * big, 26., 0.9, dt), swing[k][1].to(-(ph - 0.75).sin() * 18. * big - 11. * on, 26., 0.8, dt)]; // 手首は前腕と同じ向きに、少し遅れてしなる
            sway_by += (ph - 0.4).sin() * 1.6 * on * if k == 0 { 1. } else { -1. };
            s.arm[k] = arm[k].to(up, if up > 0. { 10.5 } else { 8.5 }, if up > 0. { 0.74 } else { 0.95 }, dt).max(0.);
            s.wave[k] = beat[k].to(hit * 11., 15., 0.6, dt) + drift(sd + 8 + k as u64, t * 0.8) * 2.5; }
        let reach = (s.arm[1] - s.arm[0]).clamp(-1., 1.); // 上げた手のほうへ、わずかに顔と体を向ける
        // 頭は先に動き、体は遅れてついてくる
        let ay = yaw.to((p.yaw * (1. - 0.5 * reach.abs()) + reach * 0.34) * busy, 6.2, 0.86, dt); let ar = roll.to(p.roll * busy, 5.2, 0.84, dt); let ap = pitch.to(p.pitch * busy, 5.6, 0.9, dt);
        let (ky, kp, kr) = (cy.to(c.yaw, 8.5, 0.80, dt), cp.to(c.pitch, 11., 0.85, dt), cr.to(c.roll, 8., 0.78, dt));
        s.yaw = ay + ky + drift(sd + 1, t * 0.9) * 0.17; s.roll = ar + kr + drift(sd + 2, t * 0.7) * 1.3; s.pitch = ap + kp + nod * 1.35 + drift(sd + 3, t * 0.8) * 0.16;
        s.lean = lean.to(p.lean * busy + reach * 5. + c.yaw * 9. + c.roll * 0.9, 3.0, 0.9, dt) + drift(sd + 4, t * 0.45) * 4. + sway_by;
        s.twist = twist.to(p.twist * busy + c.yaw * 0.6 + c.roll * 0.10, 3.2, 0.9, dt); s.hip = hip.to(drift(sd + 5, t * 0.16) * 11., 1.6, 1., dt);
        // 目は相手(画面)を見続けるので、頭が向いた分だけ逆に動く。指示で向いたときは顔と同じ向き
        let e = eyes[ei]; s.gx = (gx.to(e.1 + c.gx, 38., 0.95, dt) - ay * 0.34).clamp(-1., 1.); s.gy = (gy.to(e.2 + c.gy, 38., 0.95, dt) - (ap + nod) * 0.22).clamp(-1., 1.);
        s.eye = bl.iter().map(|b| { let d = t - b; if d < 0. { 1. } else if d < 0.085 { 1. - smooth(0., 0.085, d) } else if d < 0.11 { 0. } else { smooth(0.11, 0.30, d) } }).fold(1., f32::min) * (1. - 0.10 * nod) * (1. - 0.62 * smooth(0.9, 2.1, s.pitch)); // 深く下を向くと、まぶたも下がる
        s.brow = c.brow + bw.to(brows.iter().map(|&(a, k)| if t >= a && t < a + 0.38 { k } else { 0. }).fold(0., f32::max) + ap * -0.25, 13., 0.9, dt);
        let to = c.look.parts(); s.look = Look::from(std::array::from_fn(|k| face[k].to(to[k], if k == 6 { 24. } else { 12. }, 0.85, dt)));
        // 息: 話す直前に吸い、話しながら吐く。黙っているときはゆっくり呼吸
        let goal = match ph.iter().position(|p| t < p.1) { Some(k) => { let (b, e) = ph[k]; if t >= b { 0.85 - 0.75 * ((t - b) / (e - b).max(2.2)) } else if b - t < 0.45 { 1. } else { 0.4 + 0.35 * (t * 1.6).sin() } } None => 0.4 + 0.35 * (t * 1.6).sin() };
        s.breath = br.to(goal, if goal > br.x { 7. } else { 3.2 }, 1., dt);
        // 口: 幅と高さを別々になめらかにつなぎ、母音から母音へ形が移っていくようにする
        let v = voice[i]; if v.vowel == cand { run += 1 } else { cand = v.vowel; run = 1 } if run >= 2 || v.open < 0.15 { vow = cand }
        let (w, h) = match vow { Vowel::A => (90., 48.), Vowel::I => (93., 19.), Vowel::U => (38., 23.), Vowel::E => (88., 31.), Vowel::O => (50., 40.) };
        let o = smooth(0.08, 1.05, v.open); s.mw = mw.to(w * (0.86 + 0.14 * o), 34., 1., dt); s.mh = mh.to(h * o, 52., 1., dt).max(0.);
        // 髪: 頭と体の速さに押されて揺れる
        let q = s.lean + s.yaw * 14. + s.roll * -3.4; let d = st.last().map_or(0., |l| q - (l.lean + l.yaw * 14. + l.roll * -3.4)) * fps;
        for (h, hz, z) in [(&mut hf, 1.25f32, 0.24f32), (&mut hb, 0.92, 0.22)] { let w = std::f32::consts::TAU * hz; h.v -= d * 3.0 * dt * w * 0.9; h.to(0., w, z, dt); }
        let soft = |x: f32, m: f32| m * (x / m).tanh(); // 大きく揺れるほど伸びにくくする
        sway.push((soft(hf.x, 26.) + drift(sd + 6, t * 0.5) * 2., soft(hb.x, 30.) + drift(sd + 7, t * 0.4) * 2.6));
        let late = |sec: f32| sway[i.saturating_sub((sec * fps).round() as usize)]; // 毛先ほど遅れる
        s.front = [late(0.).0, late(0.10).0]; s.back = [late(0.03).1, late(0.16).1]; s.tail = [late(0.04).1 * 1.15, late(0.20).1 * 1.5]; // ツインテールは長いので、大きく遅れて揺れる
        st.push(s);
    }
    if let Ok(p) = std::env::var("TOKIWA_TRACE") { // 調整用: 動きの値を書き出す
        let r = |s: &State| [s.yaw, s.pitch, s.roll, s.lean, s.twist, s.breath, s.gx, s.eye, s.mw, s.mh, s.front[1], s.back[1]].map(|v| v.to_string()).join(",");
        let _ = std::fs::write(p, st.iter().map(r).collect::<Vec<_>>().join("\n"));
    }
    st
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn 話の区切りを見つける() { let m = |e| Mouth { energy: e, ..Default::default() };
        let v: Vec<Mouth> = (0..90).map(|i| m(if (10..40).contains(&i) || (55..80).contains(&i) { 1. } else { 0. })).collect();
        let p = phrases(&v, 30.); assert_eq!(p.len(), 2); assert!((p[1].0 - 55. / 30.).abs() < 0.01); }
}
