//! Baca GLB (glTF 2.0 biner): hanya bentuk. Hasilnya daftar sisi segitiga di ruang dunia.
use serde_json::Value;

type V = [f32; 3];
type M = [f32; 16];
const MAX_TRIS: usize = 5000;

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

pub fn decode_base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut bits, mut n) = (0u32, 0);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

fn mul(a: &M, b: &M) -> M {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for row in 0..4 {
            r[c * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[c * 4 + k]).sum();
        }
    }
    r
}

fn nums<const N: usize>(v: &Value, other: [f32; N]) -> [f32; N] {
    let mut out = other;
    if let Some(a) = v.as_array().filter(|a| a.len() == N) {
        for (o, x) in out.iter_mut().zip(a) {
            *o = x.as_f64().unwrap_or(0.0) as f32;
        }
    }
    out
}

/// Matriks node (kolom dulu), dari "matrix" atau translation/rotation/scale.
fn local(node: &Value) -> M {
    let identity = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
    if node.get("matrix").is_some() {
        return nums(&node["matrix"], identity);
    }
    let t: [f32; 3] = nums(&node["translation"], [0.0; 3]);
    let [x, y, z, w]: [f32; 4] = nums(&node["rotation"], [0., 0., 0., 1.]);
    let s: [f32; 3] = nums(&node["scale"], [1.0; 3]);
    [
        (1.0 - 2.0 * (y * y + z * z)) * s[0], 2.0 * (x * y + z * w) * s[0], 2.0 * (x * z - y * w) * s[0], 0.0,
        2.0 * (x * y - z * w) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], 2.0 * (y * z + x * w) * s[1], 0.0,
        2.0 * (x * z + y * w) * s[2], 2.0 * (y * z - x * w) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2], 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}

/// Byte tiap elemen accessor.
fn elements<'a>(json: &Value, bin: &'a [u8], index: &Value, size: impl Fn(u64) -> Option<usize>) -> Option<(u64, Vec<&'a [u8]>)> {
    let a = &json["accessors"][index.as_u64()? as usize];
    let view = &json["bufferViews"][a["bufferView"].as_u64()? as usize];
    let kind = a["componentType"].as_u64()?;
    let width = size(kind)?;
    let count = a["count"].as_u64()? as usize;
    if count > MAX_TRIS * 12 {
        return None;
    }
    let stride = view["byteStride"].as_u64().map_or(width, |s| s as usize);
    let start = (view["byteOffset"].as_u64().unwrap_or(0) as usize).checked_add(a["byteOffset"].as_u64().unwrap_or(0) as usize)?;
    let list = (0..count)
        .map(|i| {
            let at = start.checked_add(i.checked_mul(stride)?)?;
            bin.get(at..at.checked_add(width)?)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((kind, list))
}

pub fn faces(data: &[u8]) -> Result<Vec<Vec<V>>, String> {
    let bad = || "file GLB rusak atau tidak didukung".to_string();
    if data.get(0..4) != Some(b"glTF") || u32_at(data, 4) != Some(2) {
        return Err("bukan file GLB versi 2".into());
    }
    let json_len = u32_at(data, 12).ok_or_else(bad)? as usize;
    let json_end = 20usize.checked_add(json_len).ok_or_else(bad)?;
    let json: Value = serde_json::from_slice(data.get(20..json_end).ok_or_else(bad)?).map_err(|_| bad())?;
    let bin_len = u32_at(data, json_end).ok_or_else(bad)? as usize;
    let bin = data.get(json_end + 8..).and_then(|b| b.get(..bin_len)).ok_or_else(bad)?;
    if json["extensionsRequired"].as_array().is_some_and(|e| !e.is_empty()) {
        return Err("GLB terkompresi (Draco/meshopt) belum didukung".into());
    }
    let scene = json["scene"].as_u64().unwrap_or(0) as usize;
    let identity = local(&Value::Null);
    let mut todo: Vec<(u64, M, u32)> = json["scenes"][scene]["nodes"].as_array().ok_or_else(bad)?.iter().filter_map(|n| Some((n.as_u64()?, identity, 0))).collect();
    let mut out = Vec::new();
    let mut visited = 0;
    while let Some((n, parent, depth)) = todo.pop() {
        visited += 1;
        if visited > 2000 || depth > 32 {
            return Err(bad());
        }
        let node = &json["nodes"][n as usize];
        let m = mul(&parent, &local(node));
        for child in node["children"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            todo.push((child, m, depth + 1));
        }
        let Some(mesh) = node["mesh"].as_u64() else { continue };
        // cermin membalik arah sisi
        let flip = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5]) < 0.0;
        for p in json["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let (_, raw) = elements(&json, bin, &p["attributes"]["POSITION"], |k| (k == 5126).then_some(12)).ok_or_else(bad)?;
            let points: Vec<V> = raw
                .iter()
                .map(|b| {
                    let v = [0, 4, 8].map(|o| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
                    [0, 1, 2].map(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r])
                })
                .collect();
            if points.iter().flatten().any(|x| !x.is_finite()) {
                return Err(bad());
            }
            let ids: Vec<usize> = if p["indices"].is_null() {
                (0..points.len()).collect()
            } else {
                let (_, raw) = elements(&json, bin, &p["indices"], |k| match k { 5121 => Some(1), 5123 => Some(2), 5125 => Some(4), _ => None }).ok_or_else(bad)?;
                raw.iter().map(|b| b.iter().rev().fold(0usize, |a, &x| (a << 8) | x as usize)).collect()
            };
            for t in ids.chunks_exact(3) {
                let mut f = t.iter().map(|&i| points.get(i).copied()).collect::<Option<Vec<V>>>().ok_or_else(bad)?;
                if flip {
                    f.reverse();
                }
                out.push(f);
                if out.len() > MAX_TRIS {
                    return Err(format!("model terlalu besar, maksimal {MAX_TRIS} segitiga"));
                }
            }
        }
    }
    if out.is_empty() { Err("tidak ada segitiga di file GLB".into()) } else { Ok(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Satu segitiga, indeks u16, node digeser dan diperbesar.
    pub fn sample() -> Vec<u8> {
        let json = br#"{"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"scale":[2,2,2],"translation":[1,0,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],"bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}]}"#;
        let mut json = json.to_vec();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut bin: Vec<u8> = [0.0f32, 0., 0., 1., 0., 0., 0., 1., 0.].iter().flat_map(|f| f.to_le_bytes()).collect();
        bin.extend([0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()));
        bin.extend([0, 0]);
        let mut out = b"glTF".to_vec();
        for n in [2u32, (28 + json.len() + bin.len()) as u32, json.len() as u32, 0x4e4f534a] {
            out.extend(n.to_le_bytes());
        }
        out.extend(&json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004e4942u32.to_le_bytes());
        out.extend(bin);
        out
    }

    #[test]
    fn reads_triangle_and_rejects_garbage() {
        let f = faces(&sample()).unwrap();
        assert_eq!(f, vec![vec![[1., 0., 0.], [3., 0., 0.], [1., 2., 0.]]]);
        assert!(faces(b"glTF").is_err());
        assert!(faces(b"bukan").is_err());
        let s = sample();
        for cut in [13, 25, s.len() - 20] {
            assert!(faces(&s[..cut]).is_err());
        }
        assert_eq!(decode_base64(&crate::material::base64(&s)).unwrap(), s);
    }
}
