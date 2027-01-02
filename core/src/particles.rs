//! Partikel: dihitung dari nomor frame (hasil selalu sama), digambar sebagai bulatan lembut.

pub const PRESETS: [&str; 9] = ["fountain", "fire", "smoke", "rain", "snow", "explosion", "sparks", "studio", "trail"];

pub struct Dot {
    pub pos: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
    pub alpha: f32,
    /// true = menambah terang (api, percikan)
    pub add: bool,
    /// tinggi dibanding lebar (hujan memanjang)
    pub stretch: f32,
}

/// Warna material emitter (selain abu-abu bawaan) mengganti rona partikel, terangnya tetap.
pub fn tint(color: [f32; 3], material: u32) -> [f32; 3] {
    if material & 0xff_ffff == 0xb8b8b8 {
        return color;
    }
    let bright = color[0].max(color[1]).max(color[2]) / 255.0;
    [16, 8, 0].map(|s| ((material >> s) & 255) as f32 * bright)
}

/// v: transform emitter. Scale x = sebaran, y = tinggi, z = ukuran.
/// spec: "preset" atau "preset:jumlah,kecepatan,mulai,selesai" (selesai 0 = terus). keys: gerak emitter, untuk trail.
pub fn dots(spec: &str, v: &[f32; 9], frame: f32, keys: &[crate::rig::Key]) -> Vec<Dot> {
    let (preset, params) = spec.split_once(':').unwrap_or((spec, ""));
    let mut p = params.split(',').map(|x| x.parse::<f32>().ok());
    let mut next = |fallback: f32| p.next().flatten().unwrap_or(fallback);
    let (amount, speed, start, end) = (next(1.0).clamp(0.05, 4.0), next(1.0).clamp(0.05, 8.0), next(0.0), next(0.0));
    let fade = next(0.0);
    if frame < start || (end > 0.0 && frame > end) {
        return Vec::new();
    }
    let real_frame = frame;
    // memudar masuk setelah start dan keluar sebelum end
    let mut visible = 1.0f32;
    if fade > 0.0 {
        visible = ((frame - start) / fade).clamp(0.0, 1.0);
        if end > 0.0 {
            visible = visible.min(((end - frame) / fade).clamp(0.0, 1.0));
        }
    }
    let frame = (frame - start) * speed;
    let (count, life) = match preset {
        "fire" => (260, 28.0),
        "smoke" => (140, 72.0),
        "rain" => (350, 20.0),
        "snow" => (300, 110.0),
        "explosion" => (320, 48.0),
        "sparks" => (160, 30.0),
        "studio" => (40, 48.0),
        "trail" => (90, 10.0),
        _ => (300, 40.0),
    };
    let (spread, height, size) = (v[6].abs(), v[7].abs(), v[8].abs());
    let mut out: Vec<Dot> = (0..(count as f32 * amount) as u32).map(|n: u32| {
        let rnd = |salt: u32| {
            let mut x = n.wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA6B);
            x = (x ^ (x >> 16)).wrapping_mul(0x7FEB_352D);
            (x ^ (x >> 15)) as f32 / u32::MAX as f32
        };
        // ledakan: semua lahir bersamaan; lainnya bergiliran
        let t = if preset == "explosion" { frame % life } else { (frame + rnd(1) * life) % life } / life;
        let (sin, cos) = (rnd(2) * std::f32::consts::TAU).sin_cos();
        let r = rnd(3).sqrt();
        let wobble = (t * 9.0 + rnd(4) * 6.0).sin();
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0));
        let ring = |dist: f32, y: f32| [cos * dist, y, sin * dist];
        let (local, radius, color, alpha, add, stretch) = match preset {
            "fire" => (ring(r * spread * 0.5 * (1.0 - t * 0.8) + wobble * 0.06 * t, t * height * 1.8), 0.22 * (1.0 - t * 0.7),
                mix(mix([255., 235., 150.], [255., 120., 20.], t * 2.0), [150., 20., 5.], t * 2.0 - 1.0), 0.28 * (1.0 - t), true, 1.3),
            "smoke" => (ring(r * spread * (0.2 + t) + wobble * 0.15, t * height * 3.0), 0.15 + t * 0.55,
                mix([70., 70., 75.], [170., 170., 178.], t), 0.4 * (t * 6.0).min(1.0) * (1.0 - t), false, 1.0),
            "rain" => (ring(r * spread * 4.0, height * 4.0 * (1.0 - t)), 0.02, [170., 200., 235.], 0.65, false, 9.0),
            "snow" => (ring(r * spread * 4.0 + wobble * 0.2, height * 3.5 * (1.0 - t)), 0.035 + rnd(5) * 0.03, [245., 248., 255.], 0.9, false, 1.0),
            "explosion" => {
                let up = rnd(6) * 2.0 - 1.0;
                let flat = (1.0 - up * up).sqrt();
                let d = (1.0 - (1.0 - t).powi(3)) * (0.4 + rnd(7)) * spread * 2.0;
                ([cos * flat * d, up * d * height - t * t * 1.5, sin * flat * d], 0.28 * (1.0 - t * 0.6),
                    mix(mix([255., 240., 190.], [255., 110., 20.], t * 3.0), [60., 50., 50.], t * 2.0 - 0.6), 1.0 - t, t < 0.45, 1.0)
            }
            "sparks" => (ring(t * spread * 2.5 * (0.3 + rnd(5)), height * (5.0 * t * (0.4 + rnd(6)) - 5.0 * t * t)), 0.025,
                mix([255., 250., 200.], [255., 90., 0.], t), 1.0 - t * t, true, 2.5),
            // ekor: tiap titik berada di posisi emitter beberapa frame lalu
            "trail" => {
                let age = n as f32 / (90.0 * amount) * life * speed;
                let past = crate::rig::sample(keys, real_frame - age).unwrap_or(*v);
                let k = 1.0 - age / (life * speed);
                ([past[0] - v[0], past[1] - v[1], past[2] - v[2]], 0.18 * k, [255., 230., 170.], 0.5 * k, true, 1.0)
            }
            "studio" => (ring(r * spread + t * 0.3 * spread, t * height * 2.0), 0.35 * (0.5 + t), [255.; 3], 1.0 - t, true, 1.0),
            _ => (ring(t * spread * (0.6 + rnd(5) * 0.6), height * 5.0 * t * (1.0 - t * 0.9) * (0.8 + rnd(6) * 0.3)), 0.04,
                mix([225., 245., 255.], [90., 160., 230.], t), 0.85 - 0.5 * t, false, 1.6),
        };
        let mut local = local;
        if matches!(preset, "fire" | "smoke") {
            // turbulensi: makin tinggi makin berkelok
            local[0] += (local[1] * 4.0 - frame * 0.22 + rnd(8)).sin() * 0.16 * t * spread;
            local[2] += (local[1] * 3.1 - frame * 0.17 + rnd(9)).cos() * 0.16 * t * spread;
        }
        // ikut rotasi (x, y, z) dan posisi emitter
        let mut p = local;
        for (axis, (a, b)) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate().filter(|_| preset != "trail") {
            let (s, c) = v[3 + axis].to_radians().sin_cos();
            let (x, y) = (p[a], p[b]);
            p[a] = x * c - y * s;
            p[b] = x * s + y * c;
        }
        // tabrakan dengan lantai y = 0: pantul dan teredam
        let mut y = p[1] + v[1];
        if y < 0.0 && v[1] >= 0.0 {
            y = if matches!(preset, "sparks" | "fountain" | "explosion") { -y * 0.4 } else { 0.0 };
        }
        Dot { pos: [p[0] + v[0], y, p[2] + v[2]], radius: radius * size, color, alpha: alpha.clamp(0.0, 1.0) * visible, add, stretch }
    }).collect();
    if preset == "explosion" {
        let t = (frame % life) / life;
        let flat = |pos: [f32; 3], radius: f32, color: [f32; 3], alpha: f32| Dot { pos, radius: radius * size, color, alpha: alpha * visible, add: true, stretch: 1.0 };
        if t < 0.18 {
            out.push(flat([v[0], v[1], v[2]], spread * (0.6 + t * 6.0), [255., 235., 190.], 1.0 - t / 0.18));
        }
        if t < 0.45 {
            let reach = spread * 3.5 * (1.0 - (1.0 - t / 0.45).powi(3));
            out.extend((0..90).map(|n| {
                let (sin, cos) = (n as f32 / 90.0 * std::f32::consts::TAU).sin_cos();
                flat([v[0] + cos * reach, v[1].max(0.08), v[2] + sin * reach], 0.14, [255., 200., 130.], 0.8 * (1.0 - t / 0.45))
            }));
        }
    }
    out
}

