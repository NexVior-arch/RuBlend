//! Library model CC0 (Quaternius dan Kenney), dibungkus oleh tools/pack-assets.mjs. Lihat ASSETS.md.
use crate::edit::Mesh;
use std::sync::OnceLock;

static PACK: &[u8] = include_bytes!("../assets/models.bin");

struct Entry {
    name: &'static str,
    category: &'static str,
    data: &'static [u8],
}

fn entries() -> &'static [Entry] {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| {
        let len = u32::from_le_bytes([PACK[0], PACK[1], PACK[2], PACK[3]]) as usize;
        let index = std::str::from_utf8(&PACK[4..4 + len]).unwrap_or("");
        let mut at = 4 + len;
        index
            .lines()
            .filter_map(|line| {
                let mut x = line.split(';');
                let (name, category, size) = (x.next()?, x.next()?, x.next()?.parse::<usize>().ok()?);
                let data = PACK.get(at..at + size)?;
                at += size;
                Some(Entry { name, category, data })
            })
            .collect()
    })
}

pub fn names() -> Vec<&'static str> {
    entries().iter().map(|e| e.name).collect()
}

/// "Kategori:a,b,c;Kategori lain:d"
pub fn catalog() -> String {
    let mut groups: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for e in entries() {
        groups.entry(e.category).or_default().push(e.name);
    }
    groups.iter().map(|(c, n)| format!("{c}:{}", n.join(","))).collect::<Vec<_>>().join(";")
}

/// Bagian-bagian model: (warna RGB, mesh).
pub fn parts(name: &str) -> Option<Vec<(u32, Mesh)>> {
    let entry = entries().iter().find(|e| e.name == name)?;
    let data = miniz_oxide::inflate::decompress_to_vec_zlib(entry.data).ok()?;
    let mut at = 1;
    let mut take = |n: usize| {
        let part = data.get(at..at + n)?;
        at += n;
        Some(part)
    };
    let mut out = Vec::new();
    for _ in 0..*data.first()? {
        let h = take(7)?;
        let rgb = u32::from_be_bytes([0, h[0], h[1], h[2]]);
        let (nv, nf) = (u16::from_le_bytes([h[3], h[4]]) as usize, u16::from_le_bytes([h[5], h[6]]) as usize);
        let points = take(nv * 6)?
            .chunks(6)
            .map(|p| [0, 2, 4].map(|o| i16::from_le_bytes([p[o], p[o + 1]]) as f32 / 1000.0))
            .collect();
        let ids: Vec<usize> = take(nf * 6)?.chunks(2).map(|i| u16::from_le_bytes([i[0], i[1]]) as usize).collect();
        if ids.iter().any(|&i| i >= nv) {
            return None;
        }
        out.push((rgb, Mesh { points, faces: ids.chunks(3).map(<[usize]>::to_vec).collect() }));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_model_loads() {
        let names = super::names();
        assert!(names.len() > 200);
        for n in names {
            let parts = super::parts(n).unwrap_or_else(|| panic!("{n}"));
            assert!(!parts.is_empty() && parts.iter().all(|p| !p.1.faces.is_empty()), "{n}");
        }
        for c in super::catalog().split(';') {
            assert!(c.contains(':'));
        }
    }
}
