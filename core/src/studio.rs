//! Studio Efek: gambar berlapis yang disimpan sebagai daftar tahap (satu baris per tahap).
//! UI dan MCP hanya menambah baris; gambar selalu dihitung ulang dari situ.

pub const W: usize = 960;
pub const H: usize = 540;
pub const LAYERS: usize = 8;
const MAX_OPS: usize = 2000;
pub const BLENDS: [&str; 5] = ["normal", "add", "screen", "multiply", "overlay"];

pub const HELP: &str = "Kanvas 960x540, titik (0,0) kiri atas. Layer 0 paling bawah sampai 7. Satu tahap = satu baris:
layer L blend opacity            (blend: normal add screen multiply overlay; opacity 0..1)
fill L warna alpha
gradient L warna1 warna2 x0,y0 x1,y1
rect L warna alpha x y w h
circle L warna alpha cx cy r lembut(0..1)
stroke L warna ukuran alpha lembut x,y x,y ...   (garis atau coretan kuas)
erase L ukuran x,y x,y ...
lightning L warna x0,y0 x1,y1 tebal seed
particles L warna cx cy radius jumlah ukuran seed
smoke L warna cx cy radius alpha seed
blur L radius(1..40)
glow L radius kekuatan(0..3)
noise L jumlah(0..1) seed
Warna: RRGGBB. Efek menyala paling bagus di layer dengan blend add.";

type Px = [f32; 4];

#[derive(Clone)]
struct Layer {
    px: Vec<Px>,
    blend: usize,
    opacity: f32,
}

#[derive(Default)]
pub struct Doc {
    pub ops: Vec<String>,
    redo: Vec<String>,
    path: Option<std::path::PathBuf>,
    layers: Vec<Layer>,
    applied: usize,
    /// tahap yang sudah tergambar, untuk tahu apakah cache masih berlaku
    history: Vec<String>,
    /// naik setiap isi berubah, supaya layar tahu harus menggambar ulang
    pub version: u64,
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

enum Op {
    Layer(usize, usize, f32),
    Fill([f32; 3], f32),
    Gradient([f32; 3], [f32; 3], [f32; 2], [f32; 2]),
    Rect([f32; 3], f32, [f32; 4]),
    Circle([f32; 3], f32, [f32; 2], f32, f32),
    Stroke([f32; 3], f32, f32, f32, Vec<[f32; 2]>),
    Erase(f32, Vec<[f32; 2]>),
    Lightning([f32; 3], [f32; 2], [f32; 2], f32, u32),
    Particles([f32; 3], [f32; 2], f32, usize, f32, u32),
    Smoke([f32; 3], [f32; 2], f32, f32, u32),
    Blur(usize),
    Glow(usize, f32),
    Noise(f32, u32),
}

fn parse(line: &str) -> Result<(usize, Op), String> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let bad = |what: &str| format!("tahap salah ({what}): {line}");
    let num = |i: usize| -> Result<f32, String> { w.get(i).and_then(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite() && x.abs() <= 10_000.0).ok_or_else(|| bad("angka")) };
    let color = |i: usize| -> Result<[f32; 3], String> {
        let h = w.get(i).map(|x| x.trim_start_matches('#')).filter(|h| h.len() == 6).ok_or_else(|| bad("warna"))?;
        let n = u32::from_str_radix(h, 16).map_err(|_| bad("warna"))?;
        Ok([16, 8, 0].map(|s| ((n >> s) & 255) as f32 / 255.0))
    };
    let point = |s: &str| -> Result<[f32; 2], String> {
        let (x, y) = s.split_once(',').ok_or_else(|| bad("titik x,y"))?;
        let f = |v: &str| v.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() <= 10_000.0).ok_or_else(|| bad("titik x,y"));
        Ok([f(x)?, f(y)?])
    };
    let at = |i: usize| point(w.get(i).ok_or_else(|| bad("titik"))?);
    let list = |from: usize| -> Result<Vec<[f32; 2]>, String> {
        let p: Vec<[f32; 2]> = w.iter().skip(from).map(|s| point(s)).collect::<Result<_, _>>()?;
        if p.is_empty() || p.len() > 500 { Err(bad("1 sampai 500 titik")) } else { Ok(p) }
    };
    let layer = w.get(1).and_then(|x| x.parse::<usize>().ok()).filter(|&l| l < LAYERS).ok_or_else(|| bad("layer 0..7"))?;
    let op = match w.first().copied().unwrap_or("") {
        "layer" => Op::Layer(layer, BLENDS.iter().position(|b| Some(b) == w.get(2)).ok_or_else(|| bad("blend"))?, num(3)?.clamp(0.0, 1.0)),
        "fill" => Op::Fill(color(2)?, num(3)?),
        "gradient" => Op::Gradient(color(2)?, color(3)?, at(4)?, at(5)?),
        "rect" => Op::Rect(color(2)?, num(3)?, [num(4)?, num(5)?, num(6)?, num(7)?]),
        "circle" => Op::Circle(color(2)?, num(3)?, [num(4)?, num(5)?], num(6)?.clamp(0.5, 2000.0), num(7)?.clamp(0.0, 1.0)),
        "stroke" => Op::Stroke(color(2)?, num(3)?.clamp(0.5, 400.0), num(4)?, num(5)?.clamp(0.0, 1.0), list(6)?),
        "erase" => Op::Erase(num(2)?.clamp(0.5, 400.0), list(3)?),
        "lightning" => Op::Lightning(color(2)?, at(3)?, at(4)?, num(5)?.clamp(0.5, 60.0), num(6)? as u32),
        "particles" => Op::Particles(color(2)?, [num(3)?, num(4)?], num(5)?.clamp(1.0, 1500.0), num(6)?.clamp(1.0, 800.0) as usize, num(7)?.clamp(0.5, 40.0), num(8)? as u32),
        "smoke" => Op::Smoke(color(2)?, [num(3)?, num(4)?], num(5)?.clamp(4.0, 600.0), num(6)?, num(7)? as u32),
        "blur" => Op::Blur(num(2)?.clamp(1.0, 40.0) as usize),
        "glow" => Op::Glow(num(2)?.clamp(1.0, 40.0) as usize, num(3)?.clamp(0.0, 3.0)),
        "noise" => Op::Noise(num(2)?.clamp(0.0, 1.0), num(3)? as u32),
        _ => return Err(bad("perintah tidak dikenal")),
    };
    Ok((layer, op))
}

