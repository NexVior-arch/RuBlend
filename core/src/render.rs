//! Renderer software: teks .m3d -> PNG (dengan tekstur) atau OBJ. Geometri sama dengan editor.
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

type V = [f32; 3];
type Face = Vec<V>;
const BG: u32 = 0x111216;

fn ring(n: usize, r: f32, y: f32) -> Vec<V> {
    (0..n).map(|i| {
        let t = i as f32 * TAU / n as f32;
        [t.cos() * r, y, t.sin() * r]
    }).collect()
}

fn strip(f: &mut Vec<Face>, a: &[V], b: &[V]) {
    for i in 0..a.len() {
        let j = (i + 1) % a.len();
        f.push(vec![a[i], b[i], b[j], a[j]]);
    }
}

fn mesh(kind: usize) -> Vec<Face> {
    let mut f = Vec::new();
    match kind {
        0 => {
            let c: [V; 8] = [[-1., -1., -1.], [1., -1., -1.], [1., 1., -1.], [-1., 1., -1.], [-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]];
            for q in [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [2, 3, 7, 6], [1, 2, 6, 5], [0, 4, 7, 3]] {
                f.push(q.iter().map(|&i| c[i]).collect());
            }
        }
        1 => {
            let rings: Vec<_> = (0..=8).map(|i| {
                let a = -PI / 2.0 + i as f32 * PI / 8.0;
                ring(16, a.cos(), a.sin())
            }).collect();
            rings.windows(2).for_each(|w| strip(&mut f, &w[0], &w[1]));
        }
        2 => {
            let (lo, hi) = (ring(20, 1.0, -1.0), ring(20, 1.0, 1.0));
            strip(&mut f, &lo, &hi);
            f.push(hi.iter().rev().copied().collect());
            f.push(lo);
        }
        3 => {
            let b = ring(20, 1.0, -1.0);
            for i in 0..20 {
                f.push(vec![b[i], [0., 1., 0.], b[(i + 1) % 20]]);
            }
            f.push(b);
        }
        4 => {
            let rings: Vec<_> = (0..=10).map(|k| {
                let b = k as f32 * TAU / 10.0;
                ring(20, 1.0 + 0.35 * b.cos(), 0.35 * b.sin())
            }).collect();
            rings.windows(2).for_each(|w| strip(&mut f, &w[0], &w[1]));
        }
        5 => f.push(vec![[-1., 0., -1.], [-1., 0., 1.], [1., 0., 1.], [1., 0., -1.]]),
        _ => {}
    }
    f
}

#[derive(Clone)]
struct Item {
    mesh: String,
    bind: String,
    /// (sisi lokal, sisi di dunia setelah array/mirror/tulang)
    placed: Vec<(Face, Face)>,
    rough: f32,
    smooth: bool,
    sprite: String,
    opacity: f32,
    glow: f32,
    track: String,
    shapes: String,
    metal: f32,
    kind: usize,
    name: String,
    color: u32,
    v: [f32; 9],
    tex: String,
    tile: f32,
}

fn floats(s: &str) -> Option<[f32; 9]> {
    let mut x = s.split(',');
    let mut v = [0.0; 9];
    for n in v.iter_mut() {
        *n = x.next()?.parse().ok()?;
    }
    Some(v)
}

/// frame <= 0 berarti transform dasar; selain itu keyframe diinterpolasi.
fn items(data: &str, frame: i64) -> Vec<Item> {
    // tulang dulu: objek yang diikat butuh posenya
    let bones: Vec<crate::rig::Bone> = data.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(';').collect();
        if f.first() != Some(&"9") {
            return None;
        }
        let mut pose = floats(f.get(5)?)?;
        if frame > 0 {
            pose = crate::rig::sample(&keys(f.get(6)?), frame as f32).unwrap_or(pose);
        }
        crate::rig::Bone::parse(f.get(1)?, f.get(10)?, pose)
    }).collect();
    let mats = crate::rig::matrices(&bones);
    let mut list: Vec<Item> = data.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 7 || f.get(7) == Some(&"1") {
            return None;
        }
        let mut v = floats(f[5])?;
        if frame > 0 {
            v = crate::rig::sample(&keys(f[6]), frame as f32).unwrap_or(v);
        }
        let extras: Vec<&str> = f.get(9).copied().unwrap_or("").split(',').collect();
        let item = Item {
            mesh: f.get(10).copied().unwrap_or("").to_string(),
            bind: f.get(11).copied().unwrap_or("").to_string(),
            placed: Vec::new(),
            shapes: f.get(12).copied().unwrap_or("").to_string(),
            track: f.get(6).copied().unwrap_or("").to_string(),
            sprite: f.get(13).copied().unwrap_or("").to_string(),
            // kolom 15: "frame:opacity,...|frame:emissive,..."
            opacity: material_key(f.get(14).copied().unwrap_or(""), 0, frame, 1.0),
            glow: material_key(f.get(14).copied().unwrap_or(""), 1, frame, 0.0),
            smooth: f.get(15) == Some(&"1"),
            rough: f[3].parse().unwrap_or(0.5),
            metal: f[4].parse().unwrap_or(0.0),
            kind: f[0].parse().ok()?,
            name: f[1].to_string(),
            color: f[2].parse::<i32>().ok()? as u32,
            v,
            tex: extras.first().copied().unwrap_or("").to_string(),
            tile: extras.get(1).and_then(|t| t.parse().ok()).unwrap_or(1.0),
        };
        Some(variants(item, &extras))
    }).flatten().collect();
    for it in &mut list {
        if it.kind == 11 {
            it.placed = Vec::new();
            continue;
        }
        let shapes = crate::shape::parse(&it.shapes);
        it.placed = faces_of(it)
            .into_iter()
            .map(|face| {
                let placed = face.iter().map(|&p| {
                    let w = world(crate::shape::apply(&shapes, frame as f32, p), &it.v);
                    if frame > 0 { crate::rig::deform(&it.bind, &bones, &mats, w) } else { w }
                }).collect();
                (face, placed)
            })
            .collect();
    }
    list
}

/// Array dan mirror, sama dengan editor lama.
fn variants(item: Item, extras: &[&str]) -> Vec<Item> {
    if matches!(item.kind, 6 | 7 | 10 | 11) {
        return vec![item];
    }
    let array = extras.get(3).and_then(|x| x.parse::<u32>().ok()).unwrap_or(1).clamp(1, 10);
    let gap = extras.get(4).and_then(|x| x.parse::<f32>().ok()).unwrap_or(2.5);
    let mirror = extras.get(5) == Some(&"1");
    let mut out = Vec::new();
    for i in 0..array {
        let mut a = item.clone();
        a.v[0] += i as f32 * gap;
        if mirror {
            let mut b = a.clone();
            b.v[0] = -b.v[0];
            b.v[4] = -b.v[4];
            b.v[5] = -b.v[5];
            out.push(b);
        }
        out.push(a);
    }
    out
}