/// Pengali alpha agar gumpalan berserat dan tepinya sobek, bukan bulatan mulus.
pub fn wisp(x: f32, y: f32, seed: f32) -> f32 {
    let a = (x * 3.1 + seed + (y * 2.3 + seed * 1.7).sin() * 1.6).sin();
    let b = (y * 4.3 - seed * 2.1 + (x * 3.7 - seed).sin() * 1.4).sin();
    let c = ((x + y) * 7.0 + seed * 3.3).sin();
    (0.75 + 0.45 * a * b + 0.2 * c).clamp(0.0, 1.0)
}

/// Warna (r, g, b, a) sprite di titik (x, y) dalam -1..1: dari kanvas Studio Efek bila ada.
pub fn texel(sprite: Option<&[u8]>, x: f32, y: f32) -> [f32; 4] {
    let Some(px) = sprite else {
        let fall = (1.0 - x * x - y * y).max(0.0);
        return [1.0, 1.0, 1.0, (fall * 1.6).min(1.0)];
    };
    let (sw, sh) = if px.len() == SMALL * SMALL * 4 { (SMALL, SMALL) } else { (crate::studio::W, crate::studio::H) };
    let at = |v: f32, n: usize| (((v + 1.0) * 0.5 * n as f32) as usize).min(n - 1);
    let i = (at(y, sh) * sw + at(x, sw)) * 4;
    [0, 1, 2, 3].map(|k| px[i + k] as f32 / 255.0)
}

