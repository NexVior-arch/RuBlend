//! Edit mode versi Rust: pilih sisi/garis/titik, seret, extrude, dll. Operasinya di edit.rs.
use super::*;

#[derive(Default)]
pub struct EditMode {
    /// 0 sisi, 1 garis, 2 titik
    pub mode: u8,
    /// sisi/titik: [i, i]; garis: [a, b] dengan a < b
    pub sel: Vec<[usize; 2]>,
    multi: bool,
    axis: Option<usize>,
    /// (titik yang diseret, teks mesh asli, geseran lokal)
    pub drag: Option<(Vec<usize>, String, V)>,
}

struct Shape2 {
    points: Vec<V>,
    faces: Vec<Vec<usize>>,
}

fn read(mesh: &str) -> Option<Shape2> {
    let (c, f) = mesh.split_once('|')?;
    let c: Vec<f32> = c.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let points: Vec<V> = c.chunks_exact(3).map(|p| [p[0], p[1], p[2]]).collect();
    let faces = f.split(',').map(|f| f.split_whitespace().filter_map(|i| i.parse().ok().filter(|&i| i < points.len())).collect()).collect();
    Some(Shape2 { points, faces })
}

fn edges(s: &Shape2) -> std::collections::BTreeSet<[usize; 2]> {
    s.faces.iter().flat_map(|f| (0..f.len()).map(move |i| {
        let (a, b) = (f[i], f[(i + 1) % f.len()]);
        [a.min(b), a.max(b)]
    })).collect()
}

