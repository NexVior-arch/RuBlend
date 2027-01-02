//! Tulang, skinning, dan interpolasi keyframe yang halus. Dipakai renderer dan UI.
use std::collections::HashMap;

pub type V = [f32; 3];
/// (frame, transform, kurva menuju keyframe berikutnya = indeks CURVES)
pub type Key = (u32, [f32; 9], u8);
pub const CURVES: [&str; 8] = ["smooth", "linear", "step", "ease_in", "ease_out", "anticipate", "overshoot", "bounce"];

/// "12:angka" atau "12@2:angka|". Format lama tetap terbaca.
pub fn parse_keys(text: &str) -> Vec<Key> {
    let mut keys: Vec<Key> = text.split('|').filter_map(|k| {
        let (head, values) = k.split_once(':')?;
        let (frame, curve) = head.split_once('@').unwrap_or((head, "0"));
        let v: Vec<f32> = values.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        Some((frame.parse().ok()?, v.try_into().ok()?, curve.parse().ok()?))
    }).collect();
    keys.sort_by_key(|k| k.0);
    keys
}

/// Kurva kubik monoton: melambat di ujung, tidak pernah melewati nilai keyframe.
pub fn sample(keys: &[Key], frame: f32) -> Option<[f32; 9]> {
    let (first, last) = (keys.first()?, keys.last()?);
    if frame <= first.0 as f32 {
        return Some(first.1);
    }
    if frame >= last.0 as f32 {
        return Some(last.1);
    }
    let i = keys.iter().rposition(|k| k.0 as f32 <= frame)?;
    let (a, b) = (keys[i], keys[i + 1]);
    let span = (b.0 - a.0).max(1) as f32;
    let t = (frame - a.0 as f32) / span;
    let (t2, t3) = (t * t, t * t * t);
    if a.2 != 0 {
        let t = match a.2 { 1 => t, 2 => 0.0, 3 => t2, 4 => t * (2.0 - t),
            // mundur dulu baru maju
            5 => t * t * (2.7 * t - 1.7),
            // lewat sedikit lalu kembali
            6 => 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2),
            7 => {
                let (u, base) = match t { x if x < 0.364 => (x, 0.0), x if x < 0.727 => (x - 0.545, 0.75), x if x < 0.909 => (x - 0.818, 0.9375), x => (x - 0.955, 0.984) };
                7.5625 * u * u + base
            }
            _ => t };
        return Some(std::array::from_fn(|c| a.1[c] + (b.1[c] - a.1[c]) * t));
    }
    Some(std::array::from_fn(|c| {
        let slope = |x: &Key, y: &Key| (y.1[c] - x.1[c]) / (y.0.saturating_sub(x.0)).max(1) as f32;
        // kemiringan di satu keyframe: nol di ujung atau di titik balik
        let tangent = |n: usize| {
            if n == 0 || n + 1 >= keys.len() {
                return 0.0;
            }
            let (l, r) = (slope(&keys[n - 1], &keys[n]), slope(&keys[n], &keys[n + 1]));
            if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
        };
        (2.0 * t3 - 3.0 * t2 + 1.0) * a.1[c] + (t3 - 2.0 * t2 + t) * span * tangent(i) + (-2.0 * t3 + 3.0 * t2) * b.1[c] + (t3 - t2) * span * tangent(i + 1)
    }))
}

#[derive(Clone)]
pub struct Bone {
    pub name: String,
    pub parent: String,
    /// posisi diam (belum dipose)
    pub head: V,
    pub tail: V,
    /// geser, rotasi (derajat), skala
    pub pose: [f32; 9],
}

impl Bone {
    /// Data kolom ke-11: "induk|x y z|x y z".
    pub fn parse(name: &str, data: &str, pose: [f32; 9]) -> Option<Bone> {
        let mut x = data.split('|');
        let parent = x.next()?.to_string();
        let mut point = || -> Option<V> {
            let n: Vec<f32> = x.next()?.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            n.try_into().ok()
        };
        Some(Bone { name: name.to_string(), parent, head: point()?, tail: point()?, pose })
    }
}

/// Transform affine: 3 kolom basis dan geseran.
#[derive(Clone, Copy)]
pub struct Mat {
    x: V,
    y: V,
    z: V,
    t: V,
}

impl Mat {
    pub const ID: Mat = Mat { x: [1., 0., 0.], y: [0., 1., 0.], z: [0., 0., 1.], t: [0.; 3] };

