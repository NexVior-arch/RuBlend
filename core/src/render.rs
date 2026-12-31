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
    data.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 7 || f.get(7) == Some(&"1") {
            return None;
        }
        let mut v = floats(f[5])?;
        if frame > 0 {
            let mut keys: Vec<(i64, [f32; 9])> = f[6].split('|').filter_map(|k| {
                let (n, t) = k.split_once(':')?;
                Some((n.parse().ok()?, floats(t)?))
            }).collect();
            keys.sort_by_key(|k| k.0);
            let before = keys.iter().rev().find(|k| k.0 <= frame).or(keys.first());
            let after = keys.iter().find(|k| k.0 >= frame).or(keys.last());
            if let (Some(a), Some(b)) = (before, after) {
                let t = if a.0 == b.0 { 0.0 } else { (frame - a.0) as f32 / (b.0 - a.0) as f32 };
                for i in 0..9 {
                    v[i] = a.1[i] + (b.1[i] - a.1[i]) * t;
                }
            }
        }
        let mut extra = f.get(9).copied().unwrap_or("").split(',');
        let extras: Vec<&str> = f.get(9).copied().unwrap_or("").split(',').collect();
        let item = Item {
            mesh: f.get(10).copied().unwrap_or("").to_string(),
            kind: f[0].parse().ok()?,
            name: f[1].to_string(),
            color: f[2].parse::<i32>().ok()? as u32,
            v,
            tex: extra.next().unwrap_or("").to_string(),
            tile: extra.next().and_then(|t| t.parse().ok()).unwrap_or(1.0),
        };
        Some(variants(item, &extras))
    }).flatten().collect()
}

/// Array dan mirror, sama dengan editor lama.
fn variants(item: Item, extras: &[&str]) -> Vec<Item> {
    if item.kind == 6 || item.kind == 7 {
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
        let m = faces_of(&it);
        if m.is_empty() {
            continue;
        }
        s.push_str(&format!("o {}\n", it.name.replace(' ', "_")));
        for face in m {
            for &p in &face {
                let w = world(p, &it.v);
                s.push_str(&format!("v {:.5} {:.5} {:.5}\n", w[0], w[1], w[2]));
            }
            s.push('f');
            for _ in &face {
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
        for face in faces_of(&it) {
            let points: Vec<V> = face.iter().map(|&p| world(p, &it.v)).collect();
            let n = normal(&points);
            let t = uvs(&face, it.tile);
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

fn shade(rgb: [u8; 3], color: u32, light: f32) -> u32 {
    let c = [16, 8, 0].map(|s| ((color >> s) & 255) as f32);
    let v: Vec<u32> = (0..3).map(|i| (rgb[i] as f32 * c[i] / 255.0 * light).min(255.0) as u32).collect();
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

/// Script Python untuk Blender: mesh dan warna dasar (tanpa tekstur dan animasi).
pub fn blender(data: &str) -> String {
    let mut s = String::from("import bpy\n\ndef add(name, verts, faces, color, rough, metal):\n    me = bpy.data.meshes.new(name)\n    me.from_pydata(verts, [], faces)\n    ob = bpy.data.objects.new(name, me)\n    bpy.context.collection.objects.link(ob)\n    m = bpy.data.materials.new(name)\n    m.use_nodes = True\n    n = m.node_tree.nodes['Principled BSDF']\n    n.inputs['Base Color'].default_value = color\n    n.inputs['Roughness'].default_value = rough\n    n.inputs['Metallic'].default_value = metal\n    me.materials.append(m)\n\n");
    let lines: Vec<&str> = data.lines().skip(1).collect();
    for it in items(data, 0) {
        let mut verts = String::new();
        let mut faces = String::new();
        let mut n = 0;
        for face in faces_of(&it) {
            faces.push('(');
            for p in face {
                let w = world(p, &it.v);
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
    encode(&pixels(data, frame, yaw, pitch, dist, width, height, target), width, height)
}

#[allow(clippy::too_many_arguments)]
fn pixels(data: &str, frame: i64, yaw: f32, pitch: f32, dist: f32, width: usize, height: usize, target: Option<V>) -> Vec<u8> {
    let items = items(data, frame);
    let points: Vec<V> = items.iter().flat_map(|it| faces_of(it).into_iter().flatten().map(|p| world(p, &it.v))).collect();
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
    for it in &items {
        let tex = textures.entry(it.tex.clone()).or_insert_with(|| crate::material::rgb(&it.tex));
        for face in faces_of(it) {
            let points: Vec<V> = face.iter().map(|&p| world(p, &it.v)).collect();
            let Some(scr) = points.iter().map(|&p| cam.project(p)).collect::<Option<Vec<V>>>() else { continue };
            let view: Vec<V> = points.iter().map(|&p| cam.view(p)).collect();
            let mut n = normal(&view);
            if n[2] < 0.0 {
                n = n.map(|x| -x);
            }
            let light = 0.35 + 0.65 * (key[0] * n[0] + key[1] * n[1] + key[2] * n[2]).max(0.0);
            let uv = uvs(&face, it.tile);
            for i in 1..face.len() - 1 {
                let k = [0, i, i + 1];
                let [a, b, c] = k.map(|j| scr[j]);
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
                        pix[at] = shade(texel, it.color, light);
                    }
                }
            }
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
