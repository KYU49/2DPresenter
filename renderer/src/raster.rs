//! CPU だけの描画。パーツを格子状のメッシュで変形し、乗算済みアルファで重ねる。
use rayon::prelude::*;

/// 1画素。4つ目は計算をまとめて行うための余り
pub type Px = [f32; 4];
/// used は、8画素四方ごとに絵があるかどうか
struct Level { w: usize, h: usize, px: Vec<[u8; 4]>, used: Vec<bool> }
impl Level { fn new(w: usize, h: usize, px: Vec<[u8; 4]>) -> Level {
    let bw = w.div_ceil(8); let mut used = vec![false; bw * h.div_ceil(8)];
    for (i, p) in px.iter().enumerate() { if p[3] > 0 { used[i / w / 8 * bw + i % w / 8] = true; } }
    Level { w, h, px, used }
} }
/// 元の絵の座標(1536x2556)に置かれた画像。縮小用に半分ずつの版も持つ。
pub struct Tex { x: f32, y: f32, sx: f32, sy: f32, levels: Vec<Level>, rows: Vec<Option<(f32, f32)>>, pub bbox: [f32; 4] }

impl Tex {
    /// 座標系の範囲 rect=[x,y,w,h] に対応する PNG を読む
    pub fn load(bytes: &[u8], rect: [f32; 4]) -> Tex {
        let mut r = png::Decoder::new(bytes).read_info().expect("PNG");
        let mut buf = vec![0; r.output_buffer_size()];
        let i = r.next_frame(&mut buf).expect("PNG");
        assert!(i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight);
        let (w, h) = (i.width as usize, i.height as usize);
        // 透明な余白を切り落とす
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h { for x in 0..w { if buf[(y * w + x) * 4 + 3] > 0 { x0 = x0.min(x); x1 = x1.max(x + 1); y0 = y0.min(y); y1 = y1.max(y + 1); } } }
        // 1px の透明な縁を付けて、端のにじみを防ぐ
        let (cw, ch) = (x1 - x0 + 2, y1 - y0 + 2);
        let mut px = vec![[0u8; 4]; cw * ch];
        for y in y0..y1 { for x in x0..x1 {
            let s = &buf[(y * w + x) * 4..][..4]; let a = s[3] as u32;
            let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            px[(y - y0 + 1) * cw + x - x0 + 1] = [m(s[0]), m(s[1]), m(s[2]), s[3]];
        } }
        let (sx, sy) = (w as f32 / rect[2], h as f32 / rect[3]);
        let (x, y) = (rect[0] + (x0 as f32 - 1.) / sx, rect[1] + (y0 as f32 - 1.) / sy);
        let bbox = [x, y, x + cw as f32 / sx, y + ch as f32 / sy];
        let rows = px.chunks_exact(cw).map(|r| Some((x + r.iter().position(|p| p[3] > 127)? as f32 / sx, x + (r.iter().rposition(|p| p[3] > 127)? + 1) as f32 / sx))).collect();
        let mut levels = vec![Level::new(cw, ch, px)];
        while levels.len() < 4 { let n = half(levels.last().unwrap()); levels.push(n); }
        Tex { x, y, sx, sy, levels, rows, bbox }
    }
    /// 高さ y の行で、絵のある範囲の左端と右端
    pub fn edges(&self, y: f32) -> Option<(f32, f32)> {
        let v = (y - self.y) * self.sy; if v < 0. { None } else { *self.rows.get(v as usize)? }
    }
    /// 画面上の拡大率に合った版を選ぶ
    pub fn view(&self, scale: f32) -> View<'_> {
        let l = ((self.sx / scale).log2() + 0.35).floor().clamp(0., 3.) as usize;
        let k = 1. / (1 << l) as f32;
        View { l: &self.levels[l], x: self.x, y: self.y, sx: self.sx * k, sy: self.sy * k }
    }
}
fn half(a: &Level) -> Level {
    let (w, h) = (a.w.div_ceil(2), a.h.div_ceil(2));
    let at = |x: usize, y: usize| if x < a.w && y < a.h { a.px[y * a.w + x] } else { [0; 4] };
    let px = (0..w * h).map(|i| { let (x, y) = (i % w * 2, i / w * 2);
        let q = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
        std::array::from_fn(|c| ((q.iter().map(|p| p[c] as u32).sum::<u32>() + 2) / 4) as u8) }).collect();
    Level::new(w, h, px)
}
#[derive(Clone, Copy)]
pub struct View<'a> { l: &'a Level, x: f32, y: f32, sx: f32, sy: f32 }
impl View<'_> {
    #[inline(always)]
    pub fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let (u, v) = ((x - self.x) * self.sx - 0.5, (y - self.y) * self.sy - 0.5);
        if u < 0. || v < 0. { return [0.; 4]; }
        let (iu, iv) = (u as usize, v as usize);
        if iu + 1 >= self.l.w || iv + 1 >= self.l.h { return [0.; 4]; }
        let i = iv * self.l.w + iu;
        let (a, b, c, d) = (self.l.px[i], self.l.px[i + 1], self.l.px[i + self.l.w], self.l.px[i + self.l.w + 1]);
        if (u32::from_le_bytes(a) | u32::from_le_bytes(b) | u32::from_le_bytes(c) | u32::from_le_bytes(d)) >> 24 == 0 { return [0.; 4]; }
        let (fu, fv) = (u - iu as f32, v - iv as f32);
        let (wa, wb, wc, wd) = ((1. - fu) * (1. - fv), fu * (1. - fv), (1. - fu) * fv, fu * fv);
        simd::mix4([a, b, c, d], [wa, wb, wc, wd])
    }
    /// 絵の座標の範囲 [左, 上, 右, 下] に、透明でない所があるか
    fn used(&self, b: [f32; 4]) -> bool {
        let at = |v: f32, o: f32, s: f32, n: usize, d: f32| (((v - o) * s + d).max(0.) as usize).min(n - 1) / 8; let l = self.l;
        let (x0, x1, y0, y1) = (at(b[0], self.x, self.sx, l.w, -3.), at(b[2], self.x, self.sx, l.w, 3.), at(b[1], self.y, self.sy, l.h, -3.), at(b[3], self.y, self.sy, l.h, 3.));
        (y0..=y1).any(|y| l.used[y * l.w.div_ceil(8)..][x0..=x1].iter().any(|&u| u))
    }
}
#[inline(always)]
pub fn over(b: [f32; 4], f: [f32; 4], k: f32) -> [f32; 4] { let t = 1. - f[3] * k / 255.; std::array::from_fn(|i| f[i] * k + b[i] * t) }

