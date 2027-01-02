//! Edit mode: operasi sisi pada mesh "x y z ...|a b c,d e f g".
type V = [f32; 3];

pub const OPS: [&str; 6] = ["extrude", "inset", "move", "scale", "subdivide", "delete"];
pub const MAX_FACES: usize = 5000;

pub struct Mesh {
    pub points: Vec<V>,
    pub faces: Vec<Vec<usize>>,
}

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mix(a: V, b: V, t: f32) -> V {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// Normal Newell (panjang 1) untuk urutan titik berlawanan jarum jam.
pub fn normal(points: &[V]) -> V {
    let mut n = [0.0f32; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let l = n.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l > 0.0 { n.map(|x| x / l) } else { n }
}

impl Mesh {
    pub fn parse(data: &str) -> Option<Mesh> {
        let (coords, list) = data.split_once('|')?;
        let c: Vec<f32> = coords.split_whitespace().map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let points: Vec<V> = c.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
        let faces = list
            .split(',')
            .filter(|f| !f.is_empty())
            .map(|f| f.split_whitespace().map(|i| i.parse().ok().filter(|&i: &usize| i < points.len())).collect())
            .collect::<Option<Vec<Vec<usize>>>>()?;
        Some(Mesh { points, faces })
    }

    pub fn write(&self) -> String {
        let coords: Vec<String> = self.points.iter().flatten().map(|x| format!("{x:.4}")).collect();
        let faces: Vec<String> = self.faces.iter().map(|f| f.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")).collect();
        format!("{}|{}", coords.join(" "), faces.join(","))
    }

    /// Dari daftar sisi lepas: titik yang berimpit disatukan.
    pub fn weld(list: Vec<Vec<V>>) -> Mesh {
        let mut mesh = Mesh { points: Vec::new(), faces: Vec::new() };
        let mut seen = std::collections::HashMap::new();
        for face in list {
            let mut ids: Vec<usize> = Vec::new();
            for p in face {
                let key = p.map(|x| (x * 1000.0).round() as i64);
                let id = *seen.entry(key).or_insert_with(|| {
                    mesh.points.push(p);
                    mesh.points.len() - 1
                });
                if ids.last() != Some(&id) {
                    ids.push(id);
                }
            }
            if ids.len() > 1 && ids.first() == ids.last() {
                ids.pop();
            }
            if ids.len() >= 3 {
                mesh.faces.push(ids);
            }
        }
        mesh
    }

    fn corners(&self, f: usize) -> Vec<V> {
        self.faces[f].iter().map(|&i| self.points[i]).collect()
    }

    /// Sisi baru di dalam/di atas sisi lama; sisi lama diganti dinding. Sisi `f` tetap tutupnya.
    fn ring(&mut self, f: usize, map: impl Fn(V) -> V) {
        let old = self.faces[f].clone();
        let new: Vec<usize> = old
            .iter()
            .map(|&i| {
                self.points.push(map(self.points[i]));
                self.points.len() - 1
            })
            .collect();
        for k in 0..old.len() {
            let j = (k + 1) % old.len();
            self.faces.push(vec![old[k], old[j], new[j], new[k]]);
        }
        self.faces[f] = new;
    }

    pub fn move_points(&mut self, ids: &[usize], by: V) -> Result<(), String> {
        if ids.iter().any(|&i| i >= self.points.len()) {
            return Err("titik tidak ada".into());
        }
        if by.iter().any(|x| !x.is_finite()) {
            return Err("angka tidak valid".into());
        }
        for &i in ids {
            self.points[i] = add(self.points[i], by);
        }
        Ok(())
    }

    /// Potongan melingkar lewat deretan sisi empat, mulai dari garis a-b.
    pub fn loop_cut(&mut self, a: usize, b: usize) -> Result<(), String> {
        let key = |x: usize, y: usize| (x.min(y), x.max(y));
        let has = |f: &[usize], e: (usize, usize)| (0..f.len()).find(|&i| key(f[i], f[(i + 1) % f.len()]) == e);
        if !self.faces.iter().any(|f| has(f, key(a, b)).is_some()) {
            return Err("garis tidak ada".into());
        }
        let mut cut: Vec<(usize, usize)> = vec![key(a, b)]; // garis yang dipotong
        let mut split: Vec<(usize, usize)> = Vec::new(); // (sisi, posisi garis masuk)
        let mut todo = vec![key(a, b)];
        while let Some(e) = todo.pop() {
            for (n, f) in self.faces.iter().enumerate() {
                if f.len() != 4 || split.iter().any(|s| s.0 == n) {
                    continue;
                }
                let Some(i) = has(f, e) else { continue };
                split.push((n, i));
                let other = key(f[(i + 2) % 4], f[(i + 3) % 4]);
                if !cut.contains(&other) {
                    cut.push(other);
                    todo.push(other);
                }
            }
        }
        if split.is_empty() {
            return Err("loop cut butuh sisi empat".into());
        }
        if self.faces.len() + split.len() > MAX_FACES {
            return Err(format!("maksimal {MAX_FACES} sisi"));
        }
        let base = self.points.len();
        for &(x, y) in &cut {
            self.points.push(mix(self.points[x], self.points[y], 0.5));
        }
        let mid = |x: usize, y: usize| base + cut.iter().position(|&e| e == key(x, y)).unwrap_or(0);
        for &(n, i) in &split {
            let p: Vec<usize> = (0..4).map(|k| self.faces[n][(i + k) % 4]).collect();
            let (m1, m2) = (mid(p[0], p[1]), mid(p[2], p[3]));
            self.faces[n] = vec![p[0], m1, m2, p[3]];
            self.faces.push(vec![m1, p[1], p[2], m2]);
        }
        // sisi lain yang menyentuh garis terpotong ikut memakai titik tengah
        for (k, &e) in cut.iter().enumerate() {
            for f in self.faces.iter_mut() {
                if let Some(i) = has(f, e) {
                    f.insert(i + 1, base + k);
                }
            }
        }
        Ok(())
    }

    /// Satukan titik-titik ke tengahnya.
    pub fn merge(&mut self, ids: &[usize]) -> Result<(), String> {
        if ids.len() < 2 || ids.iter().any(|&i| i >= self.points.len()) {
            return Err("pilih minimal 2 titik".into());
        }
        let center = ids.iter().fold([0.0; 3], |c, &i| add(c, self.points[i].map(|v| v / ids.len() as f32)));
        self.points[ids[0]] = center;
        let list: Vec<Vec<V>> = self
            .faces
            .iter()
            .map(|f| f.iter().map(|&i| self.points[if ids.contains(&i) { ids[0] } else { i }]).collect())
            .collect();
        let next = Mesh::weld(list);
        if next.faces.is_empty() {
            return Err("mesh jadi kosong".into());
        }
        *self = next;
        Ok(())
    }

    /// Buat sisi dari titik terpilih, diurutkan melingkar dan menghadap keluar.
    pub fn fill(&mut self, ids: &[usize]) -> Result<(), String> {
        if ids.len() < 3 || ids.len() > 64 || ids.iter().any(|&i| i >= self.points.len()) {
            return Err("pilih 3 sampai 64 titik".into());
        }
        let mean = |list: &mut dyn Iterator<Item = V>| {
            let (mut c, mut n) = ([0.0; 3], 0.0);
            for p in list {
                c = add(c, p);
                n += 1.0;
            }
            c.map(|v: f32| v / n)
        };
        let center = mean(&mut ids.iter().map(|&i| self.points[i]));
        let all = mean(&mut self.points.iter().copied());
        let d = |i: usize| [0, 1, 2].map(|k| self.points[i][k] - center[k]);
        let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: V, b: V| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let u = d(ids[0]);
        let mut n = ids.iter().map(|&i| cross(u, d(i))).max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b))).unwrap_or([0.0; 3]);
        if dot(n, n) < 1e-10 {
            return Err("titik segaris, tidak bisa jadi sisi".into());
        }
        if dot(n, [0, 1, 2].map(|k| center[k] - all[k])) < 0.0 {
            n = n.map(|v| -v);
        }
        let l = dot(n, n).sqrt();
        let v = cross(n.map(|x| x / l), u);
        let mut face = ids.to_vec();
        face.sort_by(|&a, &b| dot(d(a), v).atan2(dot(d(a), u)).total_cmp(&dot(d(b), v).atan2(dot(d(b), u))));
        if self.faces.len() >= MAX_FACES {
            return Err(format!("maksimal {MAX_FACES} sisi"));
        }
        self.faces.push(face);
        Ok(())
    }

    pub fn apply(&mut self, op: &str, f: usize, x: f32) -> Result<(), String> {
        if f >= self.faces.len() {
            return Err("sisi tidak ada".into());
        }
        if !x.is_finite() {
            return Err("angka tidak valid".into());
        }
        let corners = self.corners(f);
        let n = normal(&corners);
        let center = corners.iter().fold([0.0; 3], |c, &p| add(c, p.map(|v| v / corners.len() as f32)));
        let along = n.map(|v| v * x);
        match op {
            "extrude" => self.ring(f, |p| add(p, along)),
            "inset" => {
                if !(0.01..=0.95).contains(&x) {
                    return Err("inset harus 0.01 sampai 0.95".into());
                }
                self.ring(f, |p| mix(p, center, x));
            }
            "move" => {
                for &i in &self.faces[f] {
                    self.points[i] = add(self.points[i], along);
                }
            }
            "scale" => {
                if x <= 0.0 {
                    return Err("skala harus lebih dari 0".into());
                }
                for &i in &self.faces[f] {
                    self.points[i] = mix(center, self.points[i], x);
                }
            }
            "subdivide" => {
                let old = self.faces[f].clone();
                let base = self.points.len();
                for k in 0..corners.len() {
                    self.points.push(mix(corners[k], corners[(k + 1) % corners.len()], 0.5));
                }
                self.points.push(center);
                let mid = self.points.len() - 1;
                for k in 0..old.len() {
                    let before = base + (k + old.len() - 1) % old.len();
                    let part = vec![old[k], base + k, mid, before];
                    if k == 0 { self.faces[f] = part } else { self.faces.push(part) }
                }
                // sisi tetangga ikut memakai titik tengah supaya tidak ada celah
                for k in 0..old.len() {
                    let (a, b) = (old[k], old[(k + 1) % old.len()]);
                    for face in self.faces.iter_mut() {
                        if let Some(at) = (0..face.len()).find(|&i| face[i] == b && face[(i + 1) % face.len()] == a) {
                            face.insert(at + 1, base + k);
                        }
                    }
                }
            }
            "delete" => {
                if self.faces.len() == 1 {
                    return Err("sisi terakhir: hapus objeknya saja".into());
                }
                self.faces.remove(f);
            }
            _ => return Err(format!("operasi: {}", OPS.join(", "))),
        }
        if self.faces.len() > MAX_FACES {
            return Err(format!("maksimal {MAX_FACES} sisi"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_cut_and_vertex() {
        let mut m = Mesh::weld(crate::render::outward(0));
        let (a, b) = (m.faces[1][0], m.faces[1][3]);
        m.loop_cut(a, b).unwrap();
        assert_eq!((m.points.len(), m.faces.len()), (12, 10));
        assert!(m.faces.iter().all(|f| f.len() == 4));
        m.move_points(&[0], [0.0, 1.0, 0.0]).unwrap();
        assert!(m.move_points(&[99], [0.0; 3]).is_err());
        assert!(m.loop_cut(0, 99).is_err());
    }

    #[test]
    fn merge_and_fill() {
        let mut m = Mesh::weld(crate::render::outward(0));
        let top = m.faces[1].clone();
        m.apply("delete", 1, 0.0).unwrap();
        m.fill(&[top[0], top[2], top[1], top[3]]).unwrap();
        let n = normal(&m.corners(5));
        assert!(n[2] > 0.99, "{n:?}");
        m.merge(&m.faces[5].clone()).unwrap();
        assert_eq!((m.points.len(), m.faces.len()), (5, 5));
        assert!(m.merge(&[0]).is_err());
        assert!(m.fill(&[0, 1]).is_err());
    }

    #[test]
    fn cube_face_ops() {
        let mut m = Mesh::weld(crate::render::outward(0));
        assert_eq!((m.points.len(), m.faces.len()), (8, 6));
        for f in 0..6 {
            let c = m.corners(f);
            let n = normal(&c);
            assert!((0..3).map(|k| n[k] * c[0][k]).sum::<f32>() > 0.0, "sisi {f} menghadap dalam");
        }
        m.apply("extrude", 1, 1.0).unwrap();
        assert_eq!((m.points.len(), m.faces.len()), (12, 10));
        assert!(m.corners(1).iter().all(|p| (p[2] - 2.0).abs() < 1e-4));
        m.apply("inset", 1, 0.5).unwrap();
        m.apply("subdivide", 1, 0.0).unwrap();
        assert!(m.apply("inset", 1, 2.0).is_err());
        assert!(m.apply("extrude", 999, 1.0).is_err());
        assert_eq!(Mesh::parse(&m.write()).unwrap().faces, m.faces);
    }
}

impl Mesh {
    /// Catmull-Clark (algoritma publik 1978): tiap sisi jadi beberapa quad yang lebih halus.
    pub fn subdivide(&mut self) -> Result<(), String> {
        use std::collections::BTreeMap;
        if self.faces.iter().map(Vec::len).sum::<usize>() > 20_000 {
            return Err("mesh terlalu padat untuk di-subdivide".into());
        }
        let mean = |list: &[V]| -> V { std::array::from_fn(|k| list.iter().map(|p| p[k]).sum::<f32>() / list.len() as f32) };
        let centers: Vec<V> = self.faces.iter().map(|f| mean(&f.iter().map(|&i| self.points[i]).collect::<Vec<_>>())).collect();
        let key = |a: usize, b: usize| (a.min(b), a.max(b));
        let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        let mut around = vec![Vec::new(); self.points.len()];
        for (n, f) in self.faces.iter().enumerate() {
            for (j, &a) in f.iter().enumerate() {
                edges.entry(key(a, f[(j + 1) % f.len()])).or_default().push(n);
                around[a].push(n);
            }
        }
        // titik sudut lama digeser
        let mut points: Vec<V> = (0..self.points.len()).map(|v| {
            let old = self.points[v];
            let touching: Vec<(&(usize, usize), &Vec<usize>)> = edges.iter().filter(|(e, _)| e.0 == v || e.1 == v).collect();
            let other = |e: &(usize, usize)| self.points[if e.0 == v { e.1 } else { e.0 }];
            let border: Vec<V> = touching.iter().filter(|(_, f)| f.len() < 2).map(|(e, _)| other(e)).collect();
            if border.len() == 2 {
                return std::array::from_fn(|k| (border[0][k] + border[1][k] + 6.0 * old[k]) / 8.0);
            }
            let n = around[v].len() as f32;
            if !border.is_empty() || n < 3.0 {
                return old;
            }
            let f = mean(&around[v].iter().map(|&i| centers[i]).collect::<Vec<_>>());
            let r = mean(&touching.iter().map(|(e, _)| mean(&[old, other(e)])).collect::<Vec<_>>());
            std::array::from_fn(|k| (f[k] + 2.0 * r[k] + (n - 3.0) * old[k]) / n)
        }).collect();
        let face_base = points.len();
        points.extend(&centers);
        let mut mid = BTreeMap::new();
        for (e, f) in &edges {
            let mut list = vec![self.points[e.0], self.points[e.1]];
            if f.len() == 2 {
                list.extend(f.iter().map(|&i| centers[i]));
            }
            mid.insert(*e, points.len());
            points.push(mean(&list));
        }
        self.faces = self.faces.iter().enumerate().flat_map(|(n, f)| {
            let len = f.len();
            (0..len).map(|j| vec![f[j], mid[&key(f[j], f[(j + 1) % len])], face_base + n, mid[&key(f[(j + len - 1) % len], f[j])]]).collect::<Vec<_>>()
        }).collect();
        self.points = points;
        Ok(())
    }
}

#[cfg(test)]
mod subdivide_tests {
    #[test]
    fn cube_becomes_rounder() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        s.to_mesh(0).unwrap();
        s.subdivide(0, 1).unwrap();
        let line = s.save().lines().nth(1).unwrap().to_string();
        let m = super::Mesh::parse(line.split(';').nth(10).unwrap()).unwrap();
        assert_eq!((m.faces.len(), m.points.len()), (24, 26));
    }
}

impl Mesh {
    /// Permukaan jadi kasar/penyok: geser tiap titik secara acak (hasil tetap sama tiap kali).
    pub fn roughen(&mut self, amount: f32) {
        for (i, p) in self.points.iter_mut().enumerate() {
            for (k, x) in p.iter_mut().enumerate() {
                let h = ((i * 3 + k) as u32).wrapping_mul(0x9E37_79B1).wrapping_mul(0x85EB_CA6B) >> 16;
                *x += (h as f32 / 65535.0 - 0.5) * amount;
            }
        }
    }

    /// Kurangi polygon: titik dalam satu sel berukuran `cell` digabung.
    pub fn simplify(&mut self, cell: f32) -> Result<(), String> {
        let mut seen = std::collections::BTreeMap::new();
        let mut points = Vec::new();
        let map: Vec<usize> = self.points.iter().map(|p| {
            *seen.entry(p.map(|x| (x / cell).round() as i64)).or_insert_with(|| {
                points.push(*p);
                points.len() - 1
            })
        }).collect();
        let faces: Vec<Vec<usize>> = self.faces.iter().filter_map(|f| {
            let mut out: Vec<usize> = Vec::new();
            for &i in f {
                if !out.contains(&map[i]) {
                    out.push(map[i]);
                }
            }
            (out.len() >= 3).then_some(out)
        }).collect();
        if faces.len() < 4 {
            return Err("terlalu disederhanakan, kecilkan nilainya".into());
        }
        self.points = points;
        self.faces = faces;
        Ok(())
    }
}