/// Mesh impor: "x y z ...|a b c,d e f g".
fn custom(data: &str) -> Vec<Face> {
    let Some((coords, faces)) = data.split_once('|') else { return Vec::new() };
    let c: Vec<f32> = coords.split(' ').filter_map(|x| x.parse().ok()).collect();
    faces
        .split(',')
        .filter_map(|f| {
            f.split(' ')
                .map(|i| i.parse::<usize>().ok().and_then(|i| c.get(i * 3..i * 3 + 3)).map(|p| [p[0], p[1], p[2]]))
                .collect::<Option<Face>>()
        })
        .filter(|f| f.len() >= 3)
        .collect()
}

fn faces_of(it: &Item) -> Vec<Face> {
    if it.kind == 8 { custom(&it.mesh) } else { mesh(it.kind) }
}

fn keys(text: &str) -> Vec<crate::rig::Key> {
    crate::rig::parse_keys(text)
}

/// Opsi tambahan untuk screenshot MCP; default mati.
#[derive(Clone, Copy, Default)]
pub struct Fx { pub wireframe: bool, pub uv_checker: bool, pub ggx: bool, pub shadows: bool, pub dof: f32, pub sky: bool, pub glow: bool, pub bounce: bool, pub noise: f32, pub bump: f32, pub rough_var: bool, pub softbox: bool, pub cinematic: bool, pub fog: f32, pub motion_blur: bool }

impl Fx {
    /// Paket siap pakai untuk export "+ VFX".
    pub fn cinema() -> Self {
        Fx { sky: true, glow: true, shadows: true, softbox: true, bounce: true, ggx: true, cinematic: true, motion_blur: true, ..Default::default() }
    }
}

/// Value noise 3D halus, hasil 0..1.
fn noise3(p: V) -> f32 {
    let cell = p.map(|x| x.floor() as i32);
    let f: V = std::array::from_fn(|k| { let t = p[k] - p[k].floor(); t * t * (3.0 - 2.0 * t) });
    (0..8).map(|c| {
        let o = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
        let mut h = (cell[0].wrapping_add(o[0]) as u32).wrapping_mul(374761393) ^ (cell[1].wrapping_add(o[1]) as u32).wrapping_mul(668265263) ^ (cell[2].wrapping_add(o[2]) as u32).wrapping_mul(2147483647);
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        let weight: f32 = (0..3).map(|k| if o[k] == 1 { f[k] } else { 1.0 - f[k] }).product();
        weight * ((h >> 8) as f32 / 16_777_215.0)
    }).sum()
}

fn fbm(p: V) -> f32 {
    noise3(p) * 0.65 + noise3(p.map(|x| x * 2.7)) * 0.35
}
thread_local!(static REFLECT: std::cell::Cell<Option<f32>> = Default::default());
thread_local!(pub static FX: std::cell::Cell<Fx> = Default::default());

const SHADOW: usize = 512;

/// Peta kedalaman ortografis dari arah cahaya. Hasil: (peta, titik -> (x, y, jarak)).
fn shadow_map(items: &[Item], dir: V, mid: V, radius: f32) -> (Vec<f32>, impl Fn(V) -> V) {
    let unit = |a: V| { let l = a.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6); a.map(|x| x / l) };
    let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let d = unit(dir);
    let r = unit(cross(d, if d[1].abs() > 0.99 { [1., 0., 0.] } else { [0., 1., 0.] }));
    let up = cross(r, d);
    let scale = SHADOW as f32 / (radius.max(0.1) * 2.2);
    let to = move |p: V| {
        let q: V = std::array::from_fn(|k| p[k] - mid[k]);
        let dot = |a: V| q[0] * a[0] + q[1] * a[1] + q[2] * a[2];
        [dot(r) * scale + SHADOW as f32 / 2.0, dot(up) * scale + SHADOW as f32 / 2.0, dot(d)]
    };
    let mut map = vec![f32::MIN; SHADOW * SHADOW];
    for (_, points) in items.iter().flat_map(|i| &i.placed) {
        let q: Vec<V> = points.iter().map(|&p| to(p)).collect();
        for i in 1..q.len().saturating_sub(1) {
            let [a, b, c] = [q[0], q[i], q[i + 1]];
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-6 { continue; }
            let range = |k: usize| (a[k].min(b[k]).min(c[k]).max(0.0) as usize)..=(a[k].max(b[k]).max(c[k]).max(0.0) as usize).min(SHADOW - 1);
            for y in range(1) {
                for x in range(0) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                    let v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                    if u < 0.0 || v < 0.0 || u + v > 1.0 { continue; }
                    let z = u * a[2] + v * b[2] + (1.0 - u - v) * c[2];
                    map[y * SHADOW + x] = map[y * SHADOW + x].max(z);
                }
            }
        }
    }
    (map, to)
}

fn material_key(text: &str, part: usize, frame: i64, fallback: f32) -> f32 {
    let keys: Vec<(u32, f32)> = text.split('|').nth(part).unwrap_or("").split(',').filter_map(|k| k.split_once(':')).filter_map(|(f, v)| Some((f.parse().ok()?, v.parse().ok()?))).collect();
    if keys.is_empty() { fallback } else { crate::shape::weight(&keys, frame as f32) }
}

fn world(p: V, v: &[f32; 9]) -> V {
    let (mut x, mut y, mut z) = (p[0] * v[6], p[1] * v[7], p[2] * v[8]);
    let (s, c) = v[3].to_radians().sin_cos();
    (y, z) = (y * c - z * s, y * s + z * c);
    let (s, c) = v[4].to_radians().sin_cos();
    (x, z) = (x * c + z * s, -x * s + z * c);
    let (s, c) = v[5].to_radians().sin_cos();
    (x, y) = (x * c - y * s, x * s + y * c);
    [x + v[0], y + v[1], z + v[2]]
}

/// Normal Newell: tetap benar walau dua titik berimpit (kutub bola).
/// Kunci posisi, supaya titik yang sama di sisi berbeda berbagi normal.
pub fn spot_key(p: V) -> [i32; 3] {
    p.map(|x| (x * 1000.0).round() as i32)
}

/// Normal halus: rata-rata sisi tetangga yang sudutnya di bawah 50 derajat (sudut tajam tetap tajam).
pub fn blend_normal(list: Option<&Vec<V>>, face: V) -> V {
    let mut sum = [0.0f32; 3];
    for n in list.into_iter().flatten() {
        if n[0] * face[0] + n[1] * face[1] + n[2] * face[2] > 0.64 {
            sum = [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]];
        }
    }
    let len = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    if len < 1e-6 { face } else { sum.map(|x| x / len) }
}