/// Cat warna di atas piksel dengan cakupan a.
fn paint(p: &mut Px, c: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    let out = a + p[3] * (1.0 - a);
    if out > 0.0 {
        (0..3).for_each(|k| p[k] = (c[k] * a + p[k] * p[3] * (1.0 - a)) / out);
    }
    p[3] = out;
}

/// Cakupan garis tebal (kapsul); tumpang tindih diambil yang terbesar.
fn capsule(mask: &mut [f32], a: [f32; 2], b: [f32; 2], radius: f32, soft: f32) {
    let r = radius.max(0.5);
    let x0 = (a[0].min(b[0]) - r - 1.0).clamp(0.0, W as f32) as usize;
    let x1 = (a[0].max(b[0]) + r + 1.0).clamp(0.0, W as f32) as usize;
    let y0 = (a[1].min(b[1]) - r - 1.0).clamp(0.0, H as f32) as usize;
    let y1 = (a[1].max(b[1]) + r + 1.0).clamp(0.0, H as f32) as usize;
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
    let edge = (r * soft).max(1.0);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
            let t = ((p[0] * d[0] + p[1] * d[1]) / len).clamp(0.0, 1.0);
            let dist = ((p[0] - d[0] * t).powi(2) + (p[1] - d[1] * t).powi(2)).sqrt();
            let cover = ((r - dist) / edge).clamp(0.0, 1.0);
            let m = &mut mask[y * W + x];
            *m = m.max(cover);
        }
    }
}

fn polyline(mask: &mut [f32], points: &[[f32; 2]], radius: f32, soft: f32) {
    if points.len() == 1 {
        capsule(mask, points[0], points[0], radius, soft);
    }
    points.windows(2).for_each(|s| capsule(mask, s[0], s[1], radius, soft));
}

