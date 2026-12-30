//! Material siap pakai dan tekstur prosedural 256x256 (tanpa sambungan), tanpa file gambar.

pub const TEXTURES: [&str; 12] = ["brick", "wood", "marble", "stone", "concrete", "grass", "sand", "metal", "rust", "fabric", "tiles", "checker"];

type Preset = (&'static str, u32, f32, f32, &'static str);

/// Warna polos (tanpa tekstur). Material bertekstur foto ada di photos.rs.
const PLAIN: [Preset; 6] = [
    ("Gold", 0xf2c14e, 0.2, 1.0, ""),
    ("Chrome", 0xdfe4ea, 0.05, 1.0, ""),
    ("Copper", 0xd07a4f, 0.3, 1.0, ""),
    ("Red plastic", 0xd8342c, 0.25, 0.0, ""),
    ("Blue plastic", 0x2f66d0, 0.25, 0.0, ""),
    ("Rubber", 0x2a2b2e, 1.0, 0.0, ""),
];

/// (nama, warna RGB, roughness, metallic, tekstur)
pub fn presets() -> Vec<Preset> {
    PHOTOS.iter().map(|p| (p.0, 0xffffff, p.2, p.3, p.1)).chain(PLAIN).collect()
}

fn photo(id: &str) -> Option<Vec<[u8; 3]>> {
    let data = PHOTOS.iter().find(|p| p.1 == id)?.4;
    let mut decoder = jpeg_decoder::Decoder::new(data);
    let px = decoder.decode().ok()?;
    let info = decoder.info()?;
    let n = px.len() / (N * N);
    if (info.width as usize, info.height as usize) != (N, N) || !(n == 1 || n == 3) {
        return None;
    }
    Some(px.chunks(n).map(|c| if n == 1 { [c[0]; 3] } else { [c[0], c[1], c[2]] }).collect())
}

/// Pratinjau 64x64 untuk daftar material.
pub fn thumb(id: &str) -> Option<Vec<u8>> {
    let px = rgb(id)?;
    let small: Vec<[u8; 3]> = (0..64 * 64).map(|i| px[(i / 64) * 4 * N + (i % 64) * 4]).collect();
    Some(bmp_of(&small, 64))
}

use crate::photos::PHOTOS;

const N: usize = 256;

pub const PATTERNS: [&str; 6] = ["noise", "stripes", "checker", "bricks", "dots", "waves"];

/// Tekstur racikan disimpan utuh di id: "p-pola-rrggbb-rrggbb-skala", jadi ikut di file project.
fn custom(id: &str) -> Option<(&str, u32, u32, u32)> {
    let mut p = id.strip_prefix("p-")?.split('-');
    let pattern = p.next().filter(|x| PATTERNS.contains(x))?;
    let mut color = || p.next().filter(|c| c.len() == 6).and_then(|c| u32::from_str_radix(c, 16).ok());
    let (a, b) = (color()?, color()?);
    let scale: u32 = p.next()?.parse().ok().filter(|s| (1..=32).contains(s))?;
    p.next().is_none().then_some((pattern, a, b, scale))
}

fn custom_pixel((pattern, a, b, s): (&str, u32, u32, u32), u: f32, v: f32) -> [u8; 3] {
    let n = s as f32;
    let odd = |x: f32| (x.floor() as i32).rem_euclid(2) as f32;
    let t = match pattern {
        "noise" => (fbm(u, v, s as i32) - 0.5) * 2.5 + 0.5,
        "stripes" => odd(u * n * 2.0),
        "checker" => (odd(u * n * 2.0) - odd(v * n * 2.0)).abs(),
        "bricks" => {
            let y = v * n * 2.0;
            let x = u * n + odd(y) * 0.5;
            if y.fract() < 0.1 || x.fract() < 0.05 { 1.0 } else { 0.0 }
        }
        "dots" => {
            let (x, y) = ((u * n).fract() - 0.5, (v * n).fract() - 0.5);
            if x * x + y * y < 0.09 { 1.0 } else { 0.0 }
        }
        _ => ((u * n + fbm(u, v, 4) * 1.5) * std::f32::consts::TAU).sin() * 0.5 + 0.5,
    };
    mix(a, b, t)
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Value noise yang berulang setiap `p` sel.
fn noise(u: f32, v: f32, p: i32) -> f32 {
    let (x, y) = (u * p as f32, v * p as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b) = (x - i as f32, y - j as f32);
    a = a * a * (3.0 - 2.0 * a);
    b = b * b * (3.0 - 2.0 * b);
    let h = |dx: i32, dy: i32| hash((i + dx).rem_euclid(p), (j + dy).rem_euclid(p) + p * 57);
    let top = h(0, 0) + (h(1, 0) - h(0, 0)) * a;
    let bottom = h(0, 1) + (h(1, 1) - h(0, 1)) * a;
    top + (bottom - top) * b
}

fn fbm(u: f32, v: f32, p: i32) -> f32 {
    (0..4).map(|o| noise(u, v, p << o) * 0.5f32.powi(o + 1)).sum::<f32>() / 0.9375
}

fn mix(a: u32, b: u32, t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [16, 8, 0].map(|s| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t) as u8
    })
}