fn normal(f: &[V]) -> V {
    let mut n = [0.0f32; 3];
    for (i, a) in f.iter().enumerate() {
        let b = f[(i + 1) % f.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l > 0.0 { n.map(|x| x / l) } else { n }
}

/// Proyeksi kotak, sama dengan editor.
fn uvs(face: &[V], tile: f32) -> Vec<[f32; 2]> {
    let n = normal(face).map(f32::abs);
    let m = if n[0] >= n[1] && n[0] >= n[2] { 0 } else if n[1] >= n[2] { 1 } else { 2 };
    face.iter().map(|p| {
        let x = if m == 0 { p[2] } else { p[0] };
        let y = if m == 1 { p[2] } else { -p[1] };
        [(x + 1.0) * 128.0 * tile, (y + 1.0) * 128.0 * tile]
    }).collect()
}

/// Data GPU per tipe: "segitiga;garis".
/// Segitiga: posisi, normal halus, normal sisi (9 angka per titik). Garis: posisi.
/// Sisi bentuk dasar dengan normal menghadap keluar (untuk edit mode).
pub fn outward(kind: usize) -> Vec<Face> {
    mesh(kind)
        .into_iter()
        .map(|mut face| {
            let n = normal(&face);
            let mut mid = [0, 1, 2].map(|k| face.iter().map(|p| p[k]).sum::<f32>() / face.len() as f32);
            if kind == 4 {
                let l = (mid[0] * mid[0] + mid[2] * mid[2]).sqrt().max(1e-6);
                mid = [mid[0] - mid[0] / l, mid[1], mid[2] - mid[2] / l];
            }
            let out = if kind == 5 { n[1] } else { n[0] * mid[0] + n[1] * mid[1] + n[2] * mid[2] };
            if out < 0.0 {
                face.reverse();
            }
            face
        })
        .collect()
}

pub fn geometry(kind: usize, data: &str) -> String {
    let unit = |n: V| {
        let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
        if l > 0.0 { n.map(|x| x / l) } else { [0.0, 1.0, 0.0] }
    };
    let mut tris = Vec::new();
    let mut edges = Vec::new();
    for face in if kind == 8 { custom(data) } else { mesh(kind) } {
        let mut flat = normal(&face);
        let middle = [0, 1, 2].map(|k| face.iter().map(|p| p[k]).sum::<f32>() / face.len() as f32);
        // normal sisi menghadap keluar
        let ring = if kind == 4 {
            let c = unit([middle[0], 0.0, middle[2]]);
            [c[0], 0.0, c[2]]
        } else {
            [0.0; 3]
        };
        if kind != 8 && (0..3).map(|k| flat[k] * (middle[k] - ring[k])).sum::<f32>() < 0.0 {
            flat = flat.map(|x| -x);
        }
        let cap = kind != 8 && face.iter().all(|p| p[1] == face[0][1]);
        let smooth = |p: V| match kind {
            1 => unit(p),
            2 if !cap => unit([p[0], 0.0, p[2]]),
            3 if !cap && p[1] > 0.0 => unit([middle[0] * 1.5, 0.5, middle[2] * 1.5]),
            3 if !cap => unit([p[0], 0.5, p[2]]),
            4 => {
                let c = unit([p[0], 0.0, p[2]]);
                unit([p[0] - c[0], p[1], p[2] - c[2]])
            }
            _ => flat,
        };
        for i in 1..face.len() - 1 {
            for p in [face[0], face[i], face[i + 1]] {
                tris.extend(p.iter().chain(smooth(p).iter()).chain(flat.iter()).copied());
            }
        }
        for i in 0..face.len() {
            edges.extend(face[i].iter().chain(face[(i + 1) % face.len()].iter()).copied());
        }
    }
    let join = |v: Vec<f32>| v.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(",");
    format!("{};{}", join(tris), join(edges))
}

pub fn obj(data: &str) -> String {
    let mut s = String::from("# RuBlend\n");
    let mut base = 1;
    for it in items(data, 0) {
        if it.placed.is_empty() {
            continue;
        }
        s.push_str(&format!("o {}\n", it.name.replace(' ', "_")));
        for (_, face) in &it.placed {
            for &w in face {
                s.push_str(&format!("v {:.5} {:.5} {:.5}\n", w[0], w[1], w[2]));
            }
            s.push('f');
            for _ in face {
                s.push_str(&format!(" {base}"));
                base += 1;
            }
            s.push('\n');
        }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn glb_keeps_textures() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        s.apply_preset(0, "Bata 1").unwrap();
        let out = super::glb(&s.save());
        let json = String::from_utf8_lossy(&out);
        assert!(json.contains("baseColorTexture") && json.contains("image/png"));
        assert_eq!(crate::glb::faces(&out).unwrap().len(), 12);
    }

    #[test]
    fn gpu_geometry() {
        for kind in 0..6 {
            let g = super::geometry(kind, "");
            let (tris, edges) = g.split_once(';').unwrap();
            assert_eq!(tris.split(',').count() % 27, 0);
            assert_eq!(edges.split(',').count() % 6, 0);
        }
        assert_eq!(super::geometry(6, ""), ";");
    }
}

/// GLB (glTF 2.0) dengan tekstur tertanam: satu file, bisa dibuka di Blender.
pub fn glb(data: &str) -> Vec<u8> {
    use serde_json::{json, Value};
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut meshes, mut nodes, mut materials, mut textures, mut images) =
        (Vec::<Value>::new(), Vec::<Value>::new(), Vec::<Value>::new(), Vec::<Value>::new(), Vec::<Value>::new(), Vec::<Value>::new(), Vec::<Value>::new());
    let mut used: HashMap<String, usize> = HashMap::new();
    let view = |bin: &mut Vec<u8>, views: &mut Vec<Value>, bytes: &[u8]| {
        views.push(json!({"buffer":0,"byteOffset":bin.len(),"byteLength":bytes.len()}));
        bin.extend_from_slice(bytes);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.len() - 1
    };
    let lines: Vec<Vec<&str>> = data.lines().skip(1).map(|l| l.split(';').collect()).collect();
    for it in items(data, 0) {
        let (mut pos, mut normals, mut uv) = (Vec::<V>::new(), Vec::<V>::new(), Vec::<[f32; 2]>::new());
        for (face, points) in &it.placed {
            let n = normal(points);
            let t = uvs(face, it.tile);
            for i in 1..face.len() - 1 {
                for k in [0, i, i + 1] {
                    pos.push(points[k]);
                    normals.push(n);
                    uv.push([t[k][0] / 256.0, t[k][1] / 256.0]);
                }
            }
        }
        if pos.is_empty() {
            continue;
        }
        let flat = |v: &[V]| v.iter().flatten().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let (mut lo, mut hi) = (pos[0], pos[0]);
        for p in &pos {
            (0..3).for_each(|k| {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            });
        }
        let base = accessors.len();
        for (bytes, kind, extra) in [
            (flat(&pos), "VEC3", json!({"min":lo,"max":hi})),
            (flat(&normals), "VEC3", json!({})),
            (uv.iter().flatten().flat_map(|x| x.to_le_bytes()).collect(), "VEC2", json!({})),
        ] {
            let mut a = json!({"bufferView":view(&mut bin, &mut views, &bytes),"componentType":5126,"count":pos.len(),"type":kind});
            if let (Some(a), Some(e)) = (a.as_object_mut(), extra.as_object()) {
                a.extend(e.clone());
            }
            accessors.push(a);
        }
        let field = lines.iter().find(|f| f.get(1) == Some(&it.name.as_str()));
        let value = |i: usize| field.and_then(|f| f.get(i)).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.5);
        let color = [16, 8, 0].map(|b| (((it.color >> b) & 255) as f32 / 255.0).powf(2.2));
        let mut pbr = json!({"baseColorFactor":[color[0],color[1],color[2],1.0],"roughnessFactor":value(3),"metallicFactor":value(4)});
        if !used.contains_key(&it.tex) {
            if let Some(px) = crate::material::rgb(&it.tex) {
                let bytes = encode(&px.concat(), 256, 256);
                images.push(json!({"bufferView":view(&mut bin, &mut views, &bytes),"mimeType":"image/png"}));
                textures.push(json!({"source":images.len()-1}));
                used.insert(it.tex.clone(), textures.len() - 1);
            }
        }
        if let Some(t) = used.get(&it.tex) {
            pbr["baseColorTexture"] = json!({"index":t});
        }
        materials.push(json!({"name":it.name,"doubleSided":true,"pbrMetallicRoughness":pbr}));
        meshes.push(json!({"primitives":[{"attributes":{"POSITION":base,"NORMAL":base+1,"TEXCOORD_0":base+2},"material":materials.len()-1}]}));
        nodes.push(json!({"name":it.name,"mesh":meshes.len()-1}));
    }
    let mut doc = json!({"asset":{"version":"2.0","generator":"RuBlend"},"scene":0,"scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],"nodes":nodes,"meshes":meshes,"materials":materials,"accessors":accessors,"bufferViews":views,"buffers":[{"byteLength":bin.len()}]});
    if !textures.is_empty() {
        doc["textures"] = json!(textures);
        doc["images"] = json!(images);
    }
    let mut text = doc.to_string().into_bytes();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    for n in [2u32, (28 + text.len() + bin.len()) as u32, text.len() as u32, 0x4e4f_534a] {
        out.extend(n.to_le_bytes());
    }
    out.extend(text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004e_4942u32.to_le_bytes());
    out.extend(bin);
    out
}

struct Camera {
    mid: V,
    yaw: f32,
    pitch: f32,
    dist: f32,
    w: usize,
    h: usize,
}

impl Camera {
    fn view(&self, p: V) -> V {
        let (x, y, z) = (p[0] - self.mid[0], p[1] - self.mid[1], p[2] - self.mid[2]);
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let (a, b) = (x * cy - z * sy, x * sy + z * cy);
        [a, y * cp - b * sp, y * sp + b * cp]
    }

    /// z hasil = 1/jarak: makin besar makin dekat.
    fn project(&self, p: V) -> Option<V> {
        let q = self.view(p);
        let d = self.dist - q[2];
        let focal = self.h as f32 * 1.3;
        (d >= 0.5).then(|| [self.w as f32 / 2.0 + q[0] * focal / d, self.h as f32 / 2.0 - q[1] * focal / d, 1.0 / d])
    }
}

fn shade(rgb: [u8; 3], color: u32, light: [f32; 3]) -> u32 {
    let c = [16, 8, 0].map(|s| ((color >> s) & 255) as f32);
    let v: Vec<u32> = (0..3).map(|i| (rgb[i] as f32 * c[i] / 255.0 * light[i]).min(255.0) as u32).collect();
    (v[0] << 16) | (v[1] << 8) | v[2]
}

/// Arah cahaya dunia dari objek Sun pertama.
fn sun(items: &[Item]) -> Option<V> {
    let it = items.iter().find(|i| i.kind == 6)?;
    Some(world([0.0, 1.0, 0.0], &[0.0, 0.0, 0.0, it.v[3], it.v[4], it.v[5], 1.0, 1.0, 1.0]))
}

/// Gambar sampul project: RGB mentah 320x180.
pub fn cover(data: &str) -> Vec<u8> {
    pixels(data, 0, 40.0, 28.0, 0.0, 320, 180, None)
}

/// PNG dari objek Camera (kalau ada), untuk menu Render.
pub fn render(data: &str, frame: i64, width: usize, height: usize) -> Vec<u8> {
    match items(data, frame).iter().find(|i| i.kind == 7) {
        Some(c) => {
            let dist = c.v[..3].iter().map(|x| x * x).sum::<f32>().sqrt().max(1.0);
            draw(data, frame, c.v[4], c.v[3], dist, width, height, Some([0.0; 3]))
        }
        None => draw(data, frame, 40.0, 28.0, 0.0, width, height, None),
    }
}

/// Titik terendah sebuah objek (tanpa rig).
pub fn lowest(data: &str, index: usize) -> Option<f32> {
    let mut lines = data.lines();
    let header = lines.next()?;
    let line = lines.nth(index)?;
    items(&format!("{header}\n{line}"), 0).iter().flat_map(|i| i.placed.iter().flat_map(|f| f.1.iter().map(|p| p[1]))).min_by(f32::total_cmp)
}

/// Contact sheet: beberapa frame dalam satu gambar (4 kolom, urut kiri ke kanan).
pub fn sheet(data: &str, frames: &[i64], camera: Option<(f32, f32, f32)>, width: usize, height: usize) -> Vec<u8> {
    let cols = frames.len().min(4).max(1);
    let (w, h) = (cols * width, frames.len().div_ceil(cols) * height);
    let mut out = Vec::new();
    for (n, &frame) in frames.iter().enumerate() {
        let tile = match camera {
            Some((yaw, pitch, dist)) => pixels(data, frame, yaw, pitch, dist, width, height, None),
            None => match items(data, frame).iter().find(|i| i.kind == 7) {
                Some(c) => {
                    let dist = c.v[..3].iter().map(|x| x * x).sum::<f32>().sqrt().max(1.0);
                    pixels(data, frame, c.v[4], c.v[3], dist, width, height, Some([0.0; 3]))
                }
                None => pixels(data, frame, 40.0, 28.0, 0.0, width, height, None),
            },
        };
        let size = tile.len() / (width * height);
        out.resize(w * h * size, 0);
        for y in 0..height {
            let at = ((n / cols * height + y) * w + n % cols * width) * size;
            out[at..at + width * size].copy_from_slice(&tile[y * width * size..(y + 1) * width * size]);
        }
    }
    encode(&out, w, h)
}

/// Laporan ukuran tiap objek dan pasangan yang saling menimpa (kotak batas, tanpa rig).
pub fn check(data: &str) -> String {
    let mut lines = data.lines();
    let header = lines.next().unwrap_or("");
    let boxes: Vec<(usize, &str, V, V)> = lines.enumerate().filter_map(|(i, line)| {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for item in items(&format!("{header}\n{line}"), 0) {
            for p in item.placed.iter().flat_map(|(_, f)| f) {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        (lo[0] <= hi[0]).then(|| (i, line.split(';').nth(1).unwrap_or("?"), lo, hi))
    }).collect();
    let size = |lo: &V, hi: &V| (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
    let mut sizes: Vec<f32> = boxes.iter().map(|b| size(&b.2, &b.3)).collect();
    sizes.sort_by(f32::total_cmp);
    let median = sizes.get(sizes.len() / 2).copied().unwrap_or(1.0);
    let mut out = Vec::new();
    for (i, name, lo, hi) in &boxes {
        let s = size(lo, hi);
        if s < median * 0.1 {
            out.push(format!("terlalu kecil? {i} {name}: {s:.2} (median {median:.2})"));
        } else if s > median * 10.0 {
            out.push(format!("terlalu besar? {i} {name}: {s:.2} (median {median:.2})"));
        }
    }
    // menimpa: irisan lebih dari 30% volume objek yang lebih kecil
    let volume = |lo: &V, hi: &V| (0..3).map(|k| (hi[k] - lo[k]).max(0.0)).product::<f32>();
    for (a, x) in boxes.iter().enumerate() {
        for y in &boxes[a + 1..] {
            let lo: V = std::array::from_fn(|k| x.2[k].max(y.2[k]));
            let hi: V = std::array::from_fn(|k| x.3[k].min(y.3[k]));
            let small = volume(&x.2, &x.3).min(volume(&y.2, &y.3));
            if small > 1e-5 && volume(&lo, &hi) > small * 0.3 {
                out.push(format!("menimpa: {} {} <-> {} {}", x.0, x.1, y.0, y.1));
            }
        }
    }
    let total = out.len();
    out.truncate(60);
    format!("{} objek, {total} temuan (sebagian bisa wajar, mis. jendela di tembok)\n{}", boxes.len(), out.join("\n"))
}

/// Script Python untuk Blender: mesh dan warna dasar (tanpa tekstur dan animasi).
pub fn blender(data: &str) -> String {
    let mut s = String::from("import bpy\n\ndef add(name, verts, faces, color, rough, metal):\n    me = bpy.data.meshes.new(name)\n    me.from_pydata(verts, [], faces)\n    ob = bpy.data.objects.new(name, me)\n    bpy.context.collection.objects.link(ob)\n    m = bpy.data.materials.new(name)\n    m.use_nodes = True\n    n = m.node_tree.nodes['Principled BSDF']\n    n.inputs['Base Color'].default_value = color\n    n.inputs['Roughness'].default_value = rough\n    n.inputs['Metallic'].default_value = metal\n    me.materials.append(m)\n\n");
    let lines: Vec<&str> = data.lines().skip(1).collect();
    for it in items(data, 0) {
        let mut verts = String::new();
        let mut faces = String::new();
        let mut n = 0;
        for (_, face) in &it.placed {
            faces.push('(');
            for &w in face {
                verts.push_str(&format!("({:.5},{:.5},{:.5}),", w[0], -w[2], w[1]));
                faces.push_str(&format!("{n},"));
                n += 1;
            }
            faces.push_str("),");
        }
        if n == 0 {
            continue;
        }
        let pbr = lines.iter().map(|l| l.split(';').collect::<Vec<_>>()).find(|f| f.get(1) == Some(&it.name.as_str()));
        let value = |i: usize| pbr.as_ref().and_then(|f| f.get(i)).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.5);
        // sRGB ke linear
        let c = [16, 8, 0].map(|b| (((it.color >> b) & 255) as f32 / 255.0).powf(2.2));
        s.push_str(&format!("add({:?}, [{verts}], [{faces}], ({:.4},{:.4},{:.4},1.0), {:.3}, {:.3})\n", it.name, c[0], c[1], c[2], value(3), value(4)));
    }
    s
}

/// yaw/pitch dalam derajat; dist <= 0 berarti otomatis supaya semua objek terlihat.
pub fn png(data: &str, frame: i64, yaw: f32, pitch: f32, dist: f32, width: usize, height: usize) -> Vec<u8> {
    draw(data, frame, yaw, pitch, dist, width, height, None)
}

#[allow(clippy::too_many_arguments)]
fn draw(data: &str, frame: i64, yaw: f32, pitch: f32, dist: f32, width: usize, height: usize, target: Option<V>) -> Vec<u8> {
    let mut out = pixels(data, frame, yaw, pitch, dist, width, height, target);
    // motion blur: campur dengan frame sebelumnya
    if FX.with(|f| f.get()).motion_blur && frame > 1 {
        for (a, b) in out.iter_mut().zip(pixels(data, frame - 1, yaw, pitch, dist, width, height, target)) {
            *a = ((*a as u16 + b as u16) / 2) as u8;
        }
    }
    encode(&out, width, height)
}

#[allow(clippy::too_many_arguments)]
fn pixels(data: &str, frame: i64, yaw: f32, pitch: f32, dist: f32, width: usize, height: usize, target: Option<V>) -> Vec<u8> {
    let items = items(data, frame);
    let points: Vec<V> = items.iter().flat_map(|it| it.placed.iter().flat_map(|f| f.1.iter().copied())).collect();
    let (mut lo, mut hi) = match points.first() {
        Some(&p) => (p, p),
        None => ([-2., 0., -2.], [2., 2., 2.]),
    };
    for p in &points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let radius = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f32>().sqrt() / 2.0;
    let cam = Camera {
        mid: target.unwrap_or_else(|| [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0)),
        yaw: yaw.to_radians(),
        pitch: pitch.to_radians(),
        dist: if dist > 0.0 { dist } else { (radius * 2.6).max(6.0) },
        w: width * 2,
        h: height * 2,
    };
    let (w, h) = (cam.w, cam.h);
    // pantulan: gambar sekali lagi dengan scene dibalik terhadap bidang cermin (kamera sama)
    let mirrored = |i: &Item| i.shapes.starts_with("mirror");
    let flip = REFLECT.with(|r| r.get());
    let mut reflection = None;
    if flip.is_none() {
        let plane = items.iter().filter(|i| mirrored(i)).flat_map(|i| i.placed.iter().flat_map(|f| f.1.iter().map(|p| p[1]))).reduce(f32::max);
        if let Some(y) = plane {
            REFLECT.with(|r| r.set(Some(y)));
            reflection = Some(pixels(data, frame, yaw, pitch, dist, width, height, target));
            REFLECT.with(|r| r.set(None));
        }
    }
    let mut items = items;
    if let Some(y) = flip {
        items.retain(|i| !mirrored(i));
        for item in &mut items {
            item.placed.retain(|f| f.1.iter().map(|p| p[1]).sum::<f32>() / f.1.len() as f32 > y - 0.01);
            for p in item.placed.iter_mut().flat_map(|f| f.1.iter_mut()) {
                p[1] = 2.0 * y - p[1];
            }
        }
    }
    let mut mask = vec![0.0f32; w * h];
    // air digambar terakhir supaya yang di bawahnya sudah ada
    let mut items = items;
    items.sort_by_key(|i| (i.opacity < 1.0, i.shapes == "water"));
    let fx = FX.with(|f| f.get());
    let shadow = fx.shadows.then(|| shadow_map(&items, sun(&items).unwrap_or([0.4, 0.8, 0.5]), [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0), radius));
    let mut pix = vec![BG; w * h];
    let mut depth = vec![0.0f32; w * h];
    for g in -10..=10 {
        for axis in 0..2 {
            for s in 0..200 {
                let t = -10.0 + s as f32 * 0.1;
                let p = if axis == 0 { [g as f32, 0.0, t] } else { [t, 0.0, g as f32] };
                let Some(q) = cam.project(p) else { continue };
                if q[0] < 0.0 || q[1] < 0.0 || q[0] as usize + 1 >= w || q[1] as usize + 1 >= h {
                    continue;
                }
                let color = match (g, axis) { (0, 0) => 0x4269ff, (0, _) => 0xff5449, _ => 0x34353a };
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = (q[1] as usize + oy) * w + q[0] as usize + ox;
                    if q[2] > depth[i] {
                        depth[i] = q[2];
                        pix[i] = color;
                    }
                }
            }
        }
    }
    let key = sun(&items).map_or([-0.4, 0.65, 0.65], |d| {
        let (a, b) = (cam.view(d), cam.view([0.0; 3]));
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    });
    let mut textures: HashMap<String, Option<Vec<[u8; 3]>>> = HashMap::new();
    // point light: posisi di ruang kamera, warna x terang (scale x)
    let mut lamps: Vec<(V, V)> = items.iter().filter(|i| i.kind == 10).map(|l| {
        let c = std::array::from_fn(|k| ((l.color >> (16 - 8 * k)) & 255) as f32 / 255.0 * l.v[6].max(0.0) * 2.0);
        (cam.view([l.v[0], l.v[1], l.v[2]]), c)
    }).collect();
    // api dan ledakan ikut menerangi sekitarnya
    for e in items.iter().filter(|i| i.kind == 11) {
        let t = frame.max(1) as f32;
        let power = match e.shapes.split(':').next().unwrap_or("") {
            "fire" => 0.4 + 0.08 * (t * 1.7).sin() + 0.05 * (t * 4.1).sin(),
            "explosion" => 1.8 * (1.0 - (t % 48.0) / 24.0).max(0.0),
            _ => continue,
        } * e.v[8].abs();
        lamps.push((cam.view([e.v[0], e.v[1] + 0.5 * e.v[7].abs(), e.v[2]]), [power, power * 0.55, power * 0.2]));
    }
    for it in &items {
        let mut shared: std::collections::HashMap<[i32; 3], Vec<V>> = Default::default();
        if it.smooth {
            for (_, points) in &it.placed {
                let mut n = normal(&points.iter().map(|&p| cam.view(p)).collect::<Vec<_>>());
                if n[2] < 0.0 { n = n.map(|x| -x); }
                for &p in points {
                    shared.entry(spot_key(p)).or_default().push(n);
                }
            }
        }
        let tex = textures.entry(it.tex.clone()).or_insert_with(|| crate::material::rgb(&it.tex));
        for (face, points) in &it.placed {
            let Some(scr) = points.iter().map(|&p| cam.project(p)).collect::<Option<Vec<V>>>() else { continue };
            let view: Vec<V> = points.iter().map(|&p| cam.view(p)).collect();
            let mut n = normal(&view);
            if n[2] < 0.0 {
                n = n.map(|x| -x);
            }
            let light = 0.35 + 0.65 * (key[0] * n[0] + key[1] * n[1] + key[2] * n[2]).max(0.0);
            let mid: V = std::array::from_fn(|k| view.iter().map(|p| p[k]).sum::<f32>() / view.len() as f32);
            let mut light: V = [light; 3];
            let uv = uvs(face, it.tile);
            let corners: Vec<V> = if it.smooth { points.iter().map(|&p| blend_normal(shared.get(&spot_key(p)), n)).collect() } else { Vec::new() };
            if fx.softbox {
                light = light.map(|l| l * 0.75 + 0.06);
            }
            light = light.map(|l| l + it.glow * 1.5);
            // pantulan tiruan: biru dari langit di atas, hangat dari tanah di bawah
            if fx.bounce {
                let (a, o) = (cam.view([0.0, 1.0, 0.0]), cam.view([0.0, 0.0, 0.0]));
                let up = ((a[0] - o[0]) * n[0] + (a[1] - o[1]) * n[1] + (a[2] - o[2]) * n[2]).clamp(-1.0, 1.0) * 0.5 + 0.5;
                for (k, (sky, ground)) in [(0.10, 0.18), (0.14, 0.14), (0.22, 0.08)].into_iter().enumerate() {
                    light[k] += sky * up + ground * (1.0 - up);
                }
            }
            // GGX (distribusi sorot) per face; kamera menghadap +z di ruang pandang
            let spec = if fx.ggx {
                let half: V = [key[0], key[1], key[2] + 1.0];
                let len = half.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-4);
                let nh = (half.iter().zip(n).map(|(a, b)| a * b).sum::<f32>() / len).max(0.0);
                let a2 = it.rough.clamp(0.08, 1.0).powi(4);
                let d = a2 / (nh * nh * (a2 - 1.0) + 1.0).powi(2);
                (d * (0.04 + 0.96 * it.metal) * 0.25).min(1.5) * 255.0
            } else { 0.0 };
            for i in 1..face.len() - 1 {
                let k = [0, i, i + 1];
                let [a, b, c] = k.map(|j| scr[j]);
                let zc = c[2];
                let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
                let x1 = (a[0].max(b[0]).max(c[0]).ceil().max(0.0) as usize).min(w - 1);
                let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
                let y1 = (a[1].max(b[1]).max(c[1]).ceil().max(0.0) as usize).min(h - 1);
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                        let v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                        let t = 1.0 - u - v;
                        if u < 0.0 || v < 0.0 || t < 0.0 {
                            continue;
                        }
                        let z = u * a[2] + v * b[2] + t * c[2];
                        let at = y * w + x;
                        if z <= depth[at] {
                            continue;
                        }
                        depth[at] = z;
                        let texel = match tex {
                            Some(image) => {
                                // perspektif benar: interpolasi uv/jarak
                                let c2 = |d: usize| (u * uv[k[0]][d] * a[2] + v * uv[k[1]][d] * b[2] + t * uv[k[2]][d] * c[2]) / z;
                                let tx = (c2(0).floor() as i64).rem_euclid(256) as usize;
                                let ty = (c2(1).floor() as i64).rem_euclid(256) as usize;
                                image[ty * 256 + tx]
                            }
                            None => [255; 3],
                        };
                        let mut texel = texel;
                        let mut tint = it.color;
                        if fx.uv_checker {
                            let c2 = |d: usize| ((u * uv[k[0]][d] * a[2] + v * uv[k[1]][d] * b[2] + t * uv[k[2]][d] * c[2]) / z / 32.0).floor() as i64;
                            texel = if (c2(0) + c2(1)).rem_euclid(2) == 0 { [230; 3] } else { [70; 3] };
                            tint = 0xffffffff;
                        }
                        let mut lit = light;
                        if it.smooth {
                            let soft: V = std::array::from_fn(|c| (u * corners[k[0]][c] * a[2] + v * corners[k[1]][c] * b[2] + t * corners[k[2]][c] * zc) / z);
                            let dot = |m: V| (key[0] * m[0] + key[1] * m[1] + key[2] * m[2]).max(0.0);
                            let change = 0.65 * (dot(soft) - dot(n));
                            lit = lit.map(|l| (l + change).max(0.0));
                        }
                        if !lamps.is_empty() {
                            let seen = cam.view(std::array::from_fn(|c| (u * points[k[0]][c] * a[2] + v * points[k[1]][c] * b[2] + t * points[k[2]][c] * zc) / z));
                            for (pos, color) in &lamps {
                                let d: V = std::array::from_fn(|c| pos[c] - seen[c]);
                                let d2: f32 = d.iter().map(|x| x * x).sum();
                                let facing = (d.iter().zip(n).map(|(a, b)| a * b).sum::<f32>() / d2.sqrt().max(1e-4)).max(0.0);
                                for c in 0..3 {
                                    lit[c] += color[c] * facing / (1.0 + 0.15 * d2);
                                }
                            }
                        }
                        let mut visible = 1.0;
                        if let Some((map, to)) = &shadow {
                            let world: V = std::array::from_fn(|c| (u * points[k[0]][c] * a[2] + v * points[k[1]][c] * b[2] + t * points[k[2]][c] * zc) / z);
                            let q = to(world);
                            // PCF 3x3
                            let mut open = 0;
                            for dy in -1..=1i64 {
                                for dx in -1..=1i64 {
                                    let sx = (q[0] as i64 + dx * if fx.softbox { 5 } else { 1 }).clamp(0, SHADOW as i64 - 1) as usize;
                                    let sy = (q[1] as i64 + dy * if fx.softbox { 5 } else { 1 }).clamp(0, SHADOW as i64 - 1) as usize;
                                    if q[2] + radius * 0.03 >= map[sy * SHADOW + sx] { open += 1; }
                                }
                            }
                            visible = open as f32 / 9.0;
                            lit = lit.map(|l| l * (0.45 + 0.55 * visible));
                        }
                        let mut color = shade(texel, tint, lit);
                        if spec > 0.0 {
                            let add = (spec * visible) as u32;
                            color = [16, 8, 0].iter().fold(color & 0xff00_0000, |o, s| o | ((((color >> s) & 255) + add).min(255) << s));
                        }
                        // wireframe: tepi polygon saja, bukan diagonal segitiga
                        if fx.wireframe {
                            let edge = |w: f32, p: V, q: V| w * area.abs() / ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt().max(1e-4) < 1.5;
                            let (bc, ca, ab) = (edge(u, b, c), edge(v, c, a), edge(t, a, b));
                            if bc || (ca && i + 2 == face.len()) || (ab && i == 1) { color = 0xff10_1010; }
                        }
                        if fx.noise > 0.0 || fx.bump > 0.0 || fx.rough_var {
                            let spot: V = std::array::from_fn(|c| (u * points[k[0]][c] * a[2] + v * points[k[1]][c] * b[2] + t * points[k[2]][c] * zc) / z);
                            let base = fbm(spot.map(|x| x * 4.0));
                            let mut gain = 1.0 + (base - 0.5) * fx.noise;
                            if fx.bump > 0.0 {
                                // beda tinggi ke arah cahaya = terang/gelap tonjolan
                                let toward = fbm([spot[0] * 4.0 + 0.12, spot[1] * 4.0 + 0.2, spot[2] * 4.0 + 0.12]);
                                gain *= 1.0 + (base - toward) * fx.bump * 2.0;
                            }
                            if fx.rough_var {
                                gain *= 1.0 + (noise3(spot.map(|x| x * 9.0)) - 0.5) * (0.15 + spec / 255.0);
                            }
                            color = [16, 8, 0].iter().fold(0xff00_0000, |o, s| o | ((((color >> s) & 255) as f32 * gain).clamp(0.0, 255.0) as u32) << s);
                        }
                        if it.opacity < 1.0 {
                            let a2 = it.opacity.max(0.0);
                            color = [16, 8, 0].iter().fold(0xff00_0000, |o, s| {
                                let (new, old) = (((color >> s) & 255) as f32, ((pix[at] >> s) & 255) as f32);
                                o | ((old + (new - old) * a2) as u32) << s
                            });
                        }
                        pix[at] = color;
                        mask[at] = it.shapes.strip_prefix("mirror:").and_then(|x| x.parse().ok()).unwrap_or(0.0);
                    }
                }
            }
        }
    }
    if let Some(image) = &reflection {
        for (i, p) in pix.iter_mut().enumerate() {
            if mask[i] <= 0.0 { continue; }
            let from = ((i / w / 2) * width + i % w / 2) * 3;
            let mut out = 0xff00_0000;
            for (k, s) in [16, 8, 0].into_iter().enumerate() {
                let old = ((*p >> s) & 255) as f32;
                out |= ((old + (image[from + k] as f32 - old) * mask[i]) as u32) << s;
            }
            *p = out;
        }
    }
    // langit gradasi di area kosong
    if fx.sky {
        let (a, o) = (cam.view([0.0, 1.0, 0.0]), cam.view([0.0, 0.0, 0.0]));
        let (ux, uy) = (a[0] - o[0], a[1] - o[1]);
        let len = (ux * ux + uy * uy).sqrt().max(1e-4);
        for (i, p) in pix.iter_mut().enumerate() {
            let (dx, dy) = ((i % w) as f32 - w as f32 / 2.0, (i / w) as f32 - h as f32 / 2.0);
            // jarak ke "bawah" menurut arah atas dunia di layar
            let down = (-dx * ux + dy * uy) / len;
            let t = ((down / h as f32 + 0.5) * 1.6).clamp(0.0, 1.0);
            let mix = |top: f32, low: f32| (top + (low - top) * t) as u32;
            let color = 0xff00_0000 | mix(70.0, 190.0) << 16 | mix(125.0, 215.0) << 8 | mix(200.0, 235.0);
            if *p == BG {
                *p = color;
            }
        }
    }
    // pembiasan air: objek berpreset "water" membengkokkan apa yang ada di belakangnya
    let water: Vec<(V, V, V)> = items.iter().filter(|i| i.shapes == "water").flat_map(|i| &i.placed).flat_map(|(_, p)| {
        let s: Vec<V> = p.iter().filter_map(|&p| cam.project(p)).collect();
        (1..s.len().saturating_sub(1)).map(|i| (s[0], s[i], s[i + 1])).collect::<Vec<_>>()
    }).collect();
    if !water.is_empty() {
        let behind = pix.clone();
        for (a, b, c) in water {
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-3 { continue; }
            for y in a[1].min(b[1]).min(c[1]).max(0.0) as usize..(a[1].max(b[1]).max(c[1]).max(0.0) as usize + 1).min(h) {
                for x in a[0].min(b[0]).min(c[0]).max(0.0) as usize..(a[0].max(b[0]).max(c[0]).max(0.0) as usize + 1).min(w) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
                    let v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
                    if u < 0.0 || v < 0.0 || u + v > 1.0 { continue; }
                    // hanya permukaan air yang paling depan
                    if u * a[2] + v * b[2] + (1.0 - u - v) * c[2] < depth[y * w + x] * 0.999 { continue; }
                    let time = frame as f32 * 0.08;
                    let dx = (noise3([x as f32 / 22.0, y as f32 / 9.0, time]) - 0.5) * 26.0;
                    let dy = (noise3([x as f32 / 18.0 + 40.0, y as f32 / 9.0, time]) - 0.5) * 16.0;
                    let from = behind[((y as f32 + dy).max(0.0) as usize).min(h - 1) * w + ((x as f32 + dx).max(0.0) as usize).min(w - 1)];
                    let shine = if noise3([x as f32 / 14.0, y as f32 / 4.0, time * 2.0]) > 0.72 { 55.0 } else { 0.0 };
                    let mut out = 0xff00_0000;
                    for (s, tint) in [(16, 40.0), (8, 110.0), (0, 160.0)] {
                        out |= (((from >> s) & 255) as f32 * 0.65 + tint * 0.35 + shine).min(255.0) as u32 * (1 << s);
                    }
                    pix[y * w + x] = out;
                }
            }
        }
    }
    // partikel: bulatan lembut, diuji kedalaman, dari yang terjauh
    for it in items.iter().filter(|i| i.kind == 11) {
        let preset = it.shapes.split(':').next().unwrap_or("");
        let sprite = crate::particles::read_sprite(&it.sprite).or_else(|| (preset == "studio").then(crate::particles::studio_sprite));
        let mut dots: Vec<(V, crate::particles::Dot)> = crate::particles::dots(&it.shapes, &it.v, frame.max(1) as f32, &crate::rig::parse_keys(&it.track))
            .into_iter().filter_map(|mut d| { if let Some(y) = flip { d.pos[1] = 2.0 * y - d.pos[1]; } Some((cam.project(d.pos)?, d)) }).collect();
        dots.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
        let wispy = sprite.is_none() && ["fire", "smoke", "explosion"].iter().any(|p| preset == *p);
        for (at, mut d) in dots {
            d.color = crate::particles::tint(d.color, it.color);
            let rx = (d.radius * h as f32 * 1.3 * at[2]).max(1.0);
            let ry = rx * d.stretch;
            for y in (at[1] - ry).max(0.0) as usize..((at[1] + ry).max(0.0) as usize + 1).min(h) {
                for x in (at[0] - rx).max(0.0) as usize..((at[0] + rx).max(0.0) as usize + 1).min(w) {
                    let i = y * w + x;
                    if depth[i] > at[2] { continue; }
                    let t = crate::particles::texel(sprite.as_deref(), (x as f32 - at[0]) / rx, (y as f32 - at[1]) / ry);
                    let mut alpha = d.alpha * t[3];
                    if wispy {
                        // benih diambil dari posisi supaya serat tidak berkedip saat urutan berubah
                        alpha *= crate::particles::wisp((x as f32 - at[0]) / rx, (y as f32 - at[1]) / ry, d.pos[0] * 5.0 + d.pos[2] * 3.0);
                    }
                    if alpha <= 0.004 { continue; }
                    let old = pix[i];
                    let mut out = 0xff00_0000;
                    for (c, s) in [16, 8, 0].into_iter().enumerate() {
                        let under = ((old >> s) & 255) as f32;
                        let over = d.color[c] * t[c];
                        let value = if d.add { under + over * alpha } else { under + (over - under) * alpha };
                        out |= (value.clamp(0.0, 255.0) as u32) << s;
                    }
                    pix[i] = out;
                }
            }
        }
    }
    // kabut: makin jauh dari titik fokus makin pudar
    if fx.fog > 0.0 {
        for (p, z) in pix.iter_mut().zip(&depth) {
            if *z <= 0.0 { continue; }
            let mix = ((1.0 / z - cam.dist * 0.8) * fx.fog * 0.08).clamp(0.0, 0.9);
            let mut out = 0xff00_0000;
            for (s, haze) in [(16, 185.0), (8, 205.0), (0, 225.0)] {
                let c = ((*p >> s) & 255) as f32;
                out |= ((c + (haze - c) * mix) as u32) << s;
            }
            *p = out;
        }
    }
    // depth of field: blur makin besar makin jauh dari titik fokus kamera
    if fx.dof > 0.0 {
        let sharp = pix.clone();
        for y in 0..h {
            for x in 0..w {
                let z = depth[y * w + x];
                let r = if z > 0.0 { ((1.0 / z - cam.dist).abs() * fx.dof * 2.0).min(8.0) as usize } else { 0 };
                if r == 0 { continue; }
                let mut sum = [0u32; 3];
                let mut count = 0;
                for sy in (y.saturating_sub(r)..=(y + r).min(h - 1)).step_by(2) {
                    for sx in (x.saturating_sub(r)..=(x + r).min(w - 1)).step_by(2) {
                        for c in 0..3 { sum[c] += (sharp[sy * w + sx] >> (16 - 8 * c)) & 255; }
                        count += 1;
                    }
                }
                pix[y * w + x] = 0xff00_0000 | (sum[0] / count) << 16 | (sum[1] / count) << 8 | sum[2] / count;
            }
        }
    }
    // glow: bagian sangat terang merembes ke sekitarnya
    if fx.glow {
        let sharp = pix.clone();
        let bright = |p: u32, s: u32| ((p >> s) & 255).saturating_sub(225);
        for y in 0..h {
            for x in 0..w {
                let mut add = [0u32; 3];
                for sy in (y.saturating_sub(8)..(y + 9).min(h)).step_by(4) {
                    for sx in (x.saturating_sub(8)..(x + 9).min(w)).step_by(4) {
                        for (c, s) in [16, 8, 0].into_iter().enumerate() {
                            add[c] += bright(sharp[sy * w + sx], s);
                        }
                    }
                }
                let mut out = 0xff00_0000;
                for (c, s) in [16, 8, 0].into_iter().enumerate() {
                    out |= (((sharp[y * w + x] >> s) & 255) + add[c] / 10).min(255) << s;
                }
                pix[y * w + x] = out;
            }
        }
    }
    // sinematik: kontras, rona hangat di terang dan dingin di gelap, tepi digelapkan
    if fx.cinematic {
        for (i, p) in pix.iter_mut().enumerate() {
            let (dx, dy) = ((i % w) as f32 / w as f32 - 0.5, (i / w) as f32 / h as f32 - 0.5);
            let edge = 1.0 - (dx * dx + dy * dy) * 0.7;
            let c = [16, 8, 0].map(|s| ((*p >> s) & 255) as f32 / 255.0);
            let warm = (c[0] + c[1] + c[2]) / 3.0 - 0.5;
            let mut out = 0xff00_0000;
            for (k, s) in [16, 8, 0].into_iter().enumerate() {
                let curve = c[k] * c[k] * (3.0 - 2.0 * c[k]);
                let tone = (c[k] + (curve - c[k]) * 0.5) * (1.0 + warm * [0.12, 0.02, -0.12][k]);
                out |= ((tone * edge * 255.0).clamp(0.0, 255.0) as u32) << s;
            }
            *p = out;
        }
    }
    // gambar 2x diperkecil
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            for s in [16, 8, 0] {
                let sum: u32 = (0..4).map(|k| (pix[(y * 2 + k / 2) * width * 2 + x * 2 + k % 2] >> s) & 255).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    out
}

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |mut c, &b| {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg());
        }
        c
    })
}

/// RGB mentah jadi PNG.
fn encode(rgb: &[u8], w: usize, h: usize) -> Vec<u8> {
    encode_channels(rgb, w, h, 3)
}

pub fn png_rgba(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    encode_channels(rgba, w, h, 4)
}

fn encode_channels(rgb: &[u8], w: usize, h: usize, channels: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity(h * (w * 3 + 1));
    for row in rgb.chunks(w * channels) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let body = [kind, data].concat();
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    };
    let head = [&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes(), &[8, if channels == 4 { 6 } else { 2 }, 0, 0, 0]].concat();
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    chunk(b"IEND", &[]);
    out
}