fn bolt(mask: &mut [f32], a: [f32; 2], b: [f32; 2], width: f32, rng: &mut Rng, depth: u8) {
    let mut points = vec![a, b];
    let mut jitter = ((b[0] - a[0]).hypot(b[1] - a[1])) * 0.18;
    for _ in 0..6 {
        let mut next = vec![points[0]];
        for s in points.windows(2) {
            next.push([(s[0][0] + s[1][0]) / 2.0 + (rng.next() - 0.5) * jitter, (s[0][1] + s[1][1]) / 2.0 + (rng.next() - 0.5) * jitter]);
            next.push(s[1]);
        }
        points = next;
        jitter *= 0.55;
    }
    polyline(mask, &points, width / 2.0, 0.6);
    if depth > 0 {
        for _ in 0..3 {
            let from = points[(rng.next() * (points.len() - 1) as f32) as usize];
            let to = [from[0] + (b[0] - a[0]) * 0.3 + (rng.next() - 0.5) * 140.0, from[1] + (b[1] - a[1]) * 0.3 + (rng.next() - 0.5) * 140.0];
            bolt(mask, from, to, width * 0.5, rng, depth - 1);
        }
    }
}

/// Box blur 3 lintasan (mendekati gaussian), pada warna yang sudah dikali alpha.
fn blurred(src: &[Px], radius: usize) -> Vec<Px> {
    let mut a: Vec<Px> = src.iter().map(|p| [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]).collect();
    let mut b = a.clone();
    let pass = |from: &[Px], to: &mut [Px], count: usize, len: usize, step: usize, line: usize| {
        for n in 0..count {
            let start = n * line;
            let mut sum = [0.0f32; 4];
            for i in 0..=radius.min(len - 1) {
                (0..4).for_each(|k| sum[k] += from[start + i * step][k]);
            }
            for i in 0..len {
                let size = (2 * radius + 1) as f32;
                (0..4).for_each(|k| to[start + i * step][k] = sum[k] / size);
                if i + radius + 1 < len {
                    (0..4).for_each(|k| sum[k] += from[start + (i + radius + 1) * step][k]);
                }
                if i >= radius {
                    (0..4).for_each(|k| sum[k] -= from[start + (i - radius) * step][k]);
                }
            }
        }
    };
    for _ in 0..3 {
        pass(&a, &mut b, H, W, 1, W);
        pass(&b, &mut a, W, H, W, 1);
    }
    a.iter().map(|p| if p[3] > 1e-5 { [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3].min(1.0)] } else { [0.0; 4] }).collect()
}