fn pixel(id: &str, x: usize, y: usize) -> [u8; 3] {
    let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
    let grain = hash(x as i32, y as i32);
    match id {
        "brick" => {
            let row = y / 32;
            let bx = (x + (row % 2) * 32) % 256;
            if y % 32 < 3 || bx % 64 < 3 {
                mix(0xb9b2a6, 0xd6d0c4, fbm(u, v, 32))
            } else {
                let tone = hash((bx / 64) as i32, row as i32);
                let base = mix(0x8c3626, 0xb8603f, tone);
                let dark = 0.78 + 0.3 * fbm(u, v, 16) + 0.08 * grain;
                base.map(|c| (c as f32 * dark).min(255.0) as u8)
            }
        }
        "wood" => {
            let plank = x / 64;
            let wave = fbm(u, v, 4) * 3.0 + hash(plank as i32, 7) * 5.0;
            let ring = (((u * 14.0 + wave) * std::f32::consts::TAU).sin() * 0.5 + 0.5).powi(2);
            let c = mix(0xb4813f, 0x6f4522, ring * 0.7 + noise(u, v, 64) * 0.3);
            if x % 64 < 2 { c.map(|c| c / 2) } else { c }
        }
        "marble" => {
            let t = ((u * 2.0 + v + fbm(u, v, 4) * 2.5) * std::f32::consts::TAU).sin().abs();
            mix(0x6d7078, 0xeeece8, t.powf(0.25))
        }
        "stone" => mix(0x4e5054, 0xaaa79f, (fbm(u, v, 8) - 0.5) * 2.2 + 0.5 + (grain - 0.5) * 0.2),
        "concrete" => mix(0x8d8d8a, 0xb6b5b0, fbm(u, v, 8) + (grain - 0.5) * 0.5),
        "grass" => mix(0x24501f, 0x79ad3c, (fbm(u, v, 16) - 0.5) * 1.8 + 0.5 + (grain - 0.5) * 0.6),
        "sand" => mix(0xc3a265, 0xead9a6, fbm(u, v, 4) * 0.6 + grain * 0.4),
        "metal" => mix(0x8b9096, 0xd5d9de, noise(0.0, v, 128) * 0.6 + fbm(u, v, 4) * 0.4),
        "rust" => {
            let t = (fbm(u, v, 6) - 0.45) * 5.0;
            mix(0x6f747a, mixu(0x6b2d14, 0xc0662a, noise(u, v, 32)), t + (grain - 0.5) * 0.4)
        }
        "fabric" => {
            let weave = if (x / 4 + y / 4) % 2 == 0 { (x % 4) as f32 } else { (y % 4) as f32 };
            mix(0x27406e, 0x5a7cb8, weave / 4.0 + (grain - 0.5) * 0.3)
        }
        "tiles" => {
            if x % 64 < 3 || y % 64 < 3 {
                mix(0x77787a, 0x8a8b8e, grain)
            } else {
                mix(0xd8e2e4, 0xf4f7f7, hash((x / 64) as i32, (y / 64) as i32) * 0.5 + fbm(u, v, 8) * 0.5)
            }
        }
        _ => {
            if (x / 32 + y / 32) % 2 == 0 { [224; 3] } else { [80; 3] }
        }
    }
}

fn mixu(a: u32, b: u32, t: f32) -> u32 {
    let c = mix(a, b, t);
    u32::from_be_bytes([0, c[0], c[1], c[2]])
}

/// Piksel RGB 256x256, baris atas dulu.
pub fn rgb(id: &str) -> Option<Vec<[u8; 3]>> {
    if id.starts_with("acg-") {
        return photo(id);
    }
    let made = custom(id);
    if made.is_none() && !TEXTURES.contains(&id) {
        return None;
    }
    let mut out = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            out.push(match made {
                Some(m) => custom_pixel(m, x as f32 / N as f32, y as f32 / N as f32),
                None => pixel(id, x, y),
            });
        }
    }
    Some(out)
}

/// File BMP 24-bit; bisa dibaca WebView dan BitmapFactory.
pub fn bmp(id: &str) -> Option<Vec<u8>> {
    Some(bmp_of(&rgb(id)?, N))
}

fn bmp_of(px: &[[u8; 3]], side: usize) -> Vec<u8> {
    let size = 54 + px.len() * 3;
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BM");
    for v in [size as u32, 0, 54, 40, side as u32, side as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&[1, 0, 24, 0]);
    out.resize(54, 0);
    for row in px.chunks(side).rev() {
        for &[r, g, b] in row {
            out.extend_from_slice(&[b, g, r]);
        }
    }
    out
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}
