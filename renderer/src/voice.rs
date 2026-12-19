//! 音声から口の形を決める。音量で開き具合、声の響き(F1・F2)で母音を見分ける。
pub const RATE: usize = 16000;
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Vowel { #[default] A, I, U, E, O }
#[derive(Clone, Copy, Default)]
pub struct Mouth { pub open: f32, pub vowel: Vowel, pub energy: f32 }

/// 線形予測(LPC)で声道の響きを求め、低いほうから2つの山を返す
fn formants(x: &[f32]) -> Option<(f32, f32)> {
    const P: usize = 14;
    let n = x.len();
    let y: Vec<f32> = (0..n).map(|i| { let p = if i > 0 { x[i - 1] } else { 0. };
        (x[i] - 0.95 * p) * (0.54 - 0.46 * (std::f32::consts::TAU * i as f32 / n as f32).cos()) }).collect();
    let mut r = [0f64; P + 1];
    for (k, v) in r.iter_mut().enumerate() { *v = (k..n).map(|i| y[i] as f64 * y[i - k] as f64).sum(); }
    if r[0] < 1e-7 { return None; }
    r[0] *= 1.0001;
    let (mut a, mut e) = ([0f64; P + 1], r[0]); a[0] = 1.;
    for i in 1..=P {
        let k = -(0..i).map(|j| a[j] * r[i - j]).sum::<f64>() / e; let b = a;
        for j in 1..=i { a[j] = b[j] + k * b[i - j]; }
        e *= 1. - k * k;
    }
    let mag: Vec<f64> = (0..160).map(|i| { let w = std::f64::consts::TAU * (i as f64 * 25.) / RATE as f64;
        let (re, im) = a.iter().enumerate().fold((0., 0.), |(p, q), (k, c)| (p + c * (w * k as f64).cos(), q - c * (w * k as f64).sin()));
        1. / (re * re + im * im) }).collect();
    let mut pk = (9..139).filter(|&i| mag[i] > mag[i - 1] && mag[i] >= mag[i + 1]).map(|i| i as f32 * 25.);
    let f1 = pk.next()?; Some((f1, pk.find(|f| *f > f1 + 200.).unwrap_or(f1 * 1.5)))
}
pub fn analyze(pcm: &[f32], fps: f32, frames: usize) -> Vec<Mouth> {
    let win = RATE * 32 / 1000;
    let cut = |i: usize| { let c = ((i as f32 + 0.5) / fps * RATE as f32) as isize - win as isize / 2;
        (0..win as isize).map(|k| pcm.get((c + k).max(0) as usize).copied().unwrap_or(0.)).collect::<Vec<_>>() };
    let db: Vec<f32> = (0..frames).map(|i| { let x = cut(i); 10. * (x.iter().map(|v| v * v).sum::<f32>() / win as f32 + 1e-10).log10() }).collect();
    let mut s = db.clone(); s.sort_by(f32::total_cmp);
    let top = s.get(frames * 95 / 100).copied().unwrap_or(0.).max(-50.); // 録音の音量差を吸収する
    let en: Vec<f32> = db.iter().map(|d| ((d - top + 26.) / 24.).clamp(0., 1.)).collect();
    // 日本語(女声)の母音のおおよその響き
    const V: [(Vowel, f32, f32); 5] = [(Vowel::A, 850., 1450.), (Vowel::I, 330., 2750.), (Vowel::U, 380., 1450.), (Vowel::E, 540., 2250.), (Vowel::O, 500., 900.)];
    let score: Vec<[f32; 5]> = (0..frames).map(|i| {
        if en[i] < 0.12 { return [0.; 5]; }
        let x = cut(i); let zc = x.windows(2).filter(|w| w[0] * w[1] < 0.).count() as f32 / win as f32;
        if zc > 0.32 { return [0.; 5]; } // サ行などの息の音は母音の判定に使わない
        match formants(&x) { None => [0.; 5], Some((f1, f2)) => V.map(|(_, a, b)| {
            let d = ((f1 / a).ln() / 0.28).powi(2) + ((f2 / b).ln() / 0.25).powi(2); en[i] * (-0.5 * d).exp().max(1e-4) }) }
    }).collect();
    let mut last = Vowel::A;
    (0..frames).map(|i| {
        let at = |j: isize| (j >= 0 && (j as usize) < frames).then_some(j as usize);
        let mut t = [0f32; 5];
        for (k, w) in [(-1, 0.6), (0, 1.0), (1, 0.6)] { if let Some(j) = at(i as isize + k) { for c in 0..5 { t[c] += score[j][c] * w; } } }
        let b = (0..5).max_by(|&p, &q| t[p].total_cmp(&t[q])).unwrap();
        if t[b] > 0. { last = V[b].0; }
        let e = [(-1, 0.22), (0, 0.56), (1, 0.22)].iter().map(|(k, w)| at(i as isize + k).map_or(0., |j| en[j]) * w).sum::<f32>();
        Mouth { open: e, vowel: last, energy: en[i] }
    }).collect()
}