#[cfg(target_arch = "x86_64")]
mod simd {
    use super::Px; use std::arch::x86_64::*;
    // SSE2 は x86_64 なら必ず使える
    #[inline(always)]
    pub fn mix4(p: [[u8; 4]; 4], w: [f32; 4]) -> Px { unsafe {
        let z = _mm_setzero_si128();
        let f = |i: usize| { let v = _mm_cvtsi32_si128(i32::from_le_bytes(p[i])); _mm_mul_ps(_mm_cvtepi32_ps(_mm_unpacklo_epi16(_mm_unpacklo_epi8(v, z), z)), _mm_set1_ps(w[i])) };
        std::mem::transmute(_mm_add_ps(_mm_add_ps(_mm_add_ps(f(0), f(1)), f(2)), f(3)))
    } }
    /// p に c を重ねる
    #[inline(always)]
    pub fn blend(p: &mut Px, c: Px, opacity: f32) { unsafe {
        let t = _mm_set1_ps(1. - c[3] * opacity / 255.); let c = _mm_mul_ps(std::mem::transmute::<Px, __m128>(c), _mm_set1_ps(opacity));
        _mm_storeu_ps(p.as_mut_ptr(), _mm_add_ps(c, _mm_mul_ps(_mm_loadu_ps(p.as_ptr()), t)));
    } }
    #[inline(always)]
    pub fn bytes(p: &Px) -> [u8; 4] { unsafe {
        let v = _mm_cvttps_epi32(_mm_add_ps(_mm_loadu_ps(p.as_ptr()), _mm_set1_ps(0.5))); let v = _mm_packs_epi32(v, v); _mm_cvtsi128_si32(_mm_packus_epi16(v, v)).to_le_bytes()
    } }
}
#[cfg(not(target_arch = "x86_64"))]
mod simd {
    use super::Px;
    pub fn mix4(p: [[u8; 4]; 4], w: [f32; 4]) -> Px { std::array::from_fn(|k| p[0][k] as f32 * w[0] + p[1][k] as f32 * w[1] + p[2][k] as f32 * w[2] + p[3][k] as f32 * w[3]) }
    pub fn blend(p: &mut Px, c: Px, opacity: f32) { let t = 1. - c[3] * opacity / 255.; for k in 0..4 { p[k] = c[k] * opacity + p[k] * t; } }
    pub fn bytes(p: &Px) -> [u8; 4] { p.map(|v| (v + 0.5) as u8) }
}

type Shader<'a> = Box<dyn Fn(f32, f32, usize, f32, f32, &mut [Px]) + Sync + 'a>;
/// 画面上の三角形。頂点は [画面x, 画面y]、at は最初の頂点の絵の座標、step は画面を右・下へ1進むときの絵の座標の変化
struct Tri { p: [[f32; 2]; 3], at: [f32; 2], step: [f32; 4], rows: (usize, usize), cols: (usize, usize) }
/// 変形済みのパーツ1枚。lines は格子の横1列ごとの、三角形の範囲と画面の行の範囲
pub struct Draw<'a> { tris: Vec<Tri>, lines: Vec<(usize, usize, usize, usize)>, shade: Shader<'a> }