fn apply(layers: &mut [Layer], layer: usize, op: Op) {
    if let Op::Layer(l, blend, opacity) = op {
        layers[l].blend = blend;
        layers[l].opacity = opacity;
        return;
    }
    let px = &mut layers[layer].px;
    let masked = |px: &mut [Px], mask: &[f32], c: [f32; 3], alpha: f32| px.iter_mut().zip(mask).filter(|(_, m)| **m > 0.0).for_each(|(p, m)| paint(p, c, m * alpha));
    let mut mask = vec![0.0f32; W * H];
    match op {
        Op::Layer(..) => {}
        Op::Fill(c, a) => px.iter_mut().for_each(|p| paint(p, c, a)),
        Op::Gradient(c1, c2, a, b) => {
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).max(1e-3);
            for (i, p) in px.iter_mut().enumerate() {
                let t = (((i % W) as f32 - a[0]) * d[0] + ((i / W) as f32 - a[1]) * d[1]) / len;
                let t = t.clamp(0.0, 1.0);
                paint(p, std::array::from_fn(|k| c1[k] + (c2[k] - c1[k]) * t), 1.0);
            }
        }
        Op::Rect(c, a, r) => {
            for y in (r[1].max(0.0) as usize)..((r[1] + r[3]).clamp(0.0, H as f32) as usize) {
                for x in (r[0].max(0.0) as usize)..((r[0] + r[2]).clamp(0.0, W as f32) as usize) {
                    paint(&mut px[y * W + x], c, a);
                }
            }
        }
        Op::Circle(c, a, center, r, soft) => {
            capsule(&mut mask, center, center, r, soft);
            masked(px, &mask, c, a);
        }
        Op::Stroke(c, size, a, soft, points) => {
            polyline(&mut mask, &points, size / 2.0, soft);
            masked(px, &mask, c, a);
        }
        Op::Erase(size, points) => {
            polyline(&mut mask, &points, size / 2.0, 0.3);
            px.iter_mut().zip(&mask).for_each(|(p, m)| p[3] *= 1.0 - m);
        }
        Op::Lightning(c, a, b, width, seed) => {
            bolt(&mut mask, a, b, width, &mut Rng(seed.wrapping_mul(2_654_435_761) | 1), 1);
            masked(px, &mask, c, 1.0);
        }
        Op::Particles(c, center, radius, count, size, seed) => {
            let mut rng = Rng(seed.wrapping_mul(2_654_435_761) | 1);
            for _ in 0..count {
                let (angle, d) = (rng.next() * std::f32::consts::TAU, rng.next().powf(0.7) * radius);
                let p = [center[0] + angle.cos() * d, center[1] + angle.sin() * d];
                let s = size * (0.3 + rng.next() * 0.9) * (1.0 - d / radius * 0.6);
                // sedikit memanjang menjauhi pusat, seperti percikan
                let tail = [p[0] + angle.cos() * s * 2.0 * rng.next(), p[1] + angle.sin() * s * 2.0 * rng.next()];
                capsule(&mut mask, p, tail, s / 2.0, 0.7);
            }
            masked(px, &mask, c, 1.0);
        }
        Op::Smoke(c, center, radius, alpha, seed) => {
            let mut rng = Rng(seed.wrapping_mul(2_654_435_761) | 1);
            for _ in 0..40 {
                let (angle, d) = (rng.next() * std::f32::consts::TAU, rng.next() * radius * 0.7);
                let p = [center[0] + angle.cos() * d, center[1] + angle.sin() * d * 0.7];
                mask.iter_mut().for_each(|m| *m = 0.0);
                capsule(&mut mask, p, p, radius * (0.2 + rng.next() * 0.3), 1.0);
                masked(px, &mask, c, alpha * 0.25);
            }
        }
        Op::Blur(r) => *px = blurred(px, r),
        Op::Glow(r, strength) => {
            let halo = blurred(px, r);
            for (p, h) in px.iter_mut().zip(halo) {
                let a = (h[3] * strength).min(1.0);
                let out = (p[3] + a * (1.0 - p[3])).min(1.0);
                if out > 0.0 {
                    (0..3).for_each(|k| p[k] = ((p[k] * p[3] + h[k] * a) / out).min(1.0));
                }
                p[3] = out;
            }
        }
        Op::Noise(amount, seed) => {
            let mut rng = Rng(seed.wrapping_mul(2_654_435_761) | 1);
            for p in px.iter_mut() {
                let n = (rng.next() - 0.5) * amount;
                (0..3).for_each(|k| p[k] = (p[k] + n).clamp(0.0, 1.0));
            }
        }
    }
}

impl Doc {
    pub fn open(&mut self, path: &str) {
        let lines = std::fs::read_to_string(path).unwrap_or_default();
        self.ops = lines.lines().filter(|l| parse(l).is_ok()).map(String::from).take(MAX_OPS).collect();
        self.path = Some(path.into());
        self.redo.clear();
        self.layers.clear();
        self.version += 1;
    }

    fn stale(&self) -> bool {
        self.history.len() > self.ops.len() || self.history.iter().zip(&self.ops).any(|(a, b)| a != b)
    }

    fn changed(&mut self) -> Result<(), String> {
        self.version += 1;
        match &self.path {
            Some(p) => std::fs::write(p, self.ops.join("\n")).map_err(|e| format!("gagal simpan: {e}")),
            None => Ok(()),
        }
    }

