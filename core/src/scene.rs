const TYPES: [&str; 12] = ["Cube", "Sphere", "Cylinder", "Cone", "Torus", "Plane", "Sun", "Camera", "Mesh", "Bone", "Lamp", "Particle"];
const MAX_BONES: usize = 2000;
const MESH_FACES: usize = 5000;
const UNDO_LIMIT: usize = 50;

/// Satu objek = satu baris .m3d. Kolom yang tidak diubah disimpan apa adanya.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    fields: Vec<String>,
}

#[derive(Default)]
pub struct Scene {
    id: String,
    end: u32,
    samples: u32,
    count: u32,
    pub objects: Vec<Object>,
    undo: Vec<Vec<Object>>,
    redo: Vec<Vec<Object>>,
    /// Material simpanan pengguna: "nama|rgb|rough|metal|tekstur" per baris.
    saved: Vec<String>,
    store: Option<std::path::PathBuf>,
}

fn key(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn floats(s: &str) -> Option<[f32; 9]> {
    let mut out = [0.0; 9];
    let mut parts = s.split(',');
    for v in out.iter_mut() {
        *v = parts.next()?.trim().parse::<f32>().ok().filter(|f| f.is_finite())?;
    }
    Some(out)
}

fn join(v: &[f32; 9]) -> String {
    v.iter().map(|f| format!("{f:?},")).collect()
}

impl Object {
    fn parse(line: &str) -> Option<Self> {
        let fields: Vec<String> = line.split(';').map(String::from).collect();
        if fields.len() < 7 || fields[0].parse::<usize>().ok()? >= TYPES.len() {
            return None;
        }
        floats(&fields[5])?;
        Some(Object { fields })
    }
    pub fn name(&self) -> &str {
        &self.fields[1]
    }
    pub fn keys(&self) -> Vec<crate::rig::Key> {
        crate::rig::parse_keys(&self.fields[6])
    }

    pub fn mesh_data(&self) -> Option<&str> {
        self.fields.get(10).map(String::as_str)
    }

    pub fn transform(&self) -> [f32; 9] {
        floats(&self.fields[5]).unwrap_or([0., 0., 0., 0., 0., 0., 1., 1., 1.])
    }
}

impl Scene {
    pub fn new() -> Self {
        Scene { end: 120, samples: 64, ..Default::default() }
    }

    /// Scene lama tidak berubah kalau file rusak.
    pub fn load(&mut self, data: &str) -> Result<(), String> {
        let mut lines = data.lines();
        let head: Vec<u32> = lines
            .next()
            .ok_or("file kosong")?
            .split(',')
            .map(|s| s.trim().parse::<u32>().map_err(|_| "ini bukan project .m3d".to_string()))
            .collect::<Result<_, _>>()?;
        let mut objects = Vec::new();
        for (i, line) in lines.enumerate().filter(|(_, l)| !l.is_empty()) {
            objects.push(Object::parse(line).ok_or(format!("baris {} rusak", i + 2))?);
        }
        self.count = head[0];
        self.end = head.get(1).copied().unwrap_or(120);
        self.samples = head.get(2).copied().unwrap_or(64);
        self.objects = objects;
        self.id.clear();
        self.undo.clear();
        self.redo.clear();
        Ok(())
    }

    pub fn save(&self) -> String {
        let mut s = format!("{},{},{}\n", self.count, self.end, self.samples);
        for o in &self.objects {
            s.push_str(&o.fields.join(";"));
            s.push('\n');
        }
        s
    }

    fn remember(&mut self) {
        self.undo.push(self.objects.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn add(&mut self, kind: usize) -> Result<usize, String> {
        let base = *TYPES.get(kind).filter(|_| kind < 8 || kind == 10 || kind == 11).ok_or("tipe objek tidak dikenal")?;
        self.remember();
        self.count = self.count.saturating_add(1);
        let line = format!(
            "{kind};{base}.{:03};{};0.5;0.0;{};;0;;,1.0,0.0,1,2.5,0",
            self.count,
            0xffb8b8b8u32 as i32,
            join(&[0., 0., 0., 0., 0., 0., 1., 1., 1.])
        );
        self.objects.push(Object::parse(&line).ok_or("gagal membuat objek")?);
        Ok(self.objects.len() - 1)
    }

    /// Titik balik untuk batch.
    pub fn checkpoint(&self) -> (Vec<Object>, usize, u32) {
        (self.objects.clone(), self.undo.len(), self.count)
    }

    /// Gabungkan semua langkah sejak checkpoint jadi satu undo.
    pub fn commit(&mut self, (objects, depth, _): (Vec<Object>, usize, u32)) {
        if objects != self.objects {
            self.undo.truncate(depth.min(self.undo.len()));
            self.undo.push(objects);
            self.redo.clear();
        }
    }

    pub fn rollback(&mut self, (objects, depth, count): (Vec<Object>, usize, u32)) {
        self.objects = objects;
        self.undo.truncate(depth.min(self.undo.len()));
        self.count = count;
    }

    /// Array sepanjang X dan cermin X, format sama dengan editor lama.
    pub fn set_modifier(&mut self, i: usize, array: u32, gap: f32, mirror: bool) -> Result<(), String> {
        self.check(i)?;
        if !gap.is_finite() {
            return Err("angka tidak valid".into());
        }
        self.remember();
        self.set_extra(i, 3, array.clamp(1, 10).to_string());
        self.set_extra(i, 4, format!("{:?}", gap.clamp(0.1, 20.0)));
        self.set_extra(i, 5, if mirror { "1" } else { "0" }.to_string());
        Ok(())
    }

    /// Hanya bentuk (v dan f) yang dibaca. Model dipusatkan, ditaruh di lantai, ukuran terbesar 3.
    pub fn import_obj(&mut self, name: &str, text: &str) -> Result<usize, String> {
        let mut points: Vec<[f32; 3]> = Vec::new();
        let mut faces: Vec<Vec<usize>> = Vec::new();
        // bagian "o"/"g": (nama, sisi pertama)
        let mut parts: Vec<(String, usize)> = Vec::new();
        for line in text.lines() {
            let mut w = line.split_whitespace();
            match w.next() {
                Some("v") => {
                    let p: Vec<f32> = w.take(3).filter_map(|x| x.parse().ok()).filter(|x: &f32| x.is_finite()).collect();
                    points.push(p.try_into().map_err(|_| "titik rusak".to_string())?);
                }
                Some("f") => {
                    let face = w
                        .map(|x| {
                            let n: i64 = x.split('/').next().unwrap_or("").parse().ok()?;
                            let at = if n < 0 { points.len() as i64 + n } else { n - 1 };
                            usize::try_from(at).ok().filter(|&a| a < points.len())
                        })
                        .collect::<Option<Vec<_>>>()
                        .ok_or("sisi rusak")?;
                    if face.len() > 64 {
                        return Err("sisi dengan lebih dari 64 titik belum didukung".into());
                    }
                    if face.len() >= 3 {
                        faces.push(face);
                    }
                }
                Some("o") | Some("g") => {
                    let name = w.collect::<Vec<_>>().join(" ");
                    match parts.last_mut() {
                        Some(last) if last.1 == faces.len() => last.0 = name,
                        _ => parts.push((name, faces.len())),
                    }
                }
                _ => {}
            }
            if faces.len() > MESH_FACES || points.len() > MESH_FACES * 4 {
                return Err(format!("model terlalu besar, maksimal {MESH_FACES} sisi"));
            }
        }
        if faces.is_empty() {
            return Err("tidak ada sisi di file OBJ".into());
        }
        parts.retain(|p| p.1 < faces.len());
        if parts.len() < 2 || parts.len() > 200 {
            return self.insert_mesh(name, &points, &faces);
        }
        if parts[0].1 > 0 {
            parts.insert(0, ("bagian".into(), 0));
        }
        self.insert_parts(name, &points, &faces, &parts)
    }

    /// Satu objek per bagian, posisi relatifnya tetap, semua dalam satu grup.
    fn insert_parts(&mut self, name: &str, points: &[[f32; 3]], faces: &[Vec<usize>], parts: &[(String, usize)]) -> Result<usize, String> {
        let first = self.insert_mesh(name, points, faces)?;
        let whole = self.objects.remove(first);
        let mesh = crate::edit::Mesh::parse(whole.mesh_data().unwrap_or("")).ok_or("gagal membaca mesh")?;
        let group = whole.fields[1].clone();
        for (n, (part, from)) in parts.iter().enumerate() {
            let to = parts.get(n + 1).map_or(mesh.faces.len(), |p| p.1);
            let list = mesh.faces[*from..to].iter().map(|f| f.iter().map(|&i| mesh.points[i]).collect()).collect();
            let piece = crate::edit::Mesh::weld(list);
            if piece.faces.is_empty() {
                continue;
            }
            let clean: String = part.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(24).collect();
            let mut o = whole.clone();
            o.fields[1] = format!("{}.{n}", if clean.trim().is_empty() { "bagian" } else { clean.trim() });
            o.fields[8] = group.clone();
            o.fields[10] = piece.write();
            self.objects.push(o);
        }
        Ok(first)
    }

    pub fn import_glb(&mut self, name: &str, base64: &str) -> Result<usize, String> {
        let data = crate::glb::decode_base64(base64).ok_or("data file rusak")?;
        let mesh = crate::edit::Mesh::weld(crate::glb::faces(&data)?);
        if mesh.faces.is_empty() {
            return Err("tidak ada sisi yang valid".into());
        }
        self.insert_mesh(name, &mesh.points, &mesh.faces)
    }

    /// Model dipusatkan, ditaruh di lantai, ukuran terbesar 3.
    fn insert_mesh(&mut self, name: &str, points: &[[f32; 3]], faces: &[Vec<usize>]) -> Result<usize, String> {
        let (mut lo, mut hi) = (points[0], points[0]);
        for p in points {
            (0..3).for_each(|k| {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            });
        }
        let size = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
        if !(size > 0.0 && size.is_finite()) {
            return Err("ukuran model tidak valid".into());
        }
        let coords: Vec<String> = points
            .iter()
            .flat_map(|p| [p[0] - (lo[0] + hi[0]) / 2.0, p[1] - lo[1], p[2] - (lo[2] + hi[2]) / 2.0])
            .map(|x| format!("{:.4}", x * 3.0 / size))
            .collect();
        let list: Vec<String> = faces.iter().map(|f| f.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")).collect();
        let name: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(24).collect();
        let name = if name.trim().is_empty() { "Mesh".to_string() } else { name.trim().to_string() };
        self.remember();
        self.count = self.count.saturating_add(1);
        let line = format!(
            "8;{name}.{:03};{};0.5;0.0;{};;0;;,1.0,0.0,1,2.5,0;{}|{}",
            self.count,
            0xffb8b8b8u32 as i32,
            join(&[0., 0., 0., 0., 0., 0., 1., 1., 1.]),
            coords.join(" "),
            list.join(",")
        );
        self.objects.push(Object::parse(&line).ok_or("gagal membuat objek")?);
        Ok(self.objects.len() - 1)
    }

    /// Ubah bentuk dasar jadi mesh yang bisa diedit.
    pub fn to_mesh(&mut self, i: usize) -> Result<(), String> {
        self.check(i)?;
        let kind: usize = self.objects[i].fields[0].parse().map_err(|_| "tipe salah")?;
        match kind {
            8 => Ok(()),
            0..=5 => {
                let data = crate::edit::Mesh::weld(crate::render::outward(kind)).write();
                self.remember();
                let f = &mut self.objects[i].fields;
                while f.len() < 10 {
                    f.push(String::new());
                }
                // kolom 11 (ikatan tulang) dipertahankan
                if f.len() > 10 {
                    f[10] = data;
                } else {
                    f.push(data);
                }
                f[0] = "8".into();
                Ok(())
            }
            _ => Err("lampu dan kamera tidak punya mesh".into()),
        }
    }

    pub fn edit_face(&mut self, i: usize, op: &str, face: usize, x: f32) -> Result<(), String> {
        self.with_mesh(i, |m| m.apply(op, face, x))
    }

    fn with_mesh(&mut self, i: usize, change: impl FnOnce(&mut crate::edit::Mesh) -> Result<(), String>) -> Result<(), String> {
        self.check(i)?;
        let data = self.objects[i].fields.get(10).filter(|_| self.objects[i].fields[0] == "8").ok_or("ubah dulu jadi mesh")?;
        let mut mesh = crate::edit::Mesh::parse(data).ok_or("data mesh rusak")?;
        change(&mut mesh)?;
        self.remember();
        self.objects[i].fields[10] = mesh.write();
        Ok(())
    }

    pub fn subdivide(&mut self, i: usize, levels: usize) -> Result<(), String> {
        self.with_mesh(i, |m| (0..levels.clamp(1, 3)).try_for_each(|_| m.subdivide()))
    }

    pub fn roughen(&mut self, i: usize, amount: f32) -> Result<(), String> {
        self.with_mesh(i, |m| { m.roughen(amount); Ok(()) })
    }

    pub fn simplify(&mut self, i: usize, cell: f32) -> Result<(), String> {
        self.with_mesh(i, |m| m.simplify(cell))
    }

    pub fn field(&self, i: usize, n: usize) -> Result<String, String> {
        self.check(i)?;
        Ok(self.objects[i].fields.get(n).cloned().unwrap_or_default())
    }

    pub fn set_field(&mut self, i: usize, n: usize, value: String) -> Result<(), String> {
        self.check(i)?;
        self.remember();
        let fields = &mut self.objects[i].fields;
        if fields.len() <= n {
            fields.resize(n + 1, String::new());
        }
        fields[n] = value;
        Ok(())
    }

    pub fn move_points(&mut self, i: usize, ids: &[usize], by: [f32; 3]) -> Result<(), String> {
        self.with_mesh(i, |m| m.move_points(ids, by))
    }

    pub fn loop_cut(&mut self, i: usize, a: usize, b: usize) -> Result<(), String> {
        self.with_mesh(i, |m| m.loop_cut(a, b))
    }

    pub fn join_points(&mut self, i: usize, ids: &[usize], fill: bool) -> Result<(), String> {
        self.with_mesh(i, |m| if fill { m.fill(ids) } else { m.merge(ids) })
    }

    pub fn bones(&self) -> Vec<crate::rig::Bone> {
        self.objects.iter().filter(|o| o.fields[0] == "9").filter_map(|o| crate::rig::Bone::parse(&o.fields[1], o.fields.get(10)?, o.transform())).collect()
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.objects.iter().position(|o| o.fields[0] == "9" && o.fields[1] == name)
    }

    /// Tambah banyak tulang sekaligus: (nama, induk, pangkal, ujung). Satu kali undo.
    pub fn add_bones(&mut self, list: &[(String, String, [f32; 3], [f32; 3])]) -> Result<usize, String> {
        let clean = |s: &str| s.chars().filter(|c| c.is_alphanumeric() || " -_.".contains(*c)).take(40).collect::<String>().trim().to_string();
        let mut names: Vec<String> = self.bones().into_iter().map(|b| b.name).collect();
        if list.is_empty() || names.len() + list.len() > MAX_BONES {
            return Err(format!("1 sampai {MAX_BONES} tulang"));
        }
        let mut made = Vec::new();
        for (name, parent, head, tail) in list {
            let (name, parent) = (clean(name), clean(parent));
            if name.is_empty() || names.contains(&name) {
                return Err(format!("nama tulang kosong atau dobel: {name}"));
            }
            if !parent.is_empty() && !names.contains(&parent) && !list.iter().any(|b| clean(&b.0) == parent) {
                return Err(format!("induk tidak ada: {parent}"));
            }
            if head.iter().chain(tail).any(|x| !x.is_finite()) {
                return Err("angka tidak valid".into());
            }
            let text = |p: &[f32; 3]| format!("{} {} {}", p[0], p[1], p[2]);
            let line = format!("9;{name};-1;0.5;0.0;{};;0;;,1.0,0.0,1,2.5,0;{parent}|{}|{}", join(&[0., 0., 0., 0., 0., 0., 1., 1., 1.]), text(head), text(tail));
            made.push(Object::parse(&line).ok_or("gagal membuat tulang")?);
            names.push(name);
        }
        self.remember();
        let first = self.objects.len();
        self.objects.extend(made);
        Ok(first)
    }

    /// Ikatan objek: "" lepas, "b:nama" kaku, "s:a,b" kulit (kosong = semua tulang).
    pub fn bind(&mut self, ids: &[(usize, String)]) -> Result<(), String> {
        let bones = self.bones();
        for (i, spec) in ids {
            self.check(*i)?;
            if matches!(self.objects[*i].fields[0].as_str(), "6" | "7" | "9") {
                return Err("lampu, kamera, dan tulang tidak bisa diikat".into());
            }
            let known = |n: &str| bones.iter().any(|b| b.name == n);
            let ok = spec.is_empty() || spec.strip_prefix("b:").is_some_and(known) || spec.strip_prefix("s:").is_some_and(|l| !bones.is_empty() && l.split(',').all(|n| n.is_empty() || known(n)));
            if !ok {
                return Err(format!("tulang tidak ada: {spec}"));
            }
        }
        self.remember();
        for (i, spec) in ids {
            let f = &mut self.objects[*i].fields;
            while f.len() < 12 {
                f.push(String::new());
            }
            f[11] = spec.clone();
        }
        Ok(())
    }

    /// Ikat kaku tiap objek bentuk ke tulang yang paling dekat dengan pusatnya.
    pub fn auto_bind(&mut self) -> Result<usize, String> {
        let bones = self.bones();
        let mut list = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            if matches!(o.fields[0].as_str(), "6" | "7" | "9") {
                continue;
            }
            let v = o.transform();
            let mut center = [v[0], v[1], v[2]];
            if let Some(m) = o.mesh_data().filter(|_| o.fields[0] == "8").and_then(crate::edit::Mesh::parse) {
                for k in 0..3 {
                    center[k] += m.points.iter().map(|p| p[k] * v[6 + k]).sum::<f32>() / m.points.len().max(1) as f32;
                }
            }
            if let Some(b) = bones.iter().min_by(|a, b| crate::rig::distance(center, a).total_cmp(&crate::rig::distance(center, b))) {
                list.push((i, format!("b:{}", b.name)));
            }
        }
        if list.is_empty() {
            return Err("butuh tulang dan objek".into());
        }
        self.bind(&list)?;
        Ok(list.len())
    }

    /// Keyframe banyak tulang di satu frame: (nama, geser, rotasi). Satu kali undo.
    pub fn pose_bones(&mut self, poses: &[(u32, String, Option<[f32; 3]>, Option<[f32; 3]>)]) -> Result<(), String> {
        if poses.is_empty() {
            return Err("tidak ada pose".into());
        }
        let mark = self.checkpoint();
        for (frame, name, location, rotation) in poses {
            let Some(i) = self.bone_index(name) else {
                self.rollback(mark);
                return Err(format!("tulang tidak ada: {name}"));
            };
            // mulai dari pose yang sudah dianimasikan di frame itu
            let keys = self.objects[i].keys();
            let mut v = crate::rig::sample(&keys, *frame as f32).unwrap_or_else(|| self.objects[i].transform());
            if let Some(l) = location {
                v[0..3].copy_from_slice(l);
            }
            if let Some(r) = rotation {
                v[3..6].copy_from_slice(r);
            }
            let text: Vec<String> = v.iter().map(f32::to_string).collect();
            let done = [format!("set {i} {}", text.join(" ")), format!("key {i} {frame}")].iter().all(|c| self.command(c).starts_with("ok"));
            if !done {
                self.rollback(mark);
                return Err("pose tidak valid".into());
            }
        }
        self.commit(mark);
        Ok(())
    }

    fn group_of(&self, i: usize) -> Result<String, String> {
        self.check(i)?;
        self.objects[i].fields.get(8).filter(|g| !g.is_empty()).cloned().ok_or_else(|| "objek tidak punya grup".into())
    }

    fn members(&self, group: &str) -> Vec<usize> {
        (0..self.objects.len()).filter(|&i| self.objects[i].fields.get(8).is_some_and(|g| g == group)).collect()
    }

    /// Nama kosong = keluar grup.
    pub fn set_group(&mut self, i: usize, name: &str) -> Result<(), String> {
        self.check(i)?;
        let name: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(24).collect();
        self.remember();
        let f = &mut self.objects[i].fields;
        while f.len() < 9 {
            f.push(String::new());
        }
        f[8] = name.trim().to_string();
        Ok(())
    }

    /// Geser dan perbesar grup terhadap pusatnya, termasuk semua keyframe.
    pub fn move_group(&mut self, i: usize, by: [f32; 3], factor: f32) -> Result<(), String> {
        let ids = self.members(&self.group_of(i)?);
        if by.iter().any(|x| !x.is_finite()) || !(factor > 0.0 && factor.is_finite()) {
            return Err("angka tidak valid".into());
        }
        let mut center = [0.0; 3];
        for &n in &ids {
            let v = self.objects[n].transform();
            (0..3).for_each(|k| center[k] += v[k] / ids.len() as f32);
        }
        let apply = |mut v: [f32; 9]| {
            (0..3).for_each(|k| v[k] = center[k] + (v[k] - center[k]) * factor + by[k]);
            (6..9).for_each(|k| v[k] *= factor);
            v
        };
        self.remember();
        for n in ids {
            let v = apply(self.objects[n].transform());
            let f = &mut self.objects[n].fields;
            f[5] = join(&v);
            f[6] = f[6]
                .split('|')
                .filter_map(|k| {
                    let (frame, t) = k.split_once(':')?;
                    Some(format!("{frame}:{}", join(&apply(floats(t)?))))
                })
                .collect::<Vec<_>>()
                .join("|");
        }
        Ok(())
    }

    /// Ubah transform satu model utuh: anggota grup yang transformnya sama ikut.
    /// Grup dengan transform berbeda-beda hanya bisa digeser dan diperbesar bersama.
    pub fn set_model(&mut self, i: usize, v: [f32; 9]) -> Result<(), String> {
        self.check(i)?;
        if v.iter().any(|x| !x.is_finite()) {
            return Err("angka tidak valid".into());
        }
        let old = self.objects[i].transform();
        let same: Vec<usize> = match self.group_of(i) {
            Ok(g) => self.members(&g),
            Err(_) => vec![i],
        };
        if same.iter().all(|&n| self.objects[n].transform() == old) {
            self.remember();
            for n in same {
                self.objects[n].fields[5] = join(&v);
            }
            return Ok(());
        }
        let by = [v[0] - old[0], v[1] - old[1], v[2] - old[2]];
        self.move_group(i, by, if old[6] > 0.0 { v[6] / old[6] } else { 1.0 })
    }

    pub fn delete_group(&mut self, i: usize) -> Result<(), String> {
        let group = self.group_of(i)?;
        self.remember();
        self.objects.retain(|o| o.fields.get(8) != Some(&group));
        Ok(())
    }

    /// Salinan grup digeser 2 satuan; mengembalikan indeks pertama.
    pub fn duplicate_group(&mut self, i: usize) -> Result<usize, String> {
        let group = self.group_of(i)?;
        let ids = self.members(&group);
        self.remember();
        self.count = self.count.saturating_add(1);
        let name = format!("{group} {}", self.count);
        let first = self.objects.len();
        for n in ids {
            let mut o = self.objects[n].clone();
            let mut v = o.transform();
            v[0] += 2.0;
            o.fields[5] = join(&v);
            o.fields[6] = String::new();
            o.fields[8] = name.clone();
            self.objects.push(o);
        }
        Ok(first)
    }

    fn check(&self, i: usize) -> Result<(), String> {
        if i < self.objects.len() { Ok(()) } else { Err("objek tidak ada".into()) }
    }

    /// Menambah aset library sebagai satu grup; satu kali undo menghapus semuanya.
    pub fn add_asset(&mut self, name: &str, at: [f32; 3]) -> Result<Vec<usize>, String> {
        let parts = crate::library::parts(name).ok_or("aset tidak ada; lihat daftar library")?;
        if at.iter().any(|f| !f.is_finite()) {
            return Err("angka tidak valid".into());
        }
        self.remember();
        self.count = self.count.saturating_add(1);
        let group = format!("{name}_{}", self.count);
        let mut ids = Vec::new();
        for (n, (rgb, mesh)) in parts.iter().enumerate() {
            let line = format!(
                "8;{group}.{n};{};0.7;0.0;{};;0;{group};,1.0,0.0,1,2.5,0;{}",
                (0xff00_0000u32 | rgb) as i32,
                join(&[at[0], at[1], at[2], 0., 0., 0., 1., 1., 1.]),
                mesh.write()
            );
            self.objects.push(Object::parse(&line).ok_or("gagal membuat aset")?);
            ids.push(self.objects.len() - 1);
        }
        Ok(ids)
    }

    /// Kolom ke-10 (.m3d): "tekstur,tiling,emit,array,jarak,mirror".
    fn set_extra(&mut self, i: usize, at: usize, value: String) {
        let f = &mut self.objects[i].fields;
        while f.len() < 10 {
            f.push(String::new());
        }
        let mut x: Vec<String> = f[9].split(',').map(String::from).collect();
        if x.len() < 6 {
            x = ["", "1.0", "0.0", "1", "2.5", "0"].map(String::from).to_vec();
        }
        x[at] = value;
        f[9] = x.join(",");
    }

    pub fn apply_preset(&mut self, i: usize, name: &str) -> Result<(), String> {
        self.check(i)?;
        let k = key(name);
        let preset = crate::material::presets()
            .into_iter()
            .find(|p| key(p.0) == k)
            .map(|(_, rgb, rough, metal, tex)| (rgb, rough, metal, tex.to_string()));
        let (rgb, rough, metal, tex) = preset
            .or_else(|| {
                let line = self.saved.iter().find(|l| l.split('|').next().is_some_and(|n| key(n) == k))?;
                let x: Vec<&str> = line.split('|').collect();
                Some((x.get(1)?.parse().ok()?, x.get(2)?.parse().ok()?, x.get(3)?.parse().ok()?, x.get(4)?.to_string()))
            })
            .ok_or("material tidak ada")?;
        self.set_material(i, (0xff00_0000u32 | rgb) as i32, rough, metal)?;
        self.set_extra(i, 0, tex);
        Ok(())
    }

    /// Tekstur baru pada objek; satu kali undo mengembalikan material lama.
    pub fn create_texture(&mut self, i: usize, id: &str, rough: f32, metal: f32) -> Result<(), String> {
        self.check(i)?;
        if crate::material::bmp(id).is_none() {
            return Err("pola, warna (RRGGBB) atau skala (1-32) salah".into());
        }
        self.set_material(i, -1, rough, metal)?;
        self.set_extra(i, 0, id.to_string());
        Ok(())
    }

    /// File tempat material simpanan.
    pub fn set_store(&mut self, path: &str) {
        let path = std::path::PathBuf::from(path);
        if let Ok(text) = std::fs::read_to_string(&path) {
            self.saved = text.lines().map(String::from).collect();
        }
        self.store = Some(path);
    }

    pub fn saved_materials(&self) -> Vec<String> {
        self.saved.clone()
    }

    pub fn restore_materials(&mut self, saved: Vec<String>) {
        if saved != self.saved {
            self.saved = saved;
            let _ = self.write_store();
        }
    }

    fn write_store(&self) -> Result<(), String> {
        match &self.store {
            Some(p) => std::fs::write(p, self.saved.join("\n")).map_err(|e| format!("gagal simpan: {e}")),
            None => Ok(()),
        }
    }

    pub fn save_material(&mut self, i: usize, name: &str) -> Result<(), String> {
        self.check(i)?;
        let name: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(24).collect();
        let k = key(&name);
        if k.is_empty() || crate::material::presets().iter().any(|p| key(p.0) == k) {
            return Err("nama kosong atau sudah dipakai material bawaan".into());
        }
        let f = &self.objects[i].fields;
        let rgb = f[2].parse::<i32>().map_err(|_| "warna salah")? as u32 & 0xff_ffff;
        let tex = f.get(9).and_then(|x| x.split(',').next()).unwrap_or("");
        if tex.starts_with("img") {
            return Err("gambar impor belum bisa disimpan sebagai material".into());
        }
        let line = format!("{}|{rgb}|{}|{}|{tex}", name.trim(), f[3], f[4]);
        self.delete_saved(&k);
        self.saved.push(line);
        self.write_store()
    }

    fn delete_saved(&mut self, k: &str) -> bool {
        let n = self.saved.len();
        self.saved.retain(|l| l.split('|').next().is_none_or(|x| key(x) != k));
        n != self.saved.len()
    }

    pub fn set_tiling(&mut self, i: usize, tile: f32) -> Result<(), String> {
        self.check(i)?;
        if !tile.is_finite() {
            return Err("angka tidak valid".into());
        }
        self.remember();
        self.set_extra(i, 1, format!("{:?}", tile.clamp(0.25, 6.0)));
        Ok(())
    }

    pub fn delete(&mut self, i: usize) -> Result<(), String> {
        self.check(i)?;
        self.remember();
        self.objects.remove(i);
        Ok(())
    }

    pub fn duplicate(&mut self, i: usize) -> Result<usize, String> {
        self.check(i)?;
        self.remember();
        self.count = self.count.saturating_add(1);
        let mut copy = self.objects[i].clone();
        copy.fields[1] = format!("{}.{:03}", copy.name(), self.count);
        self.objects.push(copy);
        Ok(self.objects.len() - 1)
    }

    pub fn toggle_hide(&mut self, i: usize) -> Result<(), String> {
        self.check(i)?;
        self.remember();
        let f = &mut self.objects[i].fields;
        while f.len() < 8 {
            f.push(String::new());
        }
        f[7] = if f[7] == "1" { "0".into() } else { "1".into() };
        Ok(())
    }

    pub fn set_material(&mut self, i: usize, color: i32, rough: f32, metal: f32) -> Result<(), String> {
        self.check(i)?;
        if !rough.is_finite() || !metal.is_finite() {
            return Err("angka tidak valid".into());
        }
        self.remember();
        let f = &mut self.objects[i].fields;
        f[2] = color.to_string();
        f[3] = format!("{:?}", rough.clamp(0.0, 1.0));
        f[4] = format!("{:?}", metal.clamp(0.0, 1.0));
        Ok(())
    }

    /// Membuka project. Kalau id sama, isi di memori dipertahankan (misalnya hasil kerja MCP).
    pub fn open(&mut self, id: &str, data: &str) -> Result<(), String> {
        if !id.is_empty() && self.id == id {
            return Ok(());
        }
        self.load(if data.trim().is_empty() { "0,120,64" } else { data })?;
        self.id = id.to_string();
        Ok(())
    }

    pub fn rename(&mut self, i: usize, name: &str) -> Result<(), String> {
        self.check(i)?;
        self.remember();
        self.objects[i].fields[1] = name.replace([';', '\n', '\r'], "_");
        Ok(())
    }

    pub fn shapes(&self, i: usize) -> Result<Vec<crate::shape::Shape>, String> {
        self.check(i)?;
        Ok(crate::shape::parse(self.objects[i].fields.get(12).map_or("", String::as_str)))
    }

    pub fn set_shapes(&mut self, i: usize, shapes: &[crate::shape::Shape]) {
        self.remember();
        let fields = &mut self.objects[i].fields;
        if fields.len() < 13 {
            fields.resize(13, String::new());
        }
        fields[12] = crate::shape::write(shapes);
    }

    pub fn set_preset(&mut self, i: usize, preset: &str) -> Result<(), String> {
        self.check(i)?;
        if self.objects[i].fields[0] != "11" || !crate::particles::PRESETS.contains(&preset.split(':').next().unwrap_or("")) {
            return Err(format!("perlu objek particles dan preset: {}", crate::particles::PRESETS.join(", ")));
        }
        let fields = &mut self.objects[i].fields;
        if fields.len() < 13 {
            fields.resize(13, String::new());
        }
        fields[12] = preset.to_string();
        Ok(())
    }

    pub fn set_water(&mut self, i: usize) -> Result<(), String> {
        self.check(i)?;
        self.remember();
        let fields = &mut self.objects[i].fields;
        if fields.len() < 13 {
            fields.resize(13, String::new());
        }
        fields[12] = "water".to_string();
        Ok(())
    }

    pub fn transform_of(&self, i: usize) -> Result<[f32; 9], String> {
        self.check(i)?;
        Ok(self.objects[i].transform())
    }

    /// Ganti kurva satu keyframe. Dipanggil setelah "key", jadi ikut satu undo.
    pub fn set_curve(&mut self, i: usize, frame: u32, curve: usize) {
        let from: Vec<String> = self.objects[i].fields[6].split('|').filter(|k| !k.is_empty()).map(|k| {
            match k.split_once(':') {
                Some((head, v)) if head.split('@').next() == Some(&frame.to_string()) => if curve == 0 { format!("{frame}:{v}|") } else { format!("{frame}@{curve}:{v}|") },
                _ => format!("{k}|"),
            }
        }).collect();
        self.objects[i].fields[6] = from.concat();
    }

    /// Kolom 7 (.m3d): "frame:9 angka,|..." urut menurut frame.
    fn edit_key(&mut self, i: usize, frame: u32, add: bool) -> Result<(), String> {
        self.check(i)?;
        let mut keys: std::collections::BTreeMap<u32, (String, String)> = self.objects[i].fields[6]
            .split('|')
            .filter_map(|k| k.split_once(':'))
            .filter_map(|(head, v)| {
                let (f, c) = head.split_once('@').unwrap_or((head, "0"));
                Some((f.parse().ok()?, (c.to_string(), v.to_string())))
            })
            .collect();
        if add {
            let curve = keys.get(&frame).map_or("0".to_string(), |k| k.0.clone());
            keys.insert(frame, (curve, self.objects[i].fields[5].clone()));
        } else if keys.remove(&frame).is_none() {
            return Err("keyframe tidak ada".into());
        }
        self.remember();
        self.objects[i].fields[6] = keys.iter().map(|(f, (c, v))| if c == "0" { format!("{f}:{v}|") } else { format!("{f}@{c}:{v}|") }).collect();
        Ok(())
    }

    pub fn set_transform(&mut self, i: usize, v: [f32; 9]) -> Result<(), String> {
        self.check(i)?;
        if v.iter().any(|f| !f.is_finite()) {
            return Err("angka tidak valid".into());
        }
        self.remember();
        self.objects[i].fields[5] = join(&v);
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(&mut self.objects, prev));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(&mut self.objects, next));
                true
            }
            None => false,
        }
    }

    /// Perintah teks: baris pertama perintah, sisanya data. Balasan diawali "ok" atau "err".
    pub fn command(&mut self, input: &str) -> String {
        let (head, body) = input.split_once('\n').unwrap_or((input, ""));
        let args: Vec<&str> = head.split_whitespace().collect();
        let index = |n: usize| -> Result<usize, String> {
            args.get(n).and_then(|a| a.parse().ok()).ok_or_else(|| "argumen kurang".to_string())
        };
        let result = (|| -> Result<String, String> { match args.first().copied().unwrap_or("") {
            "load" => self.load(body).map(|_| String::new()),
            "save" => Ok(self.save()),
            "add" => self.add(index(1)?).map(|i| i.to_string()),
            "library" => Ok(crate::library::catalog()),
            "thumb" => crate::material::thumb(args.get(1).copied().unwrap_or("")).map(|b| crate::material::base64(&b)).ok_or_else(|| "tekstur tidak ada".into()),
            "asset" => {
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                let at = [num(2)?, num(3)?, num(4)?];
                let ids = self.add_asset(args.get(1).copied().unwrap_or(""), at)?;
                Ok(ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","))
            }
            "materials" => Ok(crate::material::presets()
                .iter()
                .map(|p| format!("{}:{}:{}", p.0, p.4, p.1))
                .chain(self.saved.iter().filter_map(|l| {
                    let x: Vec<&str> = l.split('|').collect();
                    Some(format!("{}:{}:{}", x.first()?, x.get(4)?, x.get(1)?))
                }))
                .collect::<Vec<_>>()
                .join(",")),
            "saved" => Ok(self.saved.iter().filter_map(|l| l.split('|').next()).collect::<Vec<_>>().join(",")),
            "store" => {
                self.set_store(head.trim_start_matches("store").trim());
                Ok(String::new())
            }
            "savemat" => self.save_material(index(1)?, &args.get(2..).unwrap_or(&[]).join(" ")).map(|_| String::new()),
            "delmat" => {
                if self.delete_saved(&key(&args.get(1..).unwrap_or(&[]).join(""))) {
                    self.write_store().map(|_| String::new())
                } else {
                    Err("material simpanan tidak ada".into())
                }
            }
            "newtex" => {
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                self.create_texture(index(1)?, args.get(2).copied().unwrap_or(""), num(3)?, num(4)?).map(|_| String::new())
            }
            "preset" => self.apply_preset(index(1)?, &args.get(2..).unwrap_or(&[]).join("")).map(|_| String::new()),
            "tile" => {
                let t = args.get(2).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah")?;
                self.set_tiling(index(1)?, t).map(|_| String::new())
            }
            "texture" => crate::material::bmp(args.get(1).copied().unwrap_or(""))
                .map(|b| crate::material::base64(&b))
                .ok_or_else(|| "tekstur tidak ada".into()),
            "mod" => {
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                self.set_modifier(index(1)?, num(2)? as u32, num(3)?, num(4)? != 0.0).map(|_| String::new())
            }
            "importobj" => self.import_obj(&args.get(1..).unwrap_or(&[]).join(" "), body).map(|i| i.to_string()),
            "tomesh" => self.to_mesh(index(1)?).map(|_| String::new()),
            "face" => {
                let x = args.get(4).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah")?;
                self.edit_face(index(1)?, args.get(2).copied().unwrap_or(""), index(3)?, x).map(|_| String::new())
            }
            "points" => {
                // points i "0 atau 0+1" dx dy dz
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                let ids = args.get(2).ok_or("titik salah")?.split('+').map(|x| x.parse::<usize>().map_err(|_| "titik salah".to_string())).collect::<Result<Vec<_>, _>>()?;
                self.move_points(index(1)?, &ids, [num(3)?, num(4)?, num(5)?]).map(|_| String::new())
            }
            "loop" => self.loop_cut(index(1)?, index(2)?, index(3)?).map(|_| String::new()),
            "importglb" => self.import_glb(&args.get(1..).unwrap_or(&[]).join(" "), body).map(|i| i.to_string()),
            "merge" | "fill" => {
                let ids = args.get(2).ok_or("titik salah")?.split('+').map(|x| x.parse::<usize>().map_err(|_| "titik salah".to_string())).collect::<Result<Vec<_>, _>>()?;
                self.join_points(index(1)?, &ids, args[0] == "fill").map(|_| String::new())
            }
            "particles" => {
                let preset = args.get(1).copied().unwrap_or("fountain").to_string();
                let i = self.add(11)?;
                self.set_preset(i, &preset)?;
                Ok(i.to_string())
            }
            "humanoid" => {
                let height = args.get(1).and_then(|a| a.parse::<f32>().ok()).unwrap_or(3.0).clamp(0.1, 100.0);
                let mut list = crate::rig::humanoid(height);
                if args.get(2) == Some(&"jari") {
                    list.extend(crate::rig::fingers(height));
                }
                self.add_bones(&list).map(|i| i.to_string())
            }
            "autobind" => self.auto_bind().map(|n| n.to_string()),
            "group" => self.set_group(index(1)?, &args.get(2..).unwrap_or(&[]).join(" ")).map(|_| String::new()),
            "gmove" => {
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                self.move_group(index(1)?, [num(2)?, num(3)?, num(4)?], num(5)?).map(|_| String::new())
            }
            "gset" => {
                let mut v = [0.0; 9];
                for (n, x) in v.iter_mut().enumerate() {
                    *x = args.get(n + 2).and_then(|a| a.parse().ok()).ok_or("angka salah")?;
                }
                self.set_model(index(1)?, v).map(|_| String::new())
            }
            "gdelete" => self.delete_group(index(1)?).map(|_| String::new()),
            "gdup" => self.duplicate_group(index(1)?).map(|i| i.to_string()),
            "delete" => self.delete(index(1)?).map(|_| String::new()),
            "duplicate" => self.duplicate(index(1)?).map(|i| i.to_string()),
            "set" => {
                let v = floats(&args.get(2..).unwrap_or(&[]).join(",")).ok_or("butuh 9 angka")?;
                self.set_transform(index(1)?, v).map(|_| String::new())
            }
            "hide" => self.toggle_hide(index(1)?).map(|_| String::new()),
            "mat" => {
                let color = args.get(2).and_then(|a| a.parse::<i32>().ok()).ok_or("warna salah")?;
                let num = |n: usize| args.get(n).and_then(|a| a.parse::<f32>().ok()).ok_or("angka salah");
                self.set_material(index(1)?, color, num(3)?, num(4)?).map(|_| String::new())
            }
            "open" => self.open(args.get(1).copied().unwrap_or(""), body).map(|_| String::new()),
            "id" => Ok(self.id.clone()),
            "name" => self.rename(index(1)?, &args.get(2..).unwrap_or(&[]).join(" ")).map(|_| String::new()),
            "key" => self.edit_key(index(1)?, index(2)? as u32, true).map(|_| String::new()),
            "unkey" => self.edit_key(index(1)?, index(2)? as u32, false).map(|_| String::new()),
            "undo" => Ok(self.undo().to_string()),
            "redo" => Ok(self.redo().to_string()),
            _ => Err("perintah tidak dikenal".into()),
        } })();
        match result {
            Ok(s) => format!("ok\n{s}"),
            Err(e) => format!("err\n{e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "1,120,64\n0;Cube.001;-4671304;0.5;0.0;0.0,1.0,0.0,0.0,0.0,0.0,1.0,1.0,1.0,;;0;;,1.0,0.0,1,2.5,0\n";

    #[test]
    fn old_project_round_trip() {
        let mut s = Scene::new();
        s.load(OLD).unwrap();
        assert_eq!(s.save(), OLD);
    }

    #[test]
    fn broken_file_keeps_scene() {
        let mut s = Scene::new();
        s.load(OLD).unwrap();
        assert!(s.load("BLENDER-v306").is_err());
        assert!(s.load("1\n99;x").is_err());
        assert_eq!(s.objects.len(), 1);
    }

    #[test]
    fn keyframes_and_open() {
        let mut s = Scene::new();
        assert!(s.command("open p1\n").starts_with("ok"));
        s.add(0).unwrap();
        assert!(s.command("key 0 24").starts_with("ok"));
        assert!(s.command("key 0 1").starts_with("ok"));
        assert!(s.save().contains(";1:0.0,0.0,0.0,0.0,0.0,0.0,1.0,1.0,1.0,|24:"));
        assert!(s.command("unkey 0 9").starts_with("err"));
        s.command("open p1\n");
        assert_eq!(s.objects.len(), 1);
        s.command("open p2\n");
        assert_eq!(s.objects.len(), 0);
    }

    #[test]
    fn library_assets() {
        let mut s = Scene::new();
        for name in ["sword", "tree_oak", "table", "sedan", "zombie"] {
            assert!(s.command(&format!("asset {name} 1 0 0")).starts_with("ok"), "{name}");
            assert!(!s.objects.is_empty());
            let saved = s.save();
            let mut t = Scene::new();
            t.load(&saved).unwrap();
            assert!(s.undo());
            assert!(s.objects.is_empty());
        }
        assert!(s.command("asset naga_tak_ada 0 0 0").starts_with("err"));
    }

    #[test]
    fn presets_and_textures() {
        let mut s = Scene::new();
        s.add(0).unwrap();
        for p in crate::material::presets() {
            assert!(s.command(&format!("preset 0 {}", p.0)).starts_with("ok"), "{}", p.0);
            assert!(p.4.is_empty() || crate::material::rgb(p.4).is_some());
        }
        assert!(s.command("tile 0 3").starts_with("ok"));
        assert!(s.save().contains(";,3.0,0.0,1,2.5,0"));
        assert!(s.undo());
        assert!(s.save().contains(",1.0,0.0,1,2.5,0"));
        for t in crate::material::TEXTURES {
            assert_eq!(crate::material::bmp(t).unwrap().len(), 54 + 256 * 256 * 3);
        }
        assert_eq!(crate::material::base64(b"Man"), "TWFu");
        assert_eq!(crate::material::base64(b"Ma"), "TWE=");
    }

    #[test]
    fn custom_texture_and_saved_materials() {
        let path = std::env::temp_dir().join("rublend-materials-test.txt");
        let _ = std::fs::remove_file(&path);
        let mut s = Scene::new();
        s.command(&format!("store {}", path.display()));
        s.add(0).unwrap();
        for p in crate::material::PATTERNS {
            assert!(s.command(&format!("newtex 0 p-{p}-ff0000-0000ff-4 0.5 0")).starts_with("ok"), "{p}");
        }
        for bad in ["p-x-ff0000-0000ff-4", "p-noise-ff-0000ff-4", "p-noise-ff0000-0000ff-99"] {
            assert!(s.command(&format!("newtex 0 {bad} 0.5 0")).starts_with("err"), "{bad}");
        }
        assert!(s.command("savemat 0 Lava Biru").starts_with("ok"));
        assert!(s.command("savemat 0 Gold").starts_with("err"));
        let mut t = Scene::new();
        t.command(&format!("store {}", path.display()));
        t.add(0).unwrap();
        assert!(t.command("preset 0 lavabiru").starts_with("ok"));
        assert!(t.save().contains("p-waves-ff0000-0000ff-4"));
        assert!(t.command("delmat Lava Biru").starts_with("ok"));
        assert!(t.command("preset 0 lavabiru").starts_with("err"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn groups() {
        let mut s = Scene::new();
        s.command("asset tree_oak 0 0 0");
        s.command("key 0 5");
        let y = s.objects[0].transform()[1];
        assert!(s.command("gmove 0 3 0 0 1").starts_with("ok"));
        assert_eq!(s.objects[0].transform()[0], 3.0);
        assert_eq!(s.objects[0].transform()[1], y);
        assert!(s.save().contains("5:3.0,"));
        let n = s.objects.len();
        assert!(s.command("gdup 0").starts_with(&format!("ok\n{n}")));
        assert!(s.command("gdelete 0").starts_with("ok"));
        assert_eq!(s.objects.len(), n);
        assert!(s.command("group 0").starts_with("ok"));
        assert!(s.command("gdelete 0").starts_with("err"));
    }

    #[test]
    fn modifiers_and_obj_import() {
        let mut s = Scene::new();
        let quad = "v 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0\nf 1/1 2/2 3/3 -1\n";
        assert!(s.command(&format!("importobj kotak\n{quad}")).starts_with("ok"));
        assert!(s.command("importobj rusak\nv 0 0 0\nf 1 2 3").starts_with("err"));
        assert!(s.command("add 8").starts_with("err"));
        assert!(s.command("mod 0 3 2.5 1").starts_with("ok"));
        let saved = s.save();
        assert!(saved.contains(",1.0,0.0,3,2.5,1;"));
        assert_eq!(crate::render::obj(&saved).matches("\no ").count(), 6);
        assert!(crate::render::obj(&saved).contains("v -1.50000 0.00000 0.00000"));
        let mut t = Scene::new();
        t.load(&saved).unwrap();
        assert_eq!(t.save(), saved);
    }

    #[test]
    fn edit_mode() {
        let mut s = Scene::new();
        s.add(0).unwrap();
        assert!(s.command("face 0 extrude 0 1").starts_with("err"));
        assert!(s.command("tomesh 0").starts_with("ok"));
        assert!(s.command("face 0 extrude 0 1").starts_with("ok"));
        assert_eq!(crate::render::obj(&s.save()).matches("\nf ").count(), 10);
        assert!(s.undo());
        assert_eq!(crate::render::obj(&s.save()).matches("\nf ").count(), 6);
    }

    #[test]
    fn glb_import() {
        let mut s = Scene::new();
        // segitiga tunggal dari base64 yang rusak harus ditolak tanpa mengubah scene
        assert!(s.command("importglb x\nZm9v").starts_with("err"));
        assert!(s.objects.is_empty());
    }

    #[test]
    fn library_model_moves_as_one() {
        let mut s = Scene::new();
        s.command("asset sedan 0 0 0");
        assert!(s.objects.len() > 1);
        assert!(s.command("gset 0 2 0 1 0 90 0 1 1 1").starts_with("ok"));
        assert!(s.objects.iter().all(|o| o.transform() == [2., 0., 1., 0., 90., 0., 1., 1., 1.]));
        assert!(s.undo());
        assert!(s.objects.iter().all(|o| o.transform()[0] == 0.0));
    }

    #[test]
    fn bones_pose_and_bind() {
        let mut s = Scene::new();
        assert!(s.command("humanoid 3").starts_with("ok"));
        assert_eq!(s.bones().len(), 17);
        s.add(0).unwrap();
        let cube = s.objects.len() - 1;
        assert!(s.command(&format!("set {cube} 0.6 2.2 0 0 0 0 0.1 0.3 0.1")).starts_with("ok"));
        assert_eq!(s.auto_bind().unwrap(), 1);
        assert!(s.save().contains(";b:lengan_"));
        let rest = crate::render::obj(&s.save());
        s.pose_bones(&[(1, "dada".into(), None, Some([0.0, 0.0, 0.0])), (24, "dada".into(), None, Some([0.0, 0.0, 45.0]))]).unwrap();
        assert_eq!(rest, crate::render::obj(&s.save()));
        assert_ne!(crate::render::png(&s.save(), 1, 0.0, 0.0, 0.0, 64, 36), crate::render::png(&s.save(), 24, 0.0, 0.0, 0.0, 64, 36));
        assert!(s.pose_bones(&[(5, "ekor".into(), None, None)]).is_err());
        assert!(s.undo());
        assert!(!s.save().contains("24:"));
        let mut t = Scene::new();
        t.load(&s.save()).unwrap();
        assert_eq!(t.save(), s.save());
    }

    #[test]
    fn obj_parts_stay_separate() {
        let mut s = Scene::new();
        let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 2 0\nv 1 2 0\nv 0 3 0\no Torso\nf 1 2 3\no Head\nf 4 5 6\n";
        assert!(s.command(&format!("importobj rig\n{obj}")).starts_with("ok"));
        assert_eq!(s.objects.len(), 2);
        assert!(s.save().contains("Torso.0") && s.save().contains("Head.1"));
    }

    #[test]
    fn material() {
        let mut s = Scene::new();
        s.add(0).unwrap();
        assert!(s.command("mat 0 -65536 0.2 5").starts_with("ok"));
        assert!(s.save().contains(";-65536;0.2;1.0;"));
    }

    #[test]
    fn edit_undo_redo() {
        let mut s = Scene::new();
        s.add(1).unwrap();
        s.set_transform(0, [2., 0., 0., 0., 0., 0., 1., 1., 1.]).unwrap();
        assert!(s.undo());
        assert_eq!(s.objects[0].transform()[0], 0.0);
        assert!(s.redo());
        assert_eq!(s.objects[0].transform()[0], 2.0);
        assert!(s.command("delete 5").starts_with("err"));
        assert!(s.command("set 0 1 2 3 0 0 0 1 1 1").starts_with("ok"));
    }
}

#[cfg(test)]
mod curve_tests {
    #[test]
    fn curve_is_stored_and_used() {
        let k = crate::rig::parse_keys("1@2:0,0,0,0,0,0,1,1,1,|11:10,0,0,0,0,0,1,1,1,|");
        assert_eq!(k.len(), 2);
        assert_eq!(crate::rig::sample(&k, 6.0).unwrap()[0], 0.0);
    }
}

#[cfg(test)]
mod lamp_tests {
    #[test]
    fn lamp_changes_render() {
        let mut s = super::Scene::new();
        s.add(0).unwrap();
        let before = crate::render::png(&s.save(), 0, 0.0, 30.0, 0.0, 64, 36);
        let i = s.add(10).unwrap();
        assert!(s.save().contains("Lamp."));
        assert!(i > 0);
        // pindahkan lampu ke atas-depan kubus
        let data: Vec<String> = s.save().lines().map(|l| if l.starts_with("10;") {
            l.replace("0.0,0.0,0.0,0.0,0.0,0.0,1.0,1.0,1.0", "0.0,2.0,2.0,0.0,0.0,0.0,3.0,1.0,1.0")
        } else { l.to_string() }).collect();
        assert_ne!(before, crate::render::png(&data.join("\n"), 0, 0.0, 30.0, 0.0, 64, 36));
    }
}

#[cfg(test)]
mod particle_tests {
    #[test]
    fn particles_move() {
        let mut s = super::Scene::new();
        s.add(11).unwrap();
        let png = |f| crate::render::png(&s.save(), f, 0.0, 20.0, 6.0, 128, 72);
        assert_ne!(png(1), png(12));
    }
}