impl<'a> Draw<'a> {
    /// 範囲 b の絵を格子に分け、map で動かして描く。格子のうち、live が偽の所は透明なので省く
    fn build<M, S, L>(b: [f32; 4], nx: usize, ny: usize, map: M, opacity: f32, sample: S, live: L) -> Draw<'a>
    where M: Fn(f32, f32) -> (f32, f32), S: Fn(f32, f32) -> [f32; 4] + Sync + 'a, L: Fn([f32; 4]) -> bool {
        let at = |i: usize, j: usize| (b[0] + (b[2] - b[0]) * i as f32 / nx as f32, b[1] + (b[3] - b[1]) * j as f32 / ny as f32);
        let mut verts: Vec<Option<[f32; 4]>> = vec![None; (nx + 1) * (ny + 1)]; let (mut tris, mut lines) = (vec![], vec![]);
        for j in 0..ny { let from = tris.len(); let (mut top, mut end) = (usize::MAX, 0);
            for i in 0..nx {
                let ((x0, y0), (x1, y1)) = (at(i, j), at(i + 1, j + 1)); if !live([x0, y0, x1, y1]) { continue; }
                let q = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| *verts[j * (nx + 1) + i].get_or_insert_with(|| { let (x, y) = at(i, j); let (sx, sy) = map(x, y); [sx, sy, x, y] }));
                for t in [[q[0], q[1], q[2]], [q[1], q[3], q[2]]] { if let Some(t) = Tri::new(t) { top = top.min(t.rows.0); end = end.max(t.rows.1); tris.push(t); } }
            }
            if tris.len() > from { lines.push((from, tris.len(), top, end)); }
        }
        Draw { tris, lines, shade: Box::new(move |mut u, mut v, n, du, dv, out| {
            for p in &mut out[..n] {
                let c = sample(u, v);
                if c[3] > 0. { simd::blend(p, c, opacity); }
                u += du; v += dv;
            }
        }) }
    }
    /// 色を式で決めて描く
    pub fn new<M, S>(b: [f32; 4], nx: usize, ny: usize, map: M, opacity: f32, sample: S) -> Draw<'a>
    where M: Fn(f32, f32) -> (f32, f32), S: Fn(f32, f32) -> [f32; 4] + Sync + 'a { Draw::build(b, nx, ny, map, opacity, sample, |_| true) }
    /// 絵 v を描く。tint で画素ごとに手を加えられるが、透明な所は透明のままにする
    pub fn image<M, S>(v: View<'a>, b: [f32; 4], nx: usize, ny: usize, map: M, opacity: f32, tint: S) -> Draw<'a>
    where M: Fn(f32, f32) -> (f32, f32), S: Fn(f32, [f32; 4]) -> [f32; 4] + Sync + 'a { Draw::build(b, nx, ny, map, opacity, move |x, y| tint(x, v.at(x, y)), |r| v.used(r)) }

    /// 帯の中で、この絵が写る三角形
    fn within(&self, y0: usize, y1: usize) -> impl Iterator<Item = &Tri> {
        self.lines.iter().filter(move |l| l.2 < y1 && l.3 > y0).flat_map(|l| &self.tris[l.0..l.1]).filter(move |t| t.rows.0 < y1 && t.rows.1 > y0)
    }
}
impl Tri {
    fn new([a, b, c]: [[f32; 4]; 3]) -> Option<Tri> {
        let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if det.abs() < 1e-6 { return None; }
        let lo = a[1].min(b[1]).min(c[1]); let hi = a[1].max(b[1]).max(c[1]);
        let rows = ((lo - 0.5).ceil().max(0.) as usize, (hi - 0.5).ceil().max(0.) as usize); if rows.0 >= rows.1 { return None; }
        let cols = (a[0].min(b[0]).min(c[0]).max(0.) as usize, a[0].max(b[0]).max(c[0]).max(0.) as usize + 1);
        let g = |k: usize| { let (p, q) = (b[k] - a[k], c[k] - a[k]);
            ((p * (c[1] - a[1]) - q * (b[1] - a[1])) / det, (q * (b[0] - a[0]) - p * (c[0] - a[0])) / det) };
        let ((ux, uy), (vx, vy)) = (g(2), g(3));
        Some(Tri { p: [a, b, c].map(|p| [p[0], p[1]]), at: [a[2], a[3]], step: [ux, uy, vx, vy], rows, cols })
    }
    /// 行 y0..y1 のうち写る所を描く。out は (行 y0, 列 left) から始まる、幅 w の帯
    fn fill(&self, shade: &Shader, (left, w): (usize, usize), y0: usize, y1: usize, out: &mut [Px]) {
        let [a, b, c] = self.p; let [ux, uy, vx, vy] = self.step; let end = (left + w) as f32;
        let sides = [(a, b), (b, c), (c, a)].map(|(p, q)| if (p[1], p[0]) <= (q[1], q[0]) { (p, q) } else { (q, p) }); // 隣の三角形と同じ計算にして隙間を防ぐ
        for y in self.rows.0.max(y0)..self.rows.1.min(y1) {
            let yc = y as f32 + 0.5; let (mut l, mut r) = (f32::MAX, f32::MIN);
            for (p, q) in sides { if p[1] <= yc && yc < q[1] { let x = p[0] + (q[0] - p[0]) * ((yc - p[1]) / (q[1] - p[1])); l = l.min(x); r = r.max(x); } }
            if l >= r { continue; }
            let x0 = (l - 0.5).ceil().max(0.) as usize; let x1 = (r - 0.5).ceil().min(end).max(0.) as usize;
            if x0 >= x1 { continue; }
            let (dx, dy) = (x0 as f32 + 0.5 - a[0], yc - a[1]);
            shade(self.at[0] + ux * dx + uy * dy, self.at[1] + vx * dx + vy * dy, x1 - x0, ux, vx, &mut out[(y - y0) * w + x0 - left..]);
        }
    }
}
const B: usize = 24;
/// 背景 base の上に draws を順に重ねる(横長の帯に分けて並列に描く)
pub fn render(base: &[Px], w: usize, draws: &[Draw], out: &mut [Px]) {
    out.par_chunks_mut(w * B).enumerate().for_each(|(i, o)| {
        o.copy_from_slice(&base[i * w * B..][..o.len()]); let (y0, y1) = (i * B, i * B + o.len() / w);
        for d in draws { for t in d.within(y0, y1) { t.fill(&d.shade, (0, w), y0, y1, o); } }
    });
}
/// 1画素を赤・緑・青の3バイトに直す
pub fn pack(px: &[Px], out: &mut [u8]) { for (o, p) in out.chunks_exact_mut(3).zip(px) { o.copy_from_slice(&simd::bytes(p)[..3]); } }
/// render と同じ絵を、赤・緑・青の3バイトずつで out に書く。flat は base を pack したもので、絵の掛からない所はそのまま写す
pub fn compose(base: &[Px], flat: &[u8], w: usize, draws: &[Draw], out: &mut [u8]) {
    out.par_chunks_mut(w * B * 3).enumerate().for_each_init(Vec::new, |buf: &mut Vec<Px>, (i, o)| {
        let from = i * w * B; let (y0, y1) = (i * B, i * B + o.len() / w / 3); o.copy_from_slice(&flat[from * 3..][..o.len()]);
        let (l, r) = draws.iter().flat_map(|d| d.within(y0, y1)).fold((w, 0), |(l, r), t| (l.min(t.cols.0), r.max(t.cols.1.min(w)))); if l >= r { return; }
        let n = r - l; buf.clear(); for y in 0..y1 - y0 { buf.extend_from_slice(&base[from + y * w + l..][..n]); }
        for d in draws { for t in d.within(y0, y1) { t.fill(&d.shade, (l, n), y0, y1, buf); } }
        for y in 0..y1 - y0 { pack(&buf[y * n..][..n], &mut o[(y * w + l) * 3..][..n * 3]); }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn 部分だけの描画は全体の描画と同じ() {
        let (w, h) = (97, 61); let base: Vec<Px> = (0..w * h).map(|i| [(i % 251) as f32 + 0.3, (i % 83) as f32, 200.7, 0.]).collect();
        let px = (0..40 * 40).map(|i| if i % 40 < 20 { [0; 4] } else { [90, 40, 10, (i % 256) as u8] }).collect(); let l = Level::new(40, 40, px); let v = View { l: &l, x: 0., y: 0., sx: 1., sy: 1. };
        let map = |x: f32, y: f32| (x * 1.7 + y * 0.3 + 10., y * 1.2 + 3.); let b = [0., 0., 40., 40.];
        let a = [Draw::image(v, b, 9, 7, map, 0.8, |_, c| c)]; let z = [Draw::new(b, 9, 7, map, 0.8, |x, y| v.at(x, y))]; assert!(a[0].tris.len() < z[0].tris.len());
        let mut full = base.clone(); render(&base, w, &z, &mut full); let mut one = vec![0; w * h * 3]; pack(&full, &mut one);
        let (mut flat, mut two) = (vec![0; w * h * 3], vec![0; w * h * 3]); pack(&base, &mut flat); compose(&base, &flat, w, &a, &mut two); assert!(one == two && one != flat);
    }
}