fn selected_points(e: &EditMode, s: &Shape2) -> Vec<usize> {
    let mut out: Vec<usize> = e.sel.iter().flat_map(|k| match e.mode {
        0 => s.faces.get(k[0]).cloned().unwrap_or_default(),
        _ => k.to_vec(),
    }).filter(|&i| i < s.points.len()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let u = b - a;
    let t = ((p - a).dot(u) / u.length_sq().max(1e-3)).clamp(0.0, 1.0);
    (a + u * t).distance(p)
}

impl App {
    pub(super) fn toggle_edit(&mut self) {
        if self.em.take().is_some() {
            return;
        }
        let i = self.selected;
        if i >= self.items.len() {
            self.message = "Pilih objek dulu.".into();
            return;
        }
        self.run(&format!("tomesh {i}"));
        if self.message.is_empty() {
            self.em = Some(EditMode::default());
        }
    }

    /// Elemen di bawah jari.
    fn pick(&self, p: Pos2, rect: Rect) -> Option<[usize; 2]> {
        let e = self.em.as_ref()?;
        let shape = read(&self.items.get(self.selected)?.mesh)?;
        let v = self.pose(self.selected);
        let screen: Vec<Option<(Pos2, f32)>> = shape.points.iter().map(|&q| self.project(world(q, &v), rect)).collect();
        let best = |list: Vec<([usize; 2], f32)>| list.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        match e.mode {
            2 => best(screen.iter().enumerate().filter_map(|(i, s)| {
                let (q, depth) = (*s)?;
                (q.distance(p) < 28.0).then(|| ([i, i], q.distance(p) + depth * 0.5))
            }).collect()),
            1 => best(edges(&shape).into_iter().filter_map(|k| {
                let (a, b) = (screen[k[0]]?, screen[k[1]]?);
                let d = distance(p, a.0, b.0);
                (d < 22.0).then(|| (k, d + (a.1 + b.1) * 0.25))
            }).collect()),
            _ => best(shape.faces.iter().enumerate().filter_map(|(n, f)| {
                let q: Vec<(Pos2, f32)> = f.iter().map(|&i| screen[i]).collect::<Option<_>>()?;
                let mut inside = false;
                for i in 0..q.len() {
                    let (a, b) = (q[i].0, q[(i + q.len() - 1) % q.len()].0);
                    if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                        inside = !inside;
                    }
                }
                inside.then(|| ([n, n], q.iter().map(|x| x.1).sum::<f32>() / q.len() as f32))
            }).collect()),
        }
    }

    pub(super) fn edit_tap(&mut self, p: Pos2, rect: Rect) {
        let hit = self.pick(p, rect);
        let Some(e) = self.em.as_mut() else { return };
        match hit {
            None if !e.multi => e.sel.clear(),
            None => {}
            Some(k) if e.multi => match e.sel.iter().position(|x| *x == k) {
                Some(at) => {
                    e.sel.remove(at);
                }
                None => e.sel.push(k),
            },
            Some(k) => e.sel = vec![k],
        }
    }

    /// Mulai menyeret kalau jari ada di elemen yang sudah terpilih.
    pub(super) fn edit_grab(&mut self, p: Pos2, rect: Rect) {
        let hit = self.pick(p, rect);
        let mesh = self.items.get(self.selected).map(|i| i.mesh.clone()).unwrap_or_default();
        let Some(e) = self.em.as_mut() else { return };
        let (Some(k), Some(shape)) = (hit, read(&mesh)) else { return };
        if e.sel.contains(&k) {
            e.drag = Some((selected_points(e, &shape), mesh, [0.0; 3]));
        }
    }

    /// Geseran layar menjadi geseran lokal mesh, lalu pratinjau.
    pub(super) fn edit_drag(&mut self, total: egui::Vec2, rect: Rect) {
        let i = self.selected;
        let v = self.pose(i);
        let Some((ids, original, _)) = self.em.as_ref().and_then(|e| e.drag.clone()) else { return };
        let Some(shape) = read(&original) else { return };
        let mut center = [0.0; 3];
        ids.iter().for_each(|&n| (0..3).for_each(|k| center[k] += shape.points[n][k] / ids.len() as f32));
        let q = self.eye(world(center, &v));
        let f = rect.height() * 1.3 / (self.dist - q[2]);
        let w = match self.em.as_ref().and_then(|e| e.axis) {
            None => {
                let (x, y) = (total.x / f, -total.y / f);
                let (sp, cp) = self.pitch.sin_cos();
                let (sy, cy) = self.yaw.sin_cos();
                let z = -y * sp;
                [x * cy + z * sy, y * cp, -x * sy + z * cy]
            }
            Some(axis) => {
                let a = world(center, &v);
                let mut b = a;
                b[axis] += 1.0;
                let mut out = [0.0; 3];
                if let (Some(a), Some(b)) = (self.project(a, rect), self.project(b, rect)) {
                    let u = b.0 - a.0;
                    out[axis] = total.dot(u) / u.length_sq().max(400.0);
                }
                out
            }
        };
        let zero = world([0.0; 3], &v);
        let delta: V = std::array::from_fn(|k| {
            let mut unit = [0.0; 3];
            unit[k] = 1.0;
            let c = world(unit, &v);
            let c: V = std::array::from_fn(|n| c[n] - zero[n]);
            let size: f32 = c.iter().map(|x| x * x).sum::<f32>().max(1e-6);
            (w[0] * c[0] + w[1] * c[1] + w[2] * c[2]) / size
        });
        let mut points = shape.points.clone();
        ids.iter().for_each(|&n| (0..3).for_each(|k| points[n][k] += delta[k]));
        let coords: Vec<String> = points.iter().flatten().map(|x| format!("{x:.4}")).collect();
        self.items[i].mesh = format!("{}|{}", coords.join(" "), original.split_once('|').map_or("", |x| x.1));
        if let Some(d) = self.em.as_mut().and_then(|e| e.drag.as_mut()) {
            d.2 = delta;
        }
        if self.geo.len() > 60 {
            self.geo.clear();
        }
    }

    pub(super) fn edit_release(&mut self) {
        let Some((ids, _, d)) = self.em.as_mut().and_then(|e| e.drag.take()) else { return };
        let ids: Vec<String> = ids.iter().map(usize::to_string).collect();
        self.run(&format!("points {} {} {} {} {}", self.selected, ids.join("+"), d[0], d[1], d[2]));
    }

    pub(super) fn edit_overlay(&self, p: &egui::Painter, rect: Rect) {
        let (Some(e), Some(item)) = (self.em.as_ref(), self.items.get(self.selected)) else { return };
        let Some(shape) = read(&item.mesh) else { return };
        let v = self.pose(self.selected);
        let screen: Vec<Option<Pos2>> = shape.points.iter().map(|&q| self.project(world(q, &v), rect).map(|x| x.0)).collect();
        let orange = Color32::from_rgb(255, 170, 40);
        match e.mode {
            0 => {
                for k in &e.sel {
                    let q: Option<Vec<Pos2>> = shape.faces.get(k[0]).and_then(|f| f.iter().map(|&i| screen[i]).collect());
                    if let Some(q) = q {
                        p.add(Shape::convex_polygon(q, Color32::from_rgba_unmultiplied(255, 170, 40, 120), Stroke::new(2.0_f32, orange)));
                    }
                }
            }
            1 => {
                for k in &e.sel {
                    if let (Some(Some(a)), Some(Some(b))) = (screen.get(k[0]), screen.get(k[1])) {
                        p.line_segment([*a, *b], Stroke::new(5.0_f32, orange));
                    }
                }
            }
            _ => {
                for (i, q) in screen.iter().enumerate() {
                    if let Some(q) = q {
                        let on = e.sel.contains(&[i, i]);
                        p.rect_filled(Rect::from_center_size(*q, egui::Vec2::splat(if on { 14.0 } else { 7.0 })), 1.0, if on { orange } else { Color32::WHITE });
                    }
                }
            }
        }
    }

    pub(super) fn edit_bar(&mut self, ui: &mut egui::Ui, center: f32, bottom: f32) {
        let Some(e) = self.em.as_ref() else { return };
        let (mode, multi, axis) = (e.mode, e.multi, e.axis);
        let mut list: Vec<(&str, bool)> = vec![("Sisi", mode == 0), ("Garis", mode == 1), ("Titik", mode == 2), ("Pilih banyak", multi), ("Semua", false), ("X", axis == Some(0)), ("Y", axis == Some(1)), ("Z", axis == Some(2))];
        let extra: &[&str] = match mode {
            0 => &["Extrude", "Inset", "Kecilkan", "Besarkan", "Subdivide", "Hapus"],
            1 => &["Loop cut"],
            _ => &["Gabung", "Buat sisi"],
        };
        list.extend(extra.iter().map(|n| (*n, false)));
        list.push(("Angka", false));
        list.push(("Selesai", true));
        let width = |s: &str| 22.0 + s.len() as f32 * 7.5;
        let total: f32 = list.iter().map(|x| width(x.0) + 6.0).sum();
        let mut x = center - total / 2.0;
        let y = bottom - 46.0;
        panel(ui.painter(), at(x - 8.0, y - 7.0, total + 10.0, 52.0));
        ui.interact(at(x - 8.0, y - 7.0, total + 10.0, 52.0), ui.id().with("editbar"), Sense::click_and_drag());
        let mut chosen = None;
        for (name, on) in &list {
            let r = at(x, y, width(name), 38.0);
            ui.painter().rect_filled(r, 9.0, BOX);
            if button(ui, r, "", name, *on, true) {
                chosen = Some(name.to_string());
            }
            x += width(name) + 6.0;
        }
        if let Some(name) = chosen {
            self.edit_action(&name);
        }
    }

    /// Geser semua yang terpilih sejauh angka tertentu (koordinat mesh).
    pub(super) fn move_selection(&mut self, d: V) {
        let Some(shape) = self.items.get(self.selected).and_then(|it| read(&it.mesh)) else { return };
        let Some(e) = self.em.as_ref() else { return };
        let ids: Vec<String> = selected_points(e, &shape).iter().map(usize::to_string).collect();
        if !ids.is_empty() {
            self.run(&format!("points {} {} {} {} {}", self.selected, ids.join("+"), d[0], d[1], d[2]));
        }
    }

    /// Tombol alat kiri: masuk edit mode, lalu jalankan operasinya kalau sudah ada yang terpilih.
    pub(super) fn quick(&mut self, mode: u8, action: &str) {
        if self.em.is_none() {
            self.toggle_edit();
        }
        let Some(e) = self.em.as_mut() else { return };
        if e.mode != mode {
            e.mode = mode;
            e.sel.clear();
        }
        if e.sel.is_empty() {
            self.message = format!("Ketuk {} dulu, lalu {action}.", if mode == 0 { "satu sisi" } else { "satu garis" });
        } else {
            self.edit_action(action);
        }
    }

    fn edit_action(&mut self, name: &str) {
        let i = self.selected;
        let Some(shape) = self.items.get(i).and_then(|it| read(&it.mesh)) else { return };
        let Some(e) = self.em.as_mut() else { return };
        match name {
            "Sisi" | "Garis" | "Titik" => {
                e.mode = match name { "Sisi" => 0, "Garis" => 1, _ => 2 };
                e.sel.clear();
            }
            "Pilih banyak" => e.multi = !e.multi,
            "Semua" => {
                let all: Vec<[usize; 2]> = match e.mode {
                    0 => (0..shape.faces.len()).map(|n| [n, n]).collect(),
                    1 => edges(&shape).into_iter().collect(),
                    _ => (0..shape.points.len()).map(|n| [n, n]).collect(),
                };
                e.sel = if e.sel.len() == all.len() { Vec::new() } else { all };
            }
            "X" | "Y" | "Z" => {
                let axis = match name { "X" => 0, "Y" => 1, _ => 2 };
                e.axis = (e.axis != Some(axis)).then_some(axis);
            }
            "Selesai" => self.em = None,
            "Angka" => {
                if e.sel.is_empty() {
                    self.message = "Pilih dulu.".into();
                } else {
                    (self.host)("tanya", "move", "0 0.5 0");
                }
            }
            _ => {
                let one = (e.sel.len() == 1).then(|| e.sel[0]);
                let ids: Vec<String> = selected_points(e, &shape).iter().map(usize::to_string).collect();
                let face = |op: &str, x: f32| one.map(|k| format!("face {i} {op} {} {x}", k[0]));
                let command = match name {
                    "Extrude" => face("extrude", 0.4),
                    "Inset" => face("inset", 0.25),
                    "Kecilkan" => face("scale", 0.8),
                    "Besarkan" => face("scale", 1.25),
                    "Subdivide" => face("subdivide", 0.0),
                    "Hapus" => face("delete", 0.0),
                    "Loop cut" => one.map(|k| format!("loop {i} {} {}", k[0], k[1])),
                    "Gabung" => (!ids.is_empty()).then(|| format!("merge {i} {}", ids.join("+"))),
                    _ => (!ids.is_empty()).then(|| format!("fill {i} {}", ids.join("+"))),
                };
                let Some(command) = command else {
                    self.message = "Pilih dulu (operasi sisi butuh tepat satu).".into();
                    return;
                };
                if matches!(name, "Subdivide" | "Hapus" | "Loop cut" | "Gabung" | "Buat sisi") {
                    e.sel.clear();
                }
                self.run(&command);
            }
        }
    }
}