    /// Tambah beberapa tahap sekaligus; satu baris salah membatalkan semuanya.
    pub fn add(&mut self, text: &str) -> Result<usize, String> {
        let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        for l in &lines {
            parse(l)?;
        }
        if lines.is_empty() || self.ops.len() + lines.len() > MAX_OPS {
            return Err(format!("1 sampai {MAX_OPS} tahap"));
        }
        self.ops.extend(lines.iter().map(|l| l.to_string()));
        self.redo.clear();
        self.changed()?;
        Ok(self.ops.len())
    }

    pub fn undo(&mut self) -> Result<(), String> {
        let Some(line) = self.ops.pop() else { return Err("belum ada tahap".into()) };
        self.redo.push(line);
        self.changed()
    }

    pub fn redo(&mut self) -> Result<(), String> {
        let Some(line) = self.redo.pop() else { return Err("tidak ada yang diulang".into()) };
        self.ops.push(line);
        self.changed()
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.ops.clear();
        self.redo.clear();
        self.changed()
    }

    /// Gambar setelah `steps` tahap pertama, RGBA lurus W x H.
    pub fn render(&mut self, steps: usize) -> Vec<u8> {
        let steps = steps.min(self.ops.len());
        if self.layers.is_empty() || self.applied > steps || self.stale() {
            self.layers = vec![Layer { px: vec![[0.0; 4]; W * H], blend: 0, opacity: 1.0 }; LAYERS];
            self.applied = 0;
            self.history.clear();
        }
        while self.applied < steps {
            let line = &self.ops[self.applied];
            if let Ok((layer, op)) = parse(line) {
                apply(&mut self.layers, layer, op);
            }
            self.history.push(line.clone());
            self.applied += 1;
        }
        let mut out = vec![[0.0f32; 4]; W * H];
        for layer in &self.layers {
            for (o, p) in out.iter_mut().zip(&layer.px) {
                let a = p[3] * layer.opacity;
                if a <= 0.0 {
                    continue;
                }
                let base = o[3];
                let mixed: [f32; 3] = std::array::from_fn(|k| {
                    let (b, s) = (o[k], p[k]);
                    let m = match layer.blend {
                        1 => (b + s).min(1.0),
                        2 => 1.0 - (1.0 - b) * (1.0 - s),
                        3 => b * s,
                        4 => if b < 0.5 { 2.0 * b * s } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - s) },
                        _ => s,
                    };
                    s + (m - s) * base
                });
                paint(o, mixed, a);
            }
        }
        out.iter().flat_map(|p| p.map(|v| (v * 255.0 + 0.5) as u8)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(img: &[u8], x: usize, y: usize) -> &[u8] {
        &img[(y * W + x) * 4..][..4]
    }

    #[test]
    fn steps_layers_and_effects() {
        let mut d = Doc::default();
        d.add("fill 0 000000 1\ncircle 1 ff0000 1 480 270 50 0").unwrap();
        assert_eq!(at(&d.render(9), 480, 270), [255, 0, 0, 255]);
        assert_eq!(at(&d.render(1), 480, 270), [0, 0, 0, 255]);
        d.add("layer 1 add 1\nstroke 1 00ff00 20 1 0 400,270 560,270\nglow 1 10 1\nblur 1 3\nnoise 1 0.2 4\nlightning 2 ffffff 0,0 900,500 4 7\nparticles 2 ffcc00 200 200 90 50 6 3\nsmoke 3 888888 700 300 80 0.8 2\nerase 2 30 0,0 100,100\ngradient 4 ff0000 0000ff 0,0 960,0\nrect 5 ffffff 0.5 10 10 40 40\nlayer 4 multiply 0.3").unwrap();
        let all = d.render(99);
        assert_eq!(all.len(), W * H * 4);
        assert_ne!(all, d.render(2));
        d.undo().unwrap();
        assert_ne!(all, d.render(99));
        d.redo().unwrap();
        assert_eq!(all, d.render(99));
        let before = d.ops.len();
        assert!(d.add("fill 0 000000 1\nfill 99 000000 1").is_err());
        assert!(d.add("circle 0 zz 1 1 1 1 1").is_err());
        assert_eq!(d.ops.len(), before);
    }
}