    pub fn dir(&self, p: V) -> V {
        std::array::from_fn(|k| self.x[k] * p[0] + self.y[k] * p[1] + self.z[k] * p[2])
    }

    pub fn point(&self, p: V) -> V {
        let d = self.dir(p);
        std::array::from_fn(|k| d[k] + self.t[k])
    }

    fn then(&self, local: &Mat) -> Mat {
        Mat { x: self.dir(local.x), y: self.dir(local.y), z: self.dir(local.z), t: self.point(local.t) }
    }
}

fn rotate(p: V, r: &[f32]) -> V {
    let [mut x, mut y, mut z] = p;
    let (s, c) = r[0].to_radians().sin_cos();
    (y, z) = (y * c - z * s, y * s + z * c);
    let (s, c) = r[1].to_radians().sin_cos();
    (x, z) = (x * c + z * s, -x * s + z * c);
    let (s, c) = r[2].to_radians().sin_cos();
    (x, y) = (x * c - y * s, x * s + y * c);
    [x, y, z]
}

/// Berputar dan berskala di pangkal tulang, lalu digeser.
fn local(b: &Bone) -> Mat {
    let axis = |k: usize| {
        let mut unit = [0.0; 3];
        unit[k] = b.pose[6 + k];
        rotate(unit, &b.pose[3..6])
    };
    let mut m = Mat { x: axis(0), y: axis(1), z: axis(2), t: [0.; 3] };
    let moved = m.dir(b.head);
    m.t = std::array::from_fn(|k| b.head[k] + b.pose[k] - moved[k]);
    m
}

/// Matriks dunia tiap tulang (induk dihitung dulu; lingkaran induk diputus).
pub fn matrices(bones: &[Bone]) -> Vec<Mat> {
    let by_name: HashMap<&str, usize> = bones.iter().enumerate().map(|(i, b)| (b.name.as_str(), i)).collect();
    let mut done: Vec<Option<Mat>> = vec![None; bones.len()];
    for start in 0..bones.len() {
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(i) = at.filter(|&i| done[i].is_none() && !chain.contains(&i)) {
            chain.push(i);
            at = by_name.get(bones[i].parent.as_str()).copied();
        }
        for &i in chain.iter().rev() {
            let parent = by_name.get(bones[i].parent.as_str()).and_then(|&p| done[p]).unwrap_or(Mat::ID);
            done[i] = Some(parent.then(&local(&bones[i])));
        }
    }
    done.into_iter().map(|m| m.unwrap_or(Mat::ID)).collect()
}

pub fn distance(p: V, b: &Bone) -> f32 {
    let d: V = std::array::from_fn(|k| b.tail[k] - b.head[k]);
    let q: V = std::array::from_fn(|k| p[k] - b.head[k]);
    let len: f32 = d.iter().map(|x| x * x).sum::<f32>().max(1e-6);
    let t = ((0..3).map(|k| q[k] * d[k]).sum::<f32>() / len).clamp(0.0, 1.0);
    (0..3).map(|k| (q[k] - d[k] * t).powi(2)).sum::<f32>().sqrt()
}