const SMALL: usize = 32;

/// Salinan kanvas 32x32 sebagai teks, disimpan di objek emitter (ikut tersimpan di project).
pub fn keep_sprite() -> String {
    let full = studio_sprite();
    let (w, h) = (crate::studio::W, crate::studio::H);
    (0..SMALL * SMALL * 4).map(|n| {
        let (x, y, c) = (n / 4 % SMALL, n / 4 / SMALL, n % 4);
        format!("{:02x}", full[((y * h / SMALL) * w + x * w / SMALL) * 4 + c])
    }).collect()
}

pub fn read_sprite(text: &str) -> Option<Vec<u8>> {
    (text.len() == SMALL * SMALL * 8).then(|| (0..text.len() / 2).map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect())
}

/// Kanvas Studio Efek saat ini.
pub fn studio_sprite() -> Vec<u8> {
    crate::app::studio().render(usize::MAX).to_vec()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_preset_renders_and_moves() {
        for preset in super::PRESETS.iter().filter(|p| !matches!(**p, "studio" | "trail")) {
            let mut s = crate::scene::Scene::new();
            let i = s.add(11).unwrap();
            s.set_preset(i, preset).unwrap();
            let shot = |f| crate::render::png(&s.save(), f, 20.0, 15.0, 9.0, 160, 90);
            assert_ne!(shot(2), shot(14), "{preset}");
        }
    }
}

#[cfg(test)]
mod vfx_tests {
    #[test]
    fn fire_lights_scene_and_cinema_grades() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        let shot = |s: &crate::scene::Scene| crate::render::png(&s.save(), 3, 30.0, 25.0, 9.0, 160, 90);
        let plain = shot(&s);
        crate::render::FX.with(|f| f.set(crate::render::Fx::cinema()));
        assert_ne!(plain, shot(&s));
        crate::render::FX.with(|f| f.set(Default::default()));
        let i = s.add(11).unwrap();
        s.set_preset(i, "fire").unwrap();
        assert_ne!(plain, shot(&s));
    }
}
