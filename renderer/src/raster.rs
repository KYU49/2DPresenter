//! CPU だけの描画。パーツを格子状のメッシュで変形し、乗算済みアルファで重ねる。
use rayon::prelude::*;

struct Level { w: usize, h: usize, px: Vec<[u8; 4]> }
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
        let mut levels = vec![Level { w: cw, h: ch, px }];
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
    Level { w, h, px }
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
        if a[3] | b[3] | c[3] | d[3] == 0 { return [0.; 4]; }
        let (fu, fv) = (u - iu as f32, v - iv as f32);
        let (wa, wb, wc, wd) = ((1. - fu) * (1. - fv), fu * (1. - fv), (1. - fu) * fv, fu * fv);
        std::array::from_fn(|k| a[k] as f32 * wa + b[k] as f32 * wb + c[k] as f32 * wc + d[k] as f32 * wd)
    }
}
#[inline(always)]
pub fn over(b: [f32; 4], f: [f32; 4], k: f32) -> [f32; 4] { let t = 1. - f[3] * k / 255.; std::array::from_fn(|i| f[i] * k + b[i] * t) }

type Shader<'a> = Box<dyn Fn(f32, f32, usize, f32, f32, &mut [[f32; 3]]) + Sync + 'a>;
/// 変形済みのパーツ1枚。verts は [画面x, 画面y, 絵のx, 絵のy]
pub struct Draw<'a> { nx: usize, ny: usize, verts: Vec<[f32; 4]>, shade: Shader<'a> }

impl<'a> Draw<'a> {
    pub fn new<M, S>(b: [f32; 4], nx: usize, ny: usize, map: M, opacity: f32, sample: S) -> Draw<'a>
    where M: Fn(f32, f32) -> (f32, f32), S: Fn(f32, f32) -> [f32; 4] + Sync + 'a {
        let mut verts = Vec::with_capacity((nx + 1) * (ny + 1));
        for j in 0..=ny { for i in 0..=nx {
            let (x, y) = (b[0] + (b[2] - b[0]) * i as f32 / nx as f32, b[1] + (b[3] - b[1]) * j as f32 / ny as f32);
            let (sx, sy) = map(x, y); verts.push([sx, sy, x, y]);
        } }
        Draw { nx, ny, verts, shade: Box::new(move |mut u, mut v, n, du, dv, out| {
            for p in &mut out[..n] {
                let c = sample(u, v);
                if c[3] > 0. { let t = 1. - c[3] * opacity / 255.; for k in 0..3 { p[k] = c[k] * opacity + p[k] * t; } }
                u += du; v += dv;
            }
        }) }
    }
    fn band(&self, w: usize, y0: usize, y1: usize, out: &mut [[f32; 3]]) {
        let s = self.nx + 1;
        for j in 0..self.ny { for i in 0..self.nx {
            let q = [j * s + i, j * s + i + 1, (j + 1) * s + i, (j + 1) * s + i + 1].map(|k| self.verts[k]);
            self.tri([q[0], q[1], q[2]], w, y0, y1, out); self.tri([q[1], q[3], q[2]], w, y0, y1, out);
        } }
    }
    fn tri(&self, t: [[f32; 4]; 3], w: usize, y0: usize, y1: usize, out: &mut [[f32; 3]]) {
        let [a, b, c] = t;
        let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if det.abs() < 1e-6 { return; }
        let g = |k: usize| { let (p, q) = (b[k] - a[k], c[k] - a[k]);
            ((p * (c[1] - a[1]) - q * (b[1] - a[1])) / det, (q * (b[0] - a[0]) - p * (c[0] - a[0])) / det) };
        let ((ux, uy), (vx, vy)) = (g(2), g(3));
        let lo = a[1].min(b[1]).min(c[1]); let hi = a[1].max(b[1]).max(c[1]);
        let r0 = ((lo - 0.5).ceil().max(y0 as f32)) as usize; let r1 = (hi - 0.5).ceil().min(y1 as f32).max(0.) as usize;
        for y in r0..r1 {
            let yc = y as f32 + 0.5; let (mut l, mut r) = (f32::MAX, f32::MIN);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let (p, q) = if (p[1], p[0]) <= (q[1], q[0]) { (p, q) } else { (q, p) }; // 隣の三角形と同じ計算にして隙間を防ぐ
                if p[1] <= yc && yc < q[1] { let x = p[0] + (q[0] - p[0]) * ((yc - p[1]) / (q[1] - p[1])); l = l.min(x); r = r.max(x); }
            }
            if l >= r { continue; }
            let x0 = (l - 0.5).ceil().max(0.) as usize; let x1 = (r - 0.5).ceil().min(w as f32).max(0.) as usize;
            if x0 >= x1 { continue; }
            let (dx, dy) = (x0 as f32 + 0.5 - a[0], yc - a[1]);
            (self.shade)(a[2] + ux * dx + uy * dy, a[3] + vx * dx + vy * dy, x1 - x0, ux, vx, &mut out[(y - y0) * w + x0..]);
        }
    }
}
/// 背景 base の上に draws を順に重ねる(横長の帯に分けて並列に描く)
pub fn render(base: &[[f32; 3]], w: usize, draws: &[Draw], out: &mut [[f32; 3]]) {
    const B: usize = 24;
    out.par_chunks_mut(w * B).enumerate().for_each(|(i, o)| {
        o.copy_from_slice(&base[i * w * B..][..o.len()]);
        let (y0, y1) = (i * B, i * B + o.len() / w);
        for d in draws { d.band(w, y0, y1, o); }
    });
}
