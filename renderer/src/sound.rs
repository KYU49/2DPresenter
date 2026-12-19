//! 動画に入れる音声。時刻をずらして重ね、口を動かす音声だけを解析する。
use crate::{capture, cues::Cue, die, ffmpeg, voice::{analyze, Mouth, RATE}};
pub struct Clip { file: String, start: f32, len: f32, lipsync: bool, volume: f32, cut: bool, mono: bool, pcm: Vec<f32> }
impl Clip { fn end(&self) -> f32 { self.start + self.len } }
/// 最後の音声のあとに残す余韻(秒)
const TAIL: f32 = 0.4;
/// cut の付いた音声が始まったら、口の設定が同じ前の音声を止める
fn switch(v: &mut Vec<Clip>) {
    v.sort_by(|a, b| a.start.total_cmp(&b.start));
    for i in 1..v.len() { if v[i].cut { let (t, lip) = (v[i].start, v[i].lipsync); for c in &mut v[..i] { if c.lipsync == lip && c.end() > t { c.len = t - c.start; c.cut = true; } } } }
    for c in v.iter_mut() { c.pcm.truncate((c.len * RATE as f32).round() as usize); } v.retain(|c| !c.pcm.is_empty());
}
/// 音声を集めて、動画の長さ(秒)と一緒に返す。end があればその時刻で動画を終える
pub fn gather(first: &str, cues: &[Cue], end: Option<f32>) -> (Vec<Clip>, f32) {
    let one = |file: &str, start: f32, lipsync: bool, volume: f32, cut: bool| {
        let head = capture(ffmpeg().args(["-i", file, "-vn", "-t", "0.1", "-f", "wav", "-"]), &format!("音声 {file} ")); let mono = head.get(22) == Some(&1); // WAV の見出しにあるチャンネル数
        let raw = capture(ffmpeg().args(["-i", file, "-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"]), &format!("音声 {file} "));
        let pcm: Vec<f32> = raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(); Clip { file: file.into(), start, len: pcm.len() as f32 / RATE as f32, lipsync, volume, cut, mono, pcm } };
    let mut v = vec![]; if !first.is_empty() { v.push(one(first, 0., true, 1., false)); }
    for c in cues { if let Some((file, lipsync, volume, cut)) = c.audio() { v.push(one(file, c.t, lipsync, volume, cut)); } }
    if v.is_empty() { die("音声がありません。--audio か、動きの指示の audio で指定してください") }
    switch(&mut v); let long = end.unwrap_or_else(|| v.iter().map(Clip::end).fold(0., f32::max) + TAIL); v.retain(|c| c.start < long); (v, long)
}
/// 口の動き。音声ごとに解析するので、録音の音量がそろっていなくてもよい
pub fn mouths(clips: &[Clip], fps: f32, n: usize) -> Vec<Mouth> {
    let mut out = vec![Mouth::default(); n];
    for c in clips.iter().filter(|c| c.lipsync) {
        let from = (c.start * fps).floor() as usize; let to = (((c.end() + TAIL) * fps).ceil() as usize).min(n); if from >= to { continue; }
        let mut pcm = vec![0.; ((c.start - from as f32 / fps).max(0.) * RATE as f32).round() as usize]; pcm.extend(&c.pcm);
        for (o, m) in out[from..to].iter_mut().zip(analyze(&pcm, fps, to - from)) { if m.open >= o.open { *o = m; } }
    }
    out
}
/// ffmpeg の入力と、重ね合わせの指定。音声の入力番号は 1 から始まる
pub fn mixer(clips: &[Clip], long: f32) -> (Vec<String>, String) {
    let files = clips.iter().flat_map(|c| ["-i".into(), c.file.clone()]).collect();
    // モノラルをステレオに広げると ffmpeg が音を 3dB 下げるので、その分を戻す
    let mut f: Vec<String> = clips.iter().enumerate().map(|(i, c)| {
        let len = c.len.min(long - c.start); let fade = if c.cut && len == c.len { 0.04f32 } else if len < c.len { TAIL } else { 0. }.min(len);
        let out = if fade > 0. && (len < c.pcm.len() as f32 / RATE as f32 || c.cut) { format!(",afade=t=out:st={:.4}:d={fade:.4}", len - fade) } else { String::new() };
        format!("[{}:a:0]aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,atrim=end={len:.4}{out},volume={:.4},adelay={}:all=1[a{i}]", i + 1, c.volume * if c.mono { std::f32::consts::SQRT_2 } else { 1. }, (c.start * 1000.).round())
    }).collect();
    let all: String = (0..clips.len()).map(|i| format!("[a{i}]")).collect();
    f.push(if clips.len() > 1 { format!("{all}amix=inputs={}:duration=longest:dropout_transition=0:normalize=0,alimiter=limit=0.97:level=disabled,apad[a]", clips.len()) } else { format!("{all}apad[a]") });
    (files, f.join(";"))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn clip(start: f32, len: f32, lipsync: bool, cut: bool) -> Clip { Clip { file: String::new(), start, len, lipsync, volume: 1., cut, mono: true, pcm: (0..(len * RATE as f32) as usize).map(|i| (i as f32 * 0.1).sin() * 0.3).collect() } }
    #[test] fn 切り替えは同じ種類の音声だけを止める() { let mut v = vec![clip(0., 10., true, false), clip(0., 10., false, false), clip(4., 3., true, true)]; switch(&mut v);
        assert_eq!(v.iter().map(|c| (c.lipsync, c.len)).collect::<Vec<_>>(), [(true, 4.), (false, 10.), (true, 3.)]); assert_eq!(v[0].pcm.len(), 4 * RATE); }
    #[test] fn 口を動かすのは設定した音声だけ() { let v = [clip(0., 1., false, false), clip(2., 1., true, false)]; let m = mouths(&v, 30., 120);
        assert!(m[..59].iter().all(|m| m.open == 0.)); assert!(m[75].open > 0.5); assert!(m[100..].iter().all(|m| m.open < 0.05)); }
}
