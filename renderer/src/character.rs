//! キャラクターごとの位置。assets/character.json から読む。座標は立ち絵の左端と、上端から top だけ下がった所が原点。
use serde::Deserialize;
use std::sync::OnceLock;
type P = (f32, f32);
#[derive(Deserialize)]
pub struct Camera { pub wide: [f32; 2], pub bust: [f32; 2], pub full: [f32; 2] }
/// 知らない項目(絵を仕上げる道具だけが使うもの)は読み飛ばす
#[derive(Deserialize)]
pub struct Character {
    pub canvas: P,
    /// 立ち絵の上端の y。頭の上に高い飾りがあると負になる
    #[serde(default)]
    pub top: f32,
    /// 左右の瞳の中心
    pub eyes: [P; 2],
    /// 口の上端・あご先の高さと、首の付け根
    pub mouth: f32, pub chin: f32, pub neck: P,
    /// 肩・腰・足首の高さと、机の上端
    pub shoulder: f32, pub waist: f32, pub foot: f32, pub desk: f32,
    /// 体の中心線。手を振る腕を左右に返すときに使う
    pub mirror: f32,
    /// ひじと手首。rest と show は画面の右側の腕、wave は画面の左側の腕
    pub rest_elbow: P, pub show_elbow: P, pub show_wrist: P, pub wave_elbow: P, pub wave_wrist: P,
    /// 腕の部品が写す範囲 [x, y, 幅, 高さ]
    pub arm_box: [f32; 4],
    /// 前髪と後ろ髪の部品が写す範囲
    pub upper_box: [f32; 4], pub back_hair_box: [f32; 4],
    /// 頭の上に浮く輪の形の飾り(冠など)の範囲 [左, 上, 右, 下]。前髪の絵の中にあるもの
    #[serde(default)]
    pub ring: Option<[f32; 4]>,
    /// 映す範囲の上端と下端
    pub camera: Camera,
}
pub fn who() -> &'static Character {
    static C: OnceLock<Character> = OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("../../assets/character.json")).unwrap_or_else(|e| crate::die(format!("assets/character.json が正しくありません: {e}"))))
}
/// a から b への向き(長さ1)と距離
pub fn way(a: P, b: P) -> (f32, f32, f32) { let (x, y) = (b.0 - a.0, b.1 - a.1); let l = x.hypot(y); (x / l, y / l, l) }