/// Geser titik dunia mengikuti ikatan: "b:nama" (kaku) atau "s:nama,nama" (kulit; kosong = semua tulang).
pub fn deform(binding: &str, bones: &[Bone], mats: &[Mat], p: V) -> V {
    if let Some(name) = binding.strip_prefix("b:") {
        return bones.iter().position(|b| b.name == name).map_or(p, |i| mats[i].point(p));
    }
    let Some(list) = binding.strip_prefix("s:") else { return p };
    // 4 tulang terdekat, bobot 1/jarak^4
    let mut near = [(f32::MAX, 0usize); 4];
    for (i, b) in bones.iter().enumerate() {
        if !list.is_empty() && !list.split(',').any(|n| n == b.name) {
            continue;
        }
        let d = distance(p, b);
        if d < near[3].0 {
            near[3] = (d, i);
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
    }
    let (mut out, mut total) = ([0.0; 3], 0.0);
    for &(d, i) in near.iter().filter(|x| x.0 < f32::MAX) {
        let w = 1.0 / d.max(0.02).powi(4);
        let q = mats[i].point(p);
        (0..3).for_each(|k| out[k] += q[k] * w);
        total += w;
    }
    if total > 0.0 { out.map(|x| x / total) } else { p }
}

/// Kerangka manusia (tinggi = height, telapak di y=0): (nama, induk, pangkal, ujung).
pub fn humanoid(height: f32) -> Vec<(String, String, V, V)> {
    let mut out = Vec::new();
    let mut add = |n: &str, p: &str, a: V, b: V| out.push((n.to_string(), p.to_string(), a.map(|x| x * height), b.map(|x| x * height)));
    add("pinggul", "", [0., 0.50, 0.], [0., 0.58, 0.]);
    add("perut", "pinggul", [0., 0.58, 0.], [0., 0.68, 0.]);
    add("dada", "perut", [0., 0.68, 0.], [0., 0.80, 0.]);
    add("leher", "dada", [0., 0.80, 0.], [0., 0.85, 0.]);
    add("kepala", "leher", [0., 0.85, 0.], [0., 1.0, 0.]);
    for (side, s) in [("kiri", 1.0f32), ("kanan", -1.0)] {
        let n = |part: &str| format!("{part}_{side}");
        add(&n("lengan_atas"), "dada", [0.13 * s, 0.78, 0.], [0.17 * s, 0.62, 0.]);
        add(&n("lengan_bawah"), &n("lengan_atas"), [0.17 * s, 0.62, 0.], [0.19 * s, 0.48, 0.]);
        add(&n("tangan"), &n("lengan_bawah"), [0.19 * s, 0.48, 0.], [0.20 * s, 0.41, 0.]);
        add(&n("paha"), "pinggul", [0.07 * s, 0.50, 0.], [0.07 * s, 0.27, 0.]);
        add(&n("betis"), &n("paha"), [0.07 * s, 0.27, 0.], [0.07 * s, 0.04, 0.]);
        add(&n("kaki"), &n("betis"), [0.07 * s, 0.04, 0.], [0.07 * s, 0.0, 0.08]);
    }
    out
}

/// 5 jari x 3 ruas di tiap tangan humanoid(height). Nama: jari_telunjuk1_kiri, dst.
pub fn fingers(height: f32) -> Vec<(String, String, V, V)> {
    let mut out = Vec::new();
    for (side, s) in [("kiri", 1.0f32), ("kanan", -1.0)] {
        for (n, finger) in ["jempol", "telunjuk", "tengah", "manis", "kelingking"].iter().enumerate() {
            let x = (0.20 + 0.012 * (2.0 - n as f32)) * s;
            let mut parent = format!("tangan_{side}");
            for joint in 0..3 {
                let y = 0.41 - 0.018 * joint as f32;
                let name = format!("jari_{finger}{}_{side}", joint + 1);
                out.push((name.clone(), parent, [x * height, y * height, 0.], [x * height, (y - 0.018) * height, 0.]));
                parent = name;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bone(name: &str, parent: &str, head: V, tail: V) -> Bone {
        Bone { name: name.into(), parent: parent.into(), head, tail, pose: [0., 0., 0., 0., 0., 0., 1., 1., 1.] }
    }

    #[test]
    fn children_follow_parents() {
        let mut bones = vec![bone("b", "a", [1., 0., 0.], [2., 0., 0.]), bone("a", "", [0.; 3], [1., 0., 0.])];
        bones[1].pose[5] = 90.0;
        let p = deform("b:b", &bones, &matrices(&bones), [2., 0., 0.]);
        assert!((p[0]).abs() < 1e-4 && (p[1] - 2.0).abs() < 1e-4, "{p:?}");
        bones[1].parent = "b".into(); // lingkaran tidak boleh macet
        matrices(&bones);
    }

    #[test]
    fn curve_is_smooth_and_hits_keys() {
        let k = |f: u32, x: f32| (f, [x, 0., 0., 0., 0., 0., 1., 1., 1.], 0);
        let keys = [k(1, 0.0), k(11, 10.0), k(21, 0.0)];
        let at = |f: f32| sample(&keys, f).unwrap()[0];
        assert_eq!(at(11.0), 10.0);
        assert!(at(2.0) < 0.5, "awal harus pelan");
        for i in 0..200 {
            assert!((0.0..=10.001).contains(&at(1.0 + i as f32 * 0.1)));
        }
    }
}

#[cfg(test)]
mod curve_extra_tests {
    #[test]
    fn new_curves_start_and_end_correctly() {
        for c in 5..8u8 {
            let keys = [(0u32, [0.0f32; 9], c), (100, [1.0; 9], 0)];
            assert!(super::sample(&keys, 0.0).unwrap()[0].abs() < 0.01);
            assert!((super::sample(&keys, 99.99).unwrap()[0] - 1.0).abs() < 0.05, "{c}");
        }
    }
}
