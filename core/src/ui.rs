//! UI native (egui), meniru tata letak desain HTML pada kanvas setinggi 720 satuan.
//! Semua perubahan lewat `command`, sama dengan editor HTML dan MCP.
use crate::command;
use crate::glb::decode_base64;
use crate::material::base64;
use crate::rig::{self, Bone, Mat};
use crate::particles;
use crate::render;

type Job = (u32, u32, String, std::path::PathBuf, render::Fx);
thread_local!(static JOB: std::cell::RefCell<Option<Job>> = Default::default());
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};
use std::collections::HashMap;

#[path = "icons.rs"]
mod icons;
use icons::*;

#[path = "dashboard.rs"]
mod dashboard;
pub use dashboard::Shell;
#[path = "edit_ui.rs"]
mod edit_ui;
#[path = "studio_ui.rs"]
mod studio_ui;

/// Permintaan ke Android (RustUi.minta): (apa, a, b) -> jawaban.
pub type Host = std::rc::Rc<dyn Fn(&str, &str, &str) -> String>;

type V = [f32; 3];
const BG: Color32 = Color32::from_rgb(17, 18, 22);
const PANEL: Color32 = Color32::from_rgb(28, 29, 33);
const BOX: Color32 = Color32::from_rgb(47, 48, 52);
const LINE: Color32 = Color32::from_rgb(52, 53, 58);
const TEXT: Color32 = Color32::from_rgb(241, 240, 245);
const DIM: Color32 = Color32::from_rgb(171, 171, 176);
const OFF: Color32 = Color32::from_rgb(94, 94, 99);
const BLUE: Color32 = Color32::from_rgb(51, 95, 255);
const AXIS: [Color32; 3] = [Color32::from_rgb(255, 84, 73), Color32::from_rgb(34, 197, 94), Color32::from_rgb(66, 105, 255)];

fn data(cmd: &str) -> Option<String> {
    command(cmd).strip_prefix("ok\n").map(String::from)
}

fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
fn title(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("title".into()))
}
fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}
fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgba_unmultiplied([96, 96], include_bytes!("../assets/logo.rgba"));
    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
}

fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("text", include_bytes!("../fonts/text.ttf").as_slice()),
        ("title", include_bytes!("../fonts/title.ttf").as_slice()),
        ("mono", include_bytes!("../fonts/mono.ttf").as_slice()),
        ("icons", include_bytes!("../fonts/icons.ttf").as_slice()),
    ] {
        fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    }
    let base = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "text".into());
    fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono".into());
    for name in ["title", "icons"] {
        let mut list = vec![name.to_string()];
        list.extend(base.clone());
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.window_fill = PANEL;
    style.visuals.panel_fill = BG;
    style.visuals.selection.bg_fill = BLUE;
    style.visuals.widgets.inactive.bg_fill = BOX;
    style.visuals.widgets.inactive.weak_bg_fill = BOX;
    style.spacing.button_padding = vec2(14.0, 9.0);
    style.spacing.interact_size.y = 36.0;
    for font in style.text_styles.values_mut() {
        font.size = 14.0;
    }
    ctx.set_style(style);
}

struct Item {
    bind: String,
    group: String,
    kind: usize,
    name: String,
    color: u32,
    rough: f32,
    metal: f32,
    v: [f32; 9],
    keys: Vec<rig::Key>,
    hidden: bool,
    tex: String,
    tile: f32,
    array: u32,
    gap: f32,
    mirror: bool,
    mesh: String,
}

fn floats(s: &str) -> Option<[f32; 9]> {
    let mut v = [0.0; 9];
    let mut n = s.split(',');
    for x in v.iter_mut() {
        *x = n.next()?.parse().ok()?;
    }
    Some(v)
}

fn parse(line: &str) -> Option<Item> {
    let f: Vec<&str> = line.split(';').collect();
    let x: Vec<&str> = f.get(9).copied().unwrap_or("").split(',').collect();
    let num = |i: usize, other: f32| x.get(i).and_then(|s| s.parse().ok()).unwrap_or(other);
    let mut keys = rig::parse_keys(f.get(6)?);
    keys.sort_by_key(|k| k.0);
    Some(Item {
        bind: f.get(11).copied().unwrap_or("").to_string(),
        group: f.get(8).copied().unwrap_or("").to_string(),
        kind: f[0].parse().ok()?,
        name: f[1].to_string(),
        color: f[2].parse::<i32>().ok()? as u32,
        rough: f[3].parse().unwrap_or(0.5),
        metal: f[4].parse().unwrap_or(0.0),
        v: floats(f[5])?,
        keys,
        hidden: f.get(7) == Some(&"1"),
        tex: x.first().copied().unwrap_or("").to_string(),
        tile: num(1, 1.0),
        array: num(3, 1.0) as u32,
        gap: num(4, 2.5),
        mirror: x.get(5) == Some(&"1"),
        mesh: f.get(10).copied().unwrap_or("").to_string(),
    })
}

impl Item {
    fn pose(&self, frame: f32) -> [f32; 9] {
        rig::sample(&self.keys, frame).unwrap_or(self.v)
    }
}

/// Segitiga: posisi, normal halus, normal sisi.
type Tri = ([V; 3], [V; 3], V);

/// Garis asli tiap bentuk (tanpa diagonal segitiga).
type Edges = std::collections::HashSet<[[i32; 3]; 2]>;

fn edge(a: V, b: V) -> [[i32; 3]; 2] {
    let k = |p: V| p.map(|x| (x * 1000.0).round() as i32);
    let mut e = [k(a), k(b)];
    e.sort();
    e
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
}

pub struct App {
    target: V,
    solo: bool,
    /// true = viewport tanpa tekstur (ringan); render dan export tetap bertekstur
    solid: bool,
    averages: HashMap<String, u32>,
    flat: bool,
    measure: bool,
    autokey: bool,
    em: Option<edit_ui::EditMode>,
    host: Host,
    logo: Option<egui::TextureHandle>,
    last: String,
    checked: f64,
    mcp: bool,
    items: Vec<Item>,
    geo: HashMap<String, (Vec<Tri>, Edges)>,
    textures: HashMap<String, egui::TextureHandle>,
    selected: usize,
    yaw: f32,
    pitch: f32,
    dist: f32,
    tool: Tool,
    tab: usize,
    wire: bool,
    grid: bool,
    frame: u32,
    /// pecahan frame saat diputar, supaya gerak halus di layar
    between: f32,
    playing: Option<f64>,
    edit: Option<(usize, [f32; 9])>,
    slider: Option<(u8, f32)>,
    message: String,
    ready: bool,
    file: Option<std::path::PathBuf>,
    quit: Box<dyn Fn(&egui::Context)>,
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

fn mid(a: V, b: V) -> V {
    std::array::from_fn(|i| (a[i] + b[i]) / 2.0)
}

/// Pecah segitiga supaya tekstur tidak melar di layar.
fn split(t: [V; 3], level: u8, out: &mut Vec<[V; 3]>) {
    if level == 0 {
        out.push(t);
        return;
    }
    let [a, b, c] = t;
    let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
    for part in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
        split(part, level - 1, out);
    }
}

fn panel(p: &egui::Painter, r: Rect) {
    p.rect(r, 14.0, PANEL, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
}

/// Tombol datar: ikon dan/atau tulisan. `on` = biru, `enabled` = bisa diketuk.
fn button(ui: &mut egui::Ui, r: Rect, icon: &str, text: &str, on: bool, enabled: bool) -> bool {
    let response = ui.interact(r, ui.id().with(("b", r.min.x as i32, r.min.y as i32)), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let color = if !enabled { OFF } else if on { Color32::WHITE } else { TEXT };
    if on {
        p.rect_filled(r, 10.0, BLUE);
    } else if response.is_pointer_button_down_on() {
        p.rect_filled(r, 10.0, BOX);
    }
    if text.is_empty() {
        p.text(r.center(), Align2::CENTER_CENTER, icon, icon_font(20.0), color);
    } else if icon.is_empty() {
        p.text(r.center(), Align2::CENTER_CENTER, text, body(13.0), color);
    } else {
        let w = p.layout_no_wrap(text.into(), body(13.0), color).size().x + 24.0;
        let x = r.center().x - w / 2.0;
        p.text(pos2(x, r.center().y), Align2::LEFT_CENTER, icon, icon_font(17.0), color);
        p.text(pos2(x + 24.0, r.center().y), Align2::LEFT_CENTER, text, body(13.0), color);
    }
    response.clicked()
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Menu buka-tutup di bawah tombol.
fn menu(ui: &mut egui::Ui, r: Rect, icon: &str, text: &str, on: bool, items: &[(&str, &str)]) -> Option<String> {
    let id = ui.id().with(("menu", text));
    if button(ui, r, icon, text, on, true) {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let anchor = ui.interact(r, id.with("anchor"), Sense::hover());
    let mut chosen = None;
    egui::popup_below_widget(ui, id, &anchor, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(180.0);
        egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
            for (label, cmd) in items {
                if ui.add(egui::Button::new(*label).frame(false).min_size(vec2(170.0, 34.0))).clicked() {
                    chosen = Some(cmd.to_string());
                }
            }
        });
    });
    chosen
}

/// Jendela library: pilih kategori lalu model.
fn library_menu(ui: &mut egui::Ui, _near: Rect) -> Option<String> {
    let id = egui::Id::new("library");
    let mut open = ui.memory(|m| m.data.get_temp::<bool>(id)).unwrap_or(false);
    if !open {
        return None;
    }
    let mut chosen = None;
    egui::Window::new("Library 3D (CC0)").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
        egui::ScrollArea::vertical().max_height(440.0).min_scrolled_height(440.0).show(ui, |ui| {
            ui.set_min_width(460.0);
            for group in data("library").unwrap_or_default().split(';') {
                let Some((category, names)) = group.split_once(':') else { continue };
                ui.collapsing(category, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for name in names.split(',') {
                            if ui.button(name.replace('_', " ")).clicked() {
                                chosen = Some(format!("asset {name} 0 0 0"));
                            }
                        }
                    });
                });
            }
        });
    });
    ui.memory_mut(|m| m.data.insert_temp(id, open && chosen.is_none()));
    chosen
}

impl App {
    pub fn new(file: Option<std::path::PathBuf>, quit: Box<dyn Fn(&egui::Context)>) -> Self {
        let mut app = App {
            target: [0.0; 3],
            solo: false,
            solid: !file.as_ref().and_then(|f| f.parent()?.parent()).is_some_and(|d| d.join("tekstur_on").exists()),
            averages: HashMap::new(),
            flat: false,
            measure: false,
            autokey: false,
            em: None,
            host: std::rc::Rc::new(|_, _, _| String::new()),
            logo: None,
            last: String::new(),
            checked: 0.0,
            mcp: false,
            items: Vec::new(),
            geo: HashMap::new(),
            textures: HashMap::new(),
            selected: 0,
            yaw: 0.7,
            pitch: 0.5,
            dist: 14.0,
            tool: Tool::Select,
            tab: 0,
            wire: false,
            grid: true,
            frame: 1,
            between: 0.0,
            playing: None,
            edit: None,
            slider: None,
            message: String::new(),
            ready: false,
            file,
            quit,
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.last = data("save").unwrap_or_default();
        self.items = self.last.lines().skip(1).filter_map(parse).collect();
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
    }

    fn save_file(&mut self) {
        if let (Some(path), Some(saved)) = (&self.file, data("save")) {
            if let Err(e) = std::fs::write(path, saved) {
                self.message = format!("gagal simpan: {e}");
            }
        }
    }

    /// Jalankan perintah, simpan ke file, muat ulang.
    fn run(&mut self, cmd: &str) {
        let out = command(cmd);
        self.message = out.strip_prefix("err\n").unwrap_or("").to_string();
        self.refresh();
        self.save_file();
    }

    fn set_transform(&mut self, i: usize, v: [f32; 9]) {
        let list: Vec<String> = v.iter().map(f32::to_string).collect();
        let whole = self.items.get(i).is_some_and(|it| !it.group.is_empty());
        self.run(&format!("{} {i} {}", if whole { "gset" } else { "set" }, list.join(" ")));
        if self.autokey || self.items.get(i).is_some_and(|it| !it.keys.is_empty()) {
            self.run(&format!("key {i} {}", self.frame));
        }
    }

    fn pose(&self, i: usize) -> [f32; 9] {
        let item = &self.items[i];
        match self.edit {
            // bagian lain dari model yang sama ikut bergerak saat diseret
            Some((n, v)) if n == i || (!item.group.is_empty() && self.items.get(n).is_some_and(|o| o.group == item.group && o.v == item.v)) => v,
            _ => self.items[i].pose(self.time()),
        }
    }

    fn time(&self) -> f32 {
        self.frame as f32 + self.between
    }

    fn skeleton(&self) -> (Vec<Bone>, Vec<Mat>) {
        let bones: Vec<Bone> = self.items.iter().enumerate().filter(|x| x.1.kind == 9).filter_map(|(n, it)| Bone::parse(&it.name, &it.mesh, self.pose(n))).collect();
        let mats = rig::matrices(&bones);
        (bones, mats)
    }

    fn texture(&mut self, ctx: &egui::Context, id: &str) -> Option<egui::TextureId> {
        if id.is_empty() {
            return None;
        }
        if !self.textures.contains_key(id) {
            let bmp = decode_base64(&data(&format!("texture {id}"))?)?;
            let px = bmp.get(54..54 + 256 * 256 * 3)?;
            let mut rgb = Vec::with_capacity(px.len());
            for row in px.chunks(256 * 3).rev() {
                row.chunks(3).for_each(|c| rgb.extend([c[2], c[1], c[0]]));
            }
            let options = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
            let handle = ctx.load_texture(id, egui::ColorImage::from_rgb([256, 256], &rgb), options);
            self.textures.insert(id.to_string(), handle);
        }
        self.textures.get(id).map(|t| t.id())
    }

    fn view(&self, p: V) -> V {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let (a, b) = (p[0] * cy - p[2] * sy, p[0] * sy + p[2] * cy);
        [a, p[1] * cp - b * sp, p[1] * sp + b * cp]
    }

    /// Posisi di ruang kamera, relatif titik yang dilihat.
    fn eye(&self, p: V) -> V {
        self.view(std::array::from_fn(|k| p[k] - self.target[k]))
    }

    fn project(&self, p: V, rect: Rect) -> Option<(Pos2, f32)> {
        let q = self.eye(p);
        let d = self.dist - q[2];
        let f = rect.height() * 1.3;
        (d > 0.5).then(|| (pos2(rect.center().x + q[0] * f / d, rect.center().y - q[1] * f / d), d))
    }

    fn viewport(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let response = ui.interact(rect, ui.id().with("view"), Sense::click_and_drag());
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, BG);
        let (zoom, pinching) = ui.input(|i| (i.zoom_delta() * (1.0_f32 + i.smooth_scroll_delta.y * 0.002_f32), i.multi_touch().is_some()));
        if response.contains_pointer() || pinching {
            self.dist = (self.dist / zoom).clamp(3.0, 60.0);
        }
        if self.grid {
            for i in -10..=10 {
                let t = i as f32;
                for (a, b, axis) in [([t, 0., -10.], [t, 0., 10.], AXIS[2]), ([-10., 0., t], [10., 0., t], AXIS[0])] {
                    if let (Some(a), Some(b)) = (self.project(a, rect), self.project(b, rect)) {
                        painter.line_segment([a.0, b.0], Stroke::new(1.0_f32, if i == 0 { axis } else { Color32::from_gray(46) }));
                    }
                }
            }
        }
        let ctx = ui.ctx().clone();
        let (bones, mats) = self.skeleton();
        // (jarak, titik layar, warna, uv, tekstur) lalu diurutkan dari jauh ke dekat
        let mut faces: Vec<(((u8, f32), f32), [Pos2; 3], [Color32; 3], [Pos2; 3], Option<egui::TextureId>)> = Vec::new();
        let smooth: std::collections::HashSet<usize> = self.last.lines().skip(1).enumerate().filter(|(_, l)| l.split(';').nth(15) == Some("1")).map(|(i, _)| i).collect();
        let mut outline = Vec::new();
        for n in 0..self.items.len() {
            let (kind, mesh, tex) = {
                let it = &self.items[n];
                let same_model = self.items.get(self.selected).is_some_and(|s| !s.group.is_empty() && s.group == it.group);
                if it.hidden || (self.solo && n != self.selected && !same_model) {
                    continue;
                }
                (it.kind, it.mesh.clone(), it.tex.clone())
            };
            let base = self.pose(n);
            if kind == 9 {
                continue;
            }
            if matches!(kind, 6 | 7 | 10 | 11) {
                if let Some((p, _)) = self.project([base[0], base[1], base[2]], rect) {
                    let mark = if kind != 7 { I_FLARE } else { I_VIDEOCAM };
                    painter.text(p, Align2::CENTER_CENTER, mark, icon_font(22.0), if n == self.selected { BLUE } else { DIM });
                }
                continue;
            }
            let texture = if self.solid { None } else { self.texture(&ctx, &tex) };
            // mode solid: satu warna rata-rata dari teksturnya
            let average = if self.solid && !tex.is_empty() { Some(self.average(&tex)) } else { None };
            let key = format!("{kind}{mesh}");
            self.geo.entry(key.clone()).or_insert_with(|| {
                let raw = data(&format!("geom {kind}\n{mesh}")).unwrap_or_default();
                let mut parts = raw.split(';').map(|p| p.split(',').filter_map(|x| x.parse().ok()).collect::<Vec<f32>>());
                let n = parts.next().unwrap_or_default();
                let lines = parts.next().unwrap_or_default();
                let edges: Edges = lines.chunks_exact(6).map(|e| edge([e[0], e[1], e[2]], [e[3], e[4], e[5]])).collect();
                let tris: Vec<Tri> = n.chunks_exact(27).map(|t| {
                    let take = |o: usize| [t[o], t[o + 1], t[o + 2]];
                    ([take(0), take(9), take(18)], [take(3), take(12), take(21)], take(6))
                }).collect();
                (tris, edges)
            });
            let it = &self.items[n];
            let (tris, edges) = &self.geo[&key];
            // edit mode bekerja di bentuk diam
            let bind = if self.em.is_some() { "" } else { it.bind.as_str() };
            let soft = smooth.contains(&n);
            let mut shared: std::collections::HashMap<[i32; 3], Vec<V>> = Default::default();
            if soft {
                for (tri, _, flat) in tris {
                    for &p in tri {
                        shared.entry(render::spot_key(p)).or_default().push(*flat);
                    }
                }
            }
            let level = if soft { 0 } else if tris.len() > 400 { 0 } else if tris.len() > 60 { u8::from(!self.solid) } else if texture.is_none() { 2 } else { 3 };
            for copy in 0..it.array.clamp(1, 10) {
                for side in 0..(1 + it.mirror as u32) {
                    let mut v = base;
                    v[0] += copy as f32 * it.gap;
                    if side == 1 {
                        v[0] = -v[0];
                        v[4] = -v[4];
                        v[5] = -v[5];
                    }
                    let turn = [0., 0., 0., v[3], v[4], v[5], 1., 1., 1.];
                    for (tri, normals, flat) in tris {
                        let shade = |k: usize| {
                            let q = self.view(world(normals[k], &turn));
                            let q = if q[2] < 0.0 { q.map(|x| -x) } else { q };
                            let diffuse = (-0.4 * q[0] + 0.65 * q[1] + 0.65 * q[2]).max(0.0) / 1.0;
                            let spec = q[2].max(0.0).powf(4.0 + 60.0 * (1.0 - it.rough)) * (1.0 - it.rough) * (0.15 + 0.35 * it.metal);
                            let light = if self.flat { 1.0 } else { 0.38 + 0.62 * diffuse };
                            let spec = if self.flat || self.solid { 0.0 } else { spec };
                            let paint = average.unwrap_or(it.color);
                            let c = |s: u32| ((((paint >> s) & 255) as f32 * light + 255.0 * spec).min(255.0)) as u8;
                            Color32::from_rgb(c(16), c(8), c(0))
                        };
                        let mut fill = shade(0);
                        // smooth: warna dihitung per titik lalu digradasi
                        let corners = soft.then(|| tri.map(|p| {
                            let q = self.view(world(render::blend_normal(shared.get(&render::spot_key(p)), *flat), &turn));
                            let q = if q[2] < 0.0 { q.map(|x| -x) } else { q };
                            let light = 0.38 + 0.62 * (-0.4 * q[0] + 0.65 * q[1] + 0.65 * q[2]).max(0.0);
                            let paint = average.unwrap_or(it.color);
                            let c = |s: u32| (((paint >> s) & 255) as f32 * light).min(255.0) as u8;
                            let (r, g, b) = (c(16), c(8), c(0));
                            if self.solid { let g = ((r as u32 * 30 + g as u32 * 59 + b as u32 * 11) / 100) as u8; Color32::from_gray(g) } else { Color32::from_rgb(r, g, b) }
                        }));
                        if self.solid {
                            // mode solid: hitam putih saja
                            let g = ((fill.r() as u32 * 30 + fill.g() as u32 * 59 + fill.b() as u32 * 11) / 100) as u8;
                            fill = Color32::from_rgb(g, g, g);
                        }
                        let axis = {
                            let a = flat.map(f32::abs);
                            if a[0] >= a[1] && a[0] >= a[2] { 0 } else if a[1] >= a[2] { 1 } else { 2 }
                        };
                        let mut parts = Vec::new();
                        // segitiga besar dipecah supaya urutan gambarnya tidak salah
                        let w3 = tri.map(|p| world(p, &v));
                        let longest = (0..3).map(|k| (0..3).map(|c| (w3[k][c] - w3[(k + 1) % 3][c]).powi(2)).sum::<f32>().sqrt()).fold(0.0f32, f32::max);
                        let need = if soft || self.items.len() > 150 { 0.0 } else { (longest / 1.5).max(1.0).log2().ceil().min(3.0) } as u8;
                        split(*tri, level.max(need), &mut parts);
                        // lantai (menghadap atas, rendah, terlihat dari atas) digambar duluan, urut tinggi
                        let up = self.view(world(*flat, &turn));
                        let seen = self.eye(w3[0]);
                        let normal = world(*flat, &turn);
                        let length = normal.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                        let floor = normal[1] / length > 0.99
                            && w3.iter().all(|p| p[1] < 0.3)
                            && -seen[0] * up[0] - seen[1] * up[1] + (self.dist - seen[2]) * up[2] > 0.0;
                        let layer = if floor { (0u8, (w3[0][1] * 200.0).round()) } else { (1u8, 0.0) };
                        for part in parts {
                            let Some(screen) = part.iter().map(|&p| self.project(rig::deform(bind, &bones, &mats, world(p, &v)), rect)).collect::<Option<Vec<_>>>() else { continue };
                            let uv = part.map(|p| {
                                let x = if axis == 0 { p[2] } else { p[0] };
                                let y = if axis == 1 { p[2] } else { -p[1] };
                                pos2((x + 1.0) * 0.5 * it.tile, (y + 1.0) * 0.5 * it.tile)
                            });
                            let depth = (screen[0].1 + screen[1].1 + screen[2].1) / 3.0;
                            faces.push(((layer, depth), [screen[0].0, screen[1].0, screen[2].0], corners.unwrap_or([fill; 3]), uv, texture));
                        }
                        if n == self.selected || self.wire {
                            // garis biru hanya dari sisi yang menghadap kamera
                            let normal = self.view(world(*flat, &turn));
                            let center = self.eye(world(tri[0], &v));
                            let front = -center[0] * normal[0] - center[1] * normal[1] + (self.dist - center[2]) * normal[2] > 0.0;
                            if front || self.wire {
                                for k in 0..3 {
                                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                                    if edges.contains(&edge(a, b)) {
                                        if let (Some(a), Some(b)) = (self.project(rig::deform(bind, &bones, &mats, world(a, &v)), rect), self.project(rig::deform(bind, &bones, &mats, world(b, &v)), rect)) {
                                            outline.push(([a.0, b.0], n == self.selected));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        faces.sort_by(|a, b| {
            let ((la, da), (lb, db)) = (a.0, b.0);
            la.0.cmp(&lb.0).then(la.1.total_cmp(&lb.1)).then(db.total_cmp(&da))
        });
        if !self.wire {
            let mut mesh = egui::Mesh::default();
            for (_, points, fill, uv, texture) in &faces {
                let id = texture.unwrap_or_default();
                if id != mesh.texture_id && !mesh.vertices.is_empty() {
                    painter.add(Shape::mesh(std::mem::take(&mut mesh)));
                }
                mesh.texture_id = id;
                let start = mesh.vertices.len() as u32;
                for k in 0..3 {
                    let uv = if texture.is_some() { uv[k] } else { egui::epaint::WHITE_UV };
                    mesh.vertices.push(egui::epaint::Vertex { pos: points[k], uv, color: fill[k] });
                }
                mesh.add_triangle(start, start + 1, start + 2);
            }
            painter.add(Shape::mesh(mesh));
        }
        // partikel bergerak di viewport (di atas geometri)
        for line in self.last.lines().skip(1).filter(|l| l.starts_with("11;")) {
            let f: Vec<&str> = line.split(';').collect();
            let Some(mut v) = f.get(5).map(|t| { let mut v = [0.0f32; 9]; for (i, x) in t.split(',').take(9).enumerate() { v[i] = x.parse().unwrap_or(0.0); } v }) else { continue };
            if let Some(k) = f.get(6).and_then(|t| rig::sample(&rig::parse_keys(t), self.frame as f32)) { v = k; }
            let spec = f.get(12).copied().unwrap_or("");
            let preset = spec.split(':').next().unwrap_or("");
            let sprite = particles::read_sprite(f.get(13).copied().unwrap_or("")).or_else(|| (preset == "studio").then(particles::studio_sprite));
            let mut mesh = egui::Mesh::default();
            let material = f.get(2).and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).unwrap_or(0xb8b8b8);
            for mut d in particles::dots(spec, &v, self.frame as f32, &rig::parse_keys(f.get(6).copied().unwrap_or(""))) {
                d.color = particles::tint(d.color, material);
                let (Some(mid), Some(top)) = (self.project(d.pos, rect), self.project([d.pos[0], d.pos[1] + d.radius, d.pos[2]], rect)) else { continue };
                let r = mid.0.distance(top.0).max(1.5);
                if sprite.is_none() {
                    // bulatan lembut: pusat pekat, cincin tengah, tepi transparan
                    let color = |alpha: f32| {
                        let c = |k: usize| (d.color[k] * alpha) as u8;
                        Color32::from_rgba_premultiplied(c(0), c(1), c(2), if d.add { 0 } else { (alpha * 255.0) as u8 })
                    };
                    let start = mesh.vertices.len() as u32;
                    let mut put = |pos: Pos2, color: Color32| mesh.vertices.push(egui::epaint::Vertex { pos, uv: egui::epaint::WHITE_UV, color });
                    put(mid.0, color(d.alpha));
                    for (size, alpha) in [(0.55, d.alpha * 0.75), (1.0, 0.0)] {
                        for i in 0..14 {
                            let (sin, cos) = (i as f32 / 14.0 * std::f32::consts::TAU).sin_cos();
                            put(mid.0 + egui::vec2(cos * r * size, sin * r * size * d.stretch), color(alpha));
                        }
                    }
                    for i in 0..14 {
                        let (a, b) = (start + 1 + i, start + 1 + (i + 1) % 14);
                        mesh.add_triangle(start, a, b);
                        mesh.add_triangle(a, a + 14, b);
                        mesh.add_triangle(b, a + 14, b + 14);
                    }
                    continue;
                }
                // kisi kecil; warna per titik diambil dari sprite
                let n: u32 = 8;
                let start = mesh.vertices.len() as u32;
                for y in 0..=n {
                    for x in 0..=n {
                        let (u, w) = (x as f32 / n as f32 * 2.0 - 1.0, y as f32 / n as f32 * 2.0 - 1.0);
                        let t = particles::texel(sprite.as_deref(), u * 0.98, w * 0.98);
                        let alpha = d.alpha * t[3];
                        let c = |k: usize| (d.color[k] * t[k] * alpha) as u8;
                        let color = Color32::from_rgba_premultiplied(c(0), c(1), c(2), if d.add { 0 } else { (alpha * 255.0) as u8 });
                        mesh.vertices.push(egui::epaint::Vertex { pos: mid.0 + egui::vec2(u * r, w * r * d.stretch), uv: egui::epaint::WHITE_UV, color });
                    }
                }
                for y in 0..n {
                    for x in 0..n {
                        let i = start + y * (n + 1) + x;
                        mesh.add_triangle(i, i + 1, i + n + 1);
                        mesh.add_triangle(i + 1, i + n + 2, i + n + 1);
                    }
                }
            }
            painter.add(Shape::mesh(mesh));
        }
        for (line, on) in outline {
            painter.line_segment(line, Stroke::new(1.0_f32, if on { BLUE } else { DIM }));
        }

        // tulang digambar paling atas
        let chosen = self.items.get(self.selected).filter(|i| i.kind == 9).map(|i| i.name.as_str());
        for (bone, m) in bones.iter().zip(&mats) {
            if let (Some(a), Some(b)) = (self.project(m.point(bone.head), rect), self.project(m.point(bone.tail), rect)) {
                let color = if chosen == Some(bone.name.as_str()) { Color32::from_rgb(255, 170, 40) } else { Color32::from_rgb(120, 220, 255) };
                let side = (b.0 - a.0).rot90() * 0.09;
                let middle = a.0 + (b.0 - a.0) * 0.2;
                painter.add(Shape::convex_polygon(vec![a.0, middle + side, b.0, middle - side], color.gamma_multiply(0.45), Stroke::new(1.0_f32, color)));
                painter.circle_filled(a.0, 3.5, color);
            }
        }
        self.edit_overlay(&painter, rect);
        if self.em.is_some() {
            if response.drag_started() {
                if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                    self.edit_grab(p, rect);
                }
            }
            if self.em.as_ref().is_some_and(|e| e.drag.is_some()) {
                if let (Some(from), Some(now)) = (ui.input(|i| i.pointer.press_origin()), response.interact_pointer_pos()) {
                    self.edit_drag(now - from, rect);
                }
                if response.drag_stopped() {
                    self.edit_release();
                }
                return;
            }
            if response.clicked() {
                if let Some(p) = response.interact_pointer_pos() {
                    self.edit_tap(p, rect);
                }
            }
        }
        if response.clicked() && self.em.is_none() {
            if let Some(p) = response.interact_pointer_pos() {
                let near = (0..self.items.len())
                    .filter(|&n| !self.items[n].hidden)
                    .filter_map(|n| {
                        let v = self.pose(n);
                        Some((n, self.project([v[0], v[1], v[2]], rect)?.0.distance(p)))
                    })
                    .filter(|x| x.1 < 90.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((n, _)) = near {
                    self.selected = n;
                }
            }
        }
        if response.dragged() && !pinching {
            let d = response.drag_delta();
            if self.tool == Tool::Select || self.em.is_some() || self.selected >= self.items.len() {
                self.yaw -= d.x * 0.008;
                self.pitch = (self.pitch + d.y * 0.008).clamp(-1.4, 1.4);
            } else {
                let i = self.selected;
                let mut v = self.pose(i);
                let k = self.dist / (rect.height() * 1.3);
                let (sy, cy) = self.yaw.sin_cos();
                match self.tool {
                    Tool::Move => {
                        v[0] += (d.x * cy + d.y * sy) * k;
                        v[2] += (-d.x * sy + d.y * cy) * k;
                    }
                    Tool::Rotate => {
                        v[4] += d.x * 0.6;
                        v[3] += d.y * 0.6;
                    }
                    _ => {
                        let f = (1.0 + (d.x - d.y) * 0.006).max(0.1);
                        (6..9).for_each(|a| v[a] *= f);
                    }
                }
                self.edit = Some((i, v));
            }
        }
        if response.drag_stopped() {
            if let Some((i, v)) = self.edit.take() {
                self.set_transform(i, v);
            }
        }
    }

    fn top_bars(&mut self, ui: &mut egui::Ui, side: f32) {
        let p = ui.painter().clone();
        panel(&p, at(12.0, 12.0, 668.0, 58.0));
        let chip = at(578.0, 22.0, 96.0, 38.0);
        p.rect_filled(chip, 9.0, BOX);
        if button(ui, chip, "", if self.mcp { "● MCP: On" } else { "MCP: Off" }, false, true) {
            ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("mcp"), true));
        }
        if button(ui, at(20.0, 19.0, 44.0, 44.0), I_HOME, "", false, true) {
            (self.quit)(ui.ctx());
        }
        p.vline(76.0, 27.0..=55.0, Stroke::new(1.0_f32, LINE));
        let logo = self.logo.get_or_insert_with(|| logo_texture(ui.ctx()));
        p.image(logo.id(), at(86.0, 26.0, 30.0, 30.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        p.text(pos2(120.0, 41.0), Align2::LEFT_CENTER, "RuBlend", title(16.0), TEXT);
        let mut cmd = menu(ui, at(200.0, 22.0, 46.0, 38.0), "", "File", false, &[("Import OBJ / GLB / .m3d", "import"), ("Export .m3d", "export m3d"), ("Export GLB (dengan tekstur)", "export glb"), ("Export OBJ", "export obj"), ("Export script Blender", "export py"), ("Simpan gambar PNG", "export png"), ("Export video MP4", "export mp4"), ("Video MP4 + VFX", "export mp4+vfx"), ("Gambar PNG + VFX", "export png+vfx"), ("Tambah audio di frame ini", "audio add"), ("Hapus semua audio", "audio clear"), ("Ke Dashboard", "quit")]);
        let (i, frame) = (self.selected, self.frame);
        let grouped = self.items.get(i).is_some_and(|it| !it.group.is_empty());
        let edit = [("Undo".to_string(), "undo".to_string()), ("Redo".into(), "redo".into()), ("Duplikat".into(), format!("{} {i}", if grouped { "gdup" } else { "duplicate" })), ("Hapus".into(), format!("{} {i}", if grouped { "gdelete" } else { "delete" }))];
        let edit: Vec<(&str, &str)> = edit.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
        cmd = menu(ui, at(248.0, 22.0, 46.0, 38.0), "", "Edit", false, &edit).or(cmd);
        cmd = menu(ui, at(296.0, 22.0, 62.0, 38.0), "", "Render", false, &[("Simpan gambar PNG", "export png")]).or(cmd);
        cmd = menu(ui, at(360.0, 22.0, 50.0, 38.0), "", "Help", false, &[("Seret: putar kamera", ""), ("Cubit: zoom", ""), ("Pilih alat lalu seret: ubah objek", "")]).or(cmd);
        p.vline(420.0, 27.0..=55.0, Stroke::new(1.0_f32, LINE));
        if button(ui, at(428.0, 19.0, 44.0, 44.0), I_UNDO, "", false, true) {
            cmd = Some("undo".into());
        }
        if button(ui, at(480.0, 19.0, 44.0, 44.0), I_REDO, "", false, true) {
            cmd = Some("redo".into());
        }
        if button(ui, at(526.0, 19.0, 40.0, 44.0), I_SETTINGS, "", false, true) {
            ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("mcp"), true));
        }

        let right = side - 12.0;
        panel(&p, at(right - 296.0, 12.0, 296.0, 58.0));
        let mode = if self.em.is_some() { "Edit Mode" } else { "Object Mode" };
        if button(ui, at(right - 290.0, 18.0, 144.0, 46.0), I_DEPLOYED_CODE, mode, true, true) {
            self.toggle_edit();
        }
        cmd = menu(ui, at(right - 142.0, 22.0, 44.0, 38.0), "", "View", false, &[("Depan", "view front"), ("Samping", "view side"), ("Atas", "view top"), ("Dari kamera", "view camera"), ("Fokus ke objek", "view focus"), ("Reset", "view reset")]).or(cmd);
        let add: Vec<(String, String)> = ["Cube", "Sphere", "Cylinder", "Cone", "Torus", "Plane", "Lampu matahari", "Kamera"].iter().enumerate().map(|(n, s)| (s.to_string(), format!("add {n}"))).chain([("Lampu titik".to_string(), "add 10".to_string()), ("Air mancur".to_string(), "particles fountain".to_string()), ("Api".to_string(), "particles fire".to_string()), ("Asap".to_string(), "particles smoke".to_string()), ("Hujan".to_string(), "particles rain".to_string()), ("Salju".to_string(), "particles snow".to_string()), ("Ledakan".to_string(), "particles explosion".to_string()), ("Percikan".to_string(), "particles sparks".to_string()), ("Efek Studio".to_string(), "particles studio".to_string()), ("Kerangka manusia".to_string(), "humanoid 3".to_string()), ("Kerangka + jari".to_string(), "humanoid 3 jari".to_string()), ("Ikat objek ke tulang".to_string(), "autobind".to_string()), ("Library 3D...".to_string(), "library".to_string())]).collect();
        let add: Vec<(&str, &str)> = add.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
        cmd = menu(ui, at(right - 96.0, 22.0, 40.0, 38.0), "", "Add", false, &add).or(cmd);
        cmd = library_menu(ui, at(right - 190.0, 66.0, 1.0, 1.0)).or(cmd);
        let mut object = edit[2..].to_vec();
        object.extend([("Ganti nama", "rename"), ("Masuk grup", "group"), ("Keluar grup", "ungroup"), ("Hapus keyframe di frame ini", "unkey")]);
        cmd = menu(ui, at(right - 56.0, 22.0, 52.0, 38.0), "", "Object", false, &object).or(cmd);

        match cmd.as_deref() {
            Some("quit") => (self.quit)(ui.ctx()),
            Some("") | None => {}
            Some("import") => {
                (self.host)("import", "", "");
            }
            Some(c) if c.starts_with("audio ") => {
                if let Some(stem) = self.file.as_ref().and_then(|f| f.file_stem()).map(|s| s.to_string_lossy().into_owned()) {
                    if c == "audio add" {
                        (self.host)("audio", &format!("{}", self.frame), &stem);
                    } else {
                        (self.host)("audio_hapus", "", &stem);
                    }
                }
            }
            Some(c) if c.starts_with("export ") => self.export(&c[7..]),
            Some(c) if c.starts_with("view ") => self.look(&c[5..]),
            Some("rename") => {
                if let Some(it) = self.items.get(self.selected) {
                    (self.host)("tanya", &format!("obj:{}", self.selected), &it.name);
                }
            }
            Some("group") => {
                if let Some(it) = self.items.get(self.selected) {
                    (self.host)("tanya", &format!("grp:{}", self.selected), &it.group);
                }
            }
            Some("ungroup") => self.run(&format!("group {}", self.selected)),
            Some("unkey") => {
                self.run(&format!("unkey {} {}", self.selected, self.frame));
            }
            Some("library") => ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("library"), true)),
            Some(c) => {
                self.em = None;
                let adding = c.starts_with("add ") || c.starts_with("asset ");
                self.run(c);
                if adding && self.message.is_empty() {
                    self.selected = self.items.len().saturating_sub(1);
                }
            }
        }
        let _ = frame;

        // chip info objek
        if let Some(it) = self.items.get(self.selected) {
            let v = self.pose(self.selected);
            let text = match self.size().filter(|_| self.measure) {
                Some(s) => format!("Ukuran {:.2} x {:.2} x {:.2}", s[0], s[1], s[2]),
                None => format!("Pos {:.2} · {:.2} · {:.2}    {} objek", v[0], v[1], v[2], self.items.len()),
            };
            let name = p.layout_no_wrap(it.name.clone(), body(13.0), TEXT);
            let info = p.layout_no_wrap(text, mono(12.0), DIM);
            let w = name.size().x + info.size().x + 62.0;
            panel(&p, at(12.0, 83.0, w, 46.0));
            p.circle_filled(pos2(30.0, 106.0), 4.0, BLUE);
            let x = 42.0 + name.size().x + 14.0;
            p.galley(pos2(42.0, 106.0 - name.size().y / 2.0), name, TEXT);
            p.galley(pos2(x, 106.0 - info.size().y / 2.0), info, DIM);
        }
        if !self.message.is_empty() {
            p.text(pos2(14.0, 146.0), Align2::LEFT_CENTER, &self.message, body(13.0), AXIS[0]);
        }
    }

    fn set_solid(&mut self, solid: bool) {
        self.solid = solid;
        let Some(folder) = self.file.as_ref().and_then(|f| f.parent()?.parent()) else { return };
        let mark = folder.join("tekstur_on");
        let result = if solid { std::fs::remove_file(mark).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }) } else { std::fs::write(mark, "") };
        if let Err(e) = result {
            self.message = format!("gagal menyimpan setelan: {e}");
        }
    }

    fn average(&mut self, id: &str) -> u32 {
        *self.averages.entry(id.to_string()).or_insert_with(|| {
            let Some(bmp) = data(&format!("thumb {id}")).and_then(|s| decode_base64(&s)) else { return 0xb8b8b8 };
            let pixels = bmp.get(54..).unwrap_or_default().chunks_exact(3);
            let n = pixels.len().max(1) as u32;
            let sum = pixels.fold([0u32; 3], |s, p| [s[0] + p[2] as u32, s[1] + p[1] as u32, s[2] + p[0] as u32]);
            ((sum[0] / n) << 16) | ((sum[1] / n) << 8) | (sum[2] / n)
        })
    }

    fn center(&self) -> V {
        if self.selected < self.items.len() {
            let v = self.pose(self.selected);
            [v[0], v[1], v[2]]
        } else {
            [0.0; 3]
        }
    }

    fn look(&mut self, what: &str) {
        match what {
            "front" => (self.yaw, self.pitch) = (0.0, 0.0),
            "side" => (self.yaw, self.pitch) = (std::f32::consts::FRAC_PI_2, 0.0),
            "top" => (self.yaw, self.pitch) = (0.0, 1.4),
            "focus" => self.target = self.center(),
            "camera" => match self.items.iter().find(|i| i.kind == 7).map(|i| i.pose(self.time())) {
                Some(v) => {
                    self.target = [0.0; 3];
                    (self.pitch, self.yaw) = (v[3].to_radians(), v[4].to_radians());
                    self.dist = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().clamp(3.0, 60.0);
                }
                None => self.message = "Belum ada kamera. Ketuk Set camera.".into(),
            },
            _ => {
                self.target = [0.0; 3];
                (self.yaw, self.pitch, self.dist) = (0.7, 0.5, 14.0);
            }
        }
    }

    /// Ukuran (lebar, tinggi, dalam) objek terpilih beserta bagian modelnya.
    fn size(&self) -> Option<V> {
        let chosen = self.items.get(self.selected)?;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (n, it) in self.items.iter().enumerate() {
            if n != self.selected && (chosen.group.is_empty() || it.group != chosen.group) {
                continue;
            }
            let (tris, _) = self.geo.get(&format!("{}{}", it.kind, it.mesh))?;
            let v = self.pose(n);
            for p in tris.iter().flat_map(|t| t.0) {
                let p = world(p, &v);
                (0..3).for_each(|k| {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                });
            }
        }
        (lo[0] <= hi[0]).then(|| std::array::from_fn(|k| hi[k] - lo[k]))
    }

    pub(super) fn answer(&mut self, key: &str, text: &str) {
        if let Some(i) = key.strip_prefix("mat:") {
            self.run(&format!("savemat {i} {}", text.trim()));
        } else if let Some(i) = key.strip_prefix("grp:") {
            self.run(&format!("group {i} {}", text.trim()));
        } else if let Some(i) = key.strip_prefix("obj:") {
            self.run(&format!("name {i} {}", text.trim()));
        } else if key == "move" {
            let n: Vec<f32> = text.split_whitespace().filter_map(|x| x.replace(',', ".").parse().ok()).collect();
            match n[..] {
                [x, y, z] => self.move_selection([x, y, z]),
                _ => self.message = "Isi 3 angka, contoh: 0 0.5 0".into(),
            }
        }
    }

    fn export_step(&mut self, ctx: &egui::Context) {
        let Some((next, last, saved, folder, fx)) = JOB.with(|j| j.borrow_mut().take()) else { return };
        render::FX.with(|f| f.set(fx));
        let ok = data(&format!("png {next}\n{saved}")).and_then(|s| decode_base64(&s)).is_some_and(|png| std::fs::write(folder.join(format!("{next:04}.png")), png).is_ok());
        render::FX.with(|f| f.set(Default::default()));
        let mut cancel = false;
        egui::Window::new("Export video").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(format!("Merender frame {next} dari {last}"));
            ui.add(egui::ProgressBar::new(next as f32 / last as f32).show_percentage().desired_width(320.0));
            cancel = ui.button("Batal").clicked();
        });
        if cancel {
            self.message = "export dibatalkan".into();
        } else if !ok {
            self.message = "gagal merender video".into();
        } else if next < last {
            JOB.with(|j| *j.borrow_mut() = Some((next + 1, last, saved, folder, fx)));
            ctx.request_repaint();
        } else {
            let stem = self.file.as_ref().and_then(|f| f.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            (self.host)("ekspor", "rublend.mp4", &stem);
        }
    }

    fn export(&mut self, kind: &str) {
        if let Some(base) = kind.strip_suffix("+vfx") {
            render::FX.with(|f| f.set(render::Fx::cinema()));
            self.export(base);
            render::FX.with(|f| f.set(Default::default()));
            return;
        }
        let Some(saved) = data("save") else { return };
        if kind == "mp4" {
            // frame 1 sampai keyframe terakhir, maksimal 10 detik
            let last = saved.lines().skip(1).filter_map(|l| l.split(';').nth(6)).flat_map(rig::parse_keys).map(|k| k.0).chain(saved.lines().skip(1).filter_map(|l| l.split(';').nth(12)).flat_map(|t| crate::shape::parse(t).into_iter().flat_map(|s| s.keys).map(|k| k.0))).max().unwrap_or(0).max(if saved.lines().any(|l| l.starts_with("11;")) { 96 } else { 0 }).min(240);
            let Some(root) = self.file.as_ref().and_then(|f| f.parent()).and_then(|f| f.parent()) else { return };
            let folder = root.join("frames");
            let _ = std::fs::remove_dir_all(&folder);
            if last > 0 && std::fs::create_dir_all(&folder).is_ok() {
                JOB.with(|j| *j.borrow_mut() = Some((1, last, saved, folder, render::FX.with(|f| f.get()))));
            } else {
                self.message = "gagal: butuh animasi (keyframe) dulu".into();
            }
            return;
        }
        let bytes = match kind {
            "m3d" => Some(saved.into_bytes()),
            "glb" => data(&format!("glb\n{saved}")).and_then(|s| decode_base64(&s)),
            "obj" => data(&format!("obj\n{saved}")).map(String::into_bytes),
            "py" => data(&format!("blender\n{saved}")).map(String::into_bytes),
            _ => data(&format!("png {}\n{saved}", self.frame)).and_then(|s| decode_base64(&s)),
        };
        let Some(bytes) = bytes else {
            self.message = "gagal menyiapkan file".into();
            return;
        };
        let Some(folder) = self.file.as_ref().and_then(|f| f.parent()).and_then(|f| f.parent()) else { return };
        match std::fs::write(folder.join("export.tmp"), bytes) {
            Ok(()) => {
                (self.host)("ekspor", &format!("rublend.{kind}"), "");
            }
            Err(e) => self.message = format!("gagal export: {e}"),
        }
    }

    pub(super) fn import(&mut self, name: &str, bytes: &[u8]) {
        let lower = name.to_lowercase();
        let base: String = name.rsplit_once('.').map_or(name, |x| x.0).split_whitespace().collect::<Vec<_>>().join(" ");
        if bytes.len() > 2_000_000 {
            self.message = "File maksimal 2 MB.".into();
        } else if lower.ends_with(".obj") {
            self.run(&format!("importobj {base}\n{}", String::from_utf8_lossy(bytes)));
        } else if lower.ends_with(".glb") {
            self.run(&format!("importglb {base}\n{}", base64(bytes)));
        } else {
            self.message = "Pilih file .obj, .glb, atau .m3d".into();
        }
    }

    fn mcp_window(&mut self, ctx: &egui::Context) {
        let id = egui::Id::new("mcp");
        let mut open = ctx.memory(|m| m.data.get_temp::<bool>(id)).unwrap_or(false);
        if !open {
            return;
        }
        // "on|off", url, status, lalu log
        let info = (self.host)("mcpInfo", "", "");
        let mut lines = info.lines();
        let on = lines.next() == Some("on");
        let url = lines.next().unwrap_or("").to_string();
        let status = lines.next().unwrap_or("").to_string();
        egui::Window::new("MCP Server").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.set_min_width(520.0);
            ui.label("AI mengubah project yang sedang dibuka ini.");
            if ui.add_sized([520.0, 42.0], egui::Button::new(if on { "Matikan" } else { "Nyalakan" }).selected(on)).clicked() {
                self.message = (self.host)("mcp", "", "");
            }
            if !url.is_empty() {
                ui.label(egui::RichText::new(&url).font(mono(11.0)));
                if ui.button("Salin URL (jangan dibagikan)").clicked() {
                    (self.host)("salin", &url, "");
                }
            }
            if !status.is_empty() {
                ui.label(status);
            }
            ui.horizontal(|ui| {
                if ui.button("Atur domain relay").clicked() {
                    (self.host)("domain", "", "");
                }
                if ui.button("Salin token Worker").clicked() {
                    (self.host)("token", "", "");
                }
            });
            ui.separator();
            for line in lines.take(8) {
                ui.label(egui::RichText::new(line).font(mono(11.0)).color(DIM));
            }
        });
        ctx.memory_mut(|m| m.data.insert_temp(id, open));
    }

    /// Perubahan dari MCP (atau relay) masuk ke layar dan file.
    fn sync(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        if now - self.checked < 0.5 || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.checked = now;
        self.mcp = (self.host)("mcpInfo", "", "").starts_with("on");
        if data("save").is_some_and(|s| s != self.last) {
            self.refresh();
            self.save_file();
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        panel(&p, at(12.0, 221.0, 110.0, 278.0));
        let cells = [
            (I_ARROW_SELECTOR_TOOL, Some(Tool::Select)), (I_MY_LOCATION, None),
            (I_OPEN_WITH, Some(Tool::Move)), (I_R360, Some(Tool::Rotate)),
            (I_ZOOM_OUT_MAP, Some(Tool::Scale)), (I_STRAIGHTEN, None),
        ];
        for (n, (icon, tool)) in cells.iter().enumerate() {
            let r = at(17.0 + (n % 2) as f32 * 52.0, 226.0 + (n / 2) as f32 * 52.0, 48.0, 48.0);
            let special = *icon == I_MY_LOCATION || *icon == I_STRAIGHTEN;
            let on = *tool == Some(self.tool) || (*icon == I_STRAIGHTEN && self.measure);
            if button(ui, r, icon, "", on, tool.is_some() || special) {
                match tool {
                    Some(t) => self.tool = *t,
                    None if *icon == I_STRAIGHTEN => self.measure = !self.measure,
                    None => {
                        let center = self.center();
                        self.target = if self.target == center { [0.0; 3] } else { center };
                    }
                }
            }
        }
        p.hline(22.0..=112.0, 386.0, Stroke::new(1.0_f32, LINE));
        for (n, icon) in [I_UNFOLD_MORE, I_ROUNDED_CORNER, I_CONTENT_CUT, I_ADD_BOX].iter().enumerate() {
            let r = at(17.0 + (n % 2) as f32 * 52.0, 394.0 + (n / 2) as f32 * 52.0, 48.0, 48.0);
            // extrude, inset, loop cut, tambah kubus
            if button(ui, r, icon, "", false, true) {
                match n {
                    0 => self.quick(0, "Extrude"),
                    1 => self.quick(0, "Inset"),
                    2 => self.quick(1, "Loop cut"),
                    _ => {
                        self.em = None;
                        self.run("add 0");
                        self.selected = self.items.len().saturating_sub(1);
                    }
                }
            }
        }
    }

    fn view_tools(&mut self, ui: &mut egui::Ui, side: f32) {
        let p = ui.painter().clone();
        let x = side / 2.0 - 60.0;
        panel(&p, at(x, 78.0, 330.0, 58.0));
        if button(ui, at(x + 6.0, 83.0, 48.0, 48.0), I_GRID_ON, "", false, true) {
            self.grid = !self.grid;
        }
        if button(ui, at(x + 58.0, 83.0, 48.0, 48.0), I_LAYERS, "", self.solo, true) {
            self.solo = !self.solo;
        }
        p.vline(x + 114.0, 95.0..=119.0, Stroke::new(1.0_f32, LINE));
        if button(ui, at(x + 122.0, 83.0, 48.0, 48.0), I_GRID_4X4, "", self.wire, true) {
            self.wire = true;
        }
        // lingkaran = solid (ringan), setengah lingkaran = dengan tekstur
        if button(ui, at(x + 174.0, 83.0, 48.0, 48.0), I_CIRCLE, "", !self.wire && self.solid, true) {
            self.wire = false;
            self.set_solid(true);
        }
        if button(ui, at(x + 226.0, 83.0, 48.0, 48.0), I_CONTRAST, "", !self.wire && !self.solid, true) {
            self.wire = false;
            self.set_solid(false);
        }
        if button(ui, at(x + 278.0, 83.0, 46.0, 48.0), I_FLARE, "", self.flat, true) {
            self.flat = !self.flat;
        }

        // gizmo sumbu dan Set camera
        let g = side - 192.0;
        panel(&p, at(g, 80.0, 180.0, 170.0));
        let c = pos2(g + 90.0, 138.0);
        p.circle_filled(c, 46.0, BG);
        for (axis, (dir, name)) in [([1., 0., 0.], "X"), ([0., 0., -1.], "Y"), ([0., 1., 0.], "Z")].iter().enumerate() {
            let q = self.view(*dir);
            let end = c + vec2(q[0], -q[1]) * 34.0;
            p.line_segment([c, end], Stroke::new(2.0_f32, AXIS[axis]));
            p.circle_filled(end, 9.0, AXIS[axis]);
            p.text(end, Align2::CENTER_CENTER, *name, mono(10.0), BG);
        }
        p.circle_filled(c, 3.0, TEXT);
        let r = at(g + 34.0, 196.0, 112.0, 44.0);
        p.rect_filled(r, 10.0, BOX);
        if button(ui, r, I_VIDEOCAM, "Set camera", false, true) {
            let camera = self.items.iter().position(|i| i.kind == 7);
            if camera.is_none() {
                self.run("add 7");
            }
            if let Some(n) = self.items.iter().position(|i| i.kind == 7) {
                let (y, z) = (self.dist * self.pitch.sin(), self.dist * self.pitch.cos());
                self.set_transform(n, [z * self.yaw.sin(), y, z * self.yaw.cos(), self.pitch.to_degrees(), self.yaw.to_degrees(), 0., 1., 1., 1.]);
            }
        }
    }

    fn side_panel(&mut self, ui: &mut egui::Ui, left: f32, height: f32) {
        let p = ui.painter().clone();
        let outer = at(left, 12.0, 320.0, height - 108.0);
        panel(&p, outer);
        // cegah ketukan di panel tembus ke viewport
        ui.interact(outer, ui.id().with("side"), Sense::click_and_drag());
        let x = left + 12.0;
        p.text(pos2(x, 34.0), Align2::LEFT_CENTER, "Outliner", title(16.0), TEXT);
        p.text(pos2(left + 306.0, 34.0), Align2::RIGHT_CENTER, format!("{} Objects", self.items.len()), mono(11.0), DIM);
        let list = at(left + 8.0, 50.0, 304.0, 200.0);
        p.rect(list, 10.0, Color32::from_rgb(34, 35, 39), Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
        p.text(pos2(x + 4.0, 72.0), Align2::LEFT_CENTER, I_FOLDER_OPEN, icon_font(17.0), DIM);
        p.text(pos2(x + 28.0, 72.0), Align2::LEFT_CENTER, "Scene Collection", title(13.0), TEXT);
        let mut pick = None;
        let mut eye = None;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at(left + 14.0, 92.0, 292.0, 154.0)));
        child.set_clip_rect(at(left + 14.0, 92.0, 292.0, 154.0));
        egui::ScrollArea::vertical().id_salt("outliner").show(&mut child, |ui| {
            for (n, it) in self.items.iter().enumerate() {
                let (r, row) = ui.allocate_exact_size(vec2(292.0, 44.0), Sense::click());
                let r = r.shrink2(vec2(0.0, 2.0));
                let on = n == self.selected;
                ui.painter().rect(r, 8.0, if on { Color32::from_rgb(40, 48, 78) } else { PANEL }, Stroke::new(1.0_f32, if on { BLUE } else { LINE }), StrokeKind::Inside);
                let color = if it.hidden { OFF } else { TEXT };
                let kind = match it.kind { 6 | 10 | 11 => I_FLARE, 7 => I_VIDEOCAM, _ => I_DEPLOYED_CODE };
                ui.painter().text(pos2(r.left() + 18.0, r.center().y), Align2::CENTER_CENTER, kind, icon_font(16.0), color);
                ui.painter().text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, &it.name, body(13.0), color);
                let e = Rect::from_center_size(pos2(r.right() - 22.0, r.center().y), vec2(36.0, 36.0));
                if button(ui, e, if it.hidden { I_VISIBILITY_OFF } else { I_VISIBILITY }, "", false, true) {
                    eye = Some(n);
                } else if row.clicked() {
                    pick = Some(n);
                }
            }
        });
        if let Some(n) = pick {
            self.selected = n;
        }
        if let Some(n) = eye {
            self.run(&format!("hide {n}"));
        }

        p.text(pos2(x, 274.0), Align2::LEFT_CENTER, "Properties", title(15.0), TEXT);
        p.rect_stroke(at(left + 8.0, 292.0, 304.0, 50.0), 10.0, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
        for (n, name) in ["Transform", "Material", "Modifiers", "Render"].iter().enumerate() {
            let r = at(left + 12.0 + n as f32 * 74.0, 296.0, 72.0, 42.0);
            if button(ui, r, "", name, self.tab == n, true) {
                self.tab = n;
            }
        }
        let i = self.selected;
        if i >= self.items.len() {
            p.text(pos2(x, 370.0), Align2::LEFT_CENTER, "Belum ada objek. Ketuk Add.", body(13.0), DIM);
            return;
        }
        let area = Rect::from_min_max(pos2(x, 348.0), pos2(left + 308.0, outer.bottom() - 8.0));
        match self.tab {
            0 => self.transform_tab(ui, area),
            1 => self.material_tab(ui, area),
            2 => self.modifier_tab(ui, area),
            _ => {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
                child.label("Gambar 1280x720 dari objek Camera (kalau ada).");
                if child.add_sized([area.width(), 42.0], egui::Button::new("Simpan gambar PNG")).clicked() {
                    self.export("png");
                }
            }
        }
    }

    fn transform_tab(&mut self, ui: &mut egui::Ui, area: Rect) {
        let i = self.selected;
        let mut v = self.pose(i);
        let (mut changed, mut done) = (false, false);
        for (row, name) in ["Location", "Rotation", "Scale"].iter().enumerate() {
            let y = area.top() + row as f32 * 78.0;
            ui.painter().text(pos2(area.left(), y + 10.0), Align2::LEFT_CENTER, *name, body(12.0), DIM);
            for axis in 0..3 {
                let r = at(area.left() + axis as f32 * 100.0, y + 22.0, 96.0, 48.0);
                ui.painter().rect_filled(r, 8.0, BOX);
                ui.painter().circle_filled(pos2(r.left() + 12.0, r.center().y), 3.0, AXIS[axis]);
                ui.painter().text(pos2(r.left() + 20.0, r.center().y), Align2::LEFT_CENTER, ["X", "Y", "Z"][axis], body(12.0), DIM);
                let value = &mut v[row * 3 + axis];
                let drag = egui::DragValue::new(value).speed(if row == 1 { 1.0 } else { 0.03 }).fixed_decimals(if row == 1 { 0 } else { 2 });
                let response = ui.put(Rect::from_min_max(pos2(r.left() + 34.0, r.top() + 6.0), pos2(r.right() - 4.0, r.bottom() - 6.0)), drag);
                changed |= response.changed();
                done |= response.drag_stopped() || response.lost_focus();
            }
        }
        // satu seretan angka = satu langkah undo
        if changed {
            self.edit = Some((i, v));
        }
        if done {
            if let Some((n, v)) = self.edit.take() {
                self.set_transform(n, v);
            }
        }
    }

    /// Slider yang baru mengirim perintah saat dilepas.
    fn slide(&mut self, ui: &mut egui::Ui, id: u8, now: f32, range: std::ops::RangeInclusive<f32>, text: &str) -> Option<f32> {
        let mut value = match self.slider {
            Some((n, v)) if n == id => v,
            _ => now,
        };
        let r = ui.add(egui::Slider::new(&mut value, range).text(text).max_decimals(2));
        if r.dragged() {
            self.slider = Some((id, value));
        }
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            self.slider = None;
            return Some(value);
        }
        None
    }

    fn material_tab(&mut self, ui: &mut egui::Ui, area: Rect) {
        let i = self.selected;
        let (color, rough, metal, tile) = {
            let it = &self.items[i];
            (it.color, it.rough, it.metal, it.tile)
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        let ctx = ui.ctx().clone();
        let mut cmd = None;
        egui::ScrollArea::vertical().id_salt("material").show(&mut child, |ui| {
            let materials = data("materials").unwrap_or_default();
            egui::Grid::new("swatch").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for (n, m) in materials.split(',').enumerate() {
                    let x: Vec<&str> = m.split(':').collect();
                    let (name, tex) = (x[0], x.get(1).copied().unwrap_or(""));
                    let rgb: u32 = x.get(2).and_then(|s| s.parse().ok()).unwrap_or(0xffffff);
                    let (r, response) = ui.allocate_exact_size(vec2(92.0, 56.0), Sense::click());
                    let top = Rect::from_min_size(r.min, vec2(92.0, 40.0));
                    match self.texture(&ctx, tex) {
                        Some(id) => {
                            ui.painter().image(id, top, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 0.45)), Color32::WHITE);
                        }
                        None => {
                            ui.painter().rect_filled(top, 8.0, Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
                        }
                    }
                    ui.painter().text(pos2(r.center().x, r.bottom() - 7.0), Align2::CENTER_CENTER, name, body(10.0), TEXT);
                    if response.clicked() {
                        cmd = Some(format!("preset {i} {}", name.replace(' ', "")));
                    }
                    if n % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            if ui.add_sized([area.width() - 12.0, 36.0], egui::Button::new("Simpan material ini")).clicked() {
                (self.host)("tanya", &format!("mat:{i}"), "");
            }
            for name in data("saved").unwrap_or_default().split(',').filter(|n| !n.is_empty()) {
                if ui.button(format!("Hapus simpanan: {name}")).clicked() {
                    cmd = Some(format!("delmat {name}"));
                }
            }
            let rgb = (color & 0xffffff) as i32 | (0xff00_0000u32 as i32);
            if let Some(r) = self.slide(ui, 1, rough, 0.0..=1.0, "Roughness") {
                cmd = Some(format!("mat {i} {rgb} {r} {metal}"));
            }
            if let Some(m) = self.slide(ui, 2, metal, 0.0..=1.0, "Metallic") {
                cmd = Some(format!("mat {i} {rgb} {rough} {m}"));
            }
            if let Some(t) = self.slide(ui, 3, tile, 0.25..=6.0, "Tiling") {
                cmd = Some(format!("tile {i} {t}"));
            }
        });
        if let Some(c) = cmd {
            self.run(&c);
        }
    }

    fn modifier_tab(&mut self, ui: &mut egui::Ui, area: Rect) {
        let i = self.selected;
        let (array, gap, mirror) = {
            let it = &self.items[i];
            (it.array.max(1), it.gap, it.mirror)
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut cmd = None;
        if let Some(a) = self.slide(&mut child, 4, array as f32, 1.0..=10.0, "Array jumlah") {
            cmd = Some(format!("mod {i} {} {gap} {}", a.round(), mirror as u8));
        }
        if let Some(g) = self.slide(&mut child, 5, gap, 0.5..=6.0, "Array jarak X") {
            cmd = Some(format!("mod {i} {array} {g} {}", mirror as u8));
        }
        child.add_space(8.0);
        if child.add_sized([area.width(), 38.0], egui::Button::new(if mirror { "Mirror X: aktif" } else { "Mirror X: mati" }).selected(mirror)).clicked() {
            cmd = Some(format!("mod {i} {array} {gap} {}", !mirror as u8));
        }
        if let Some(c) = cmd {
            self.run(&c);
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui, width: f32, height: f32) {
        let p = ui.painter().clone();
        let top = height - 70.0;
        panel(&p, at(12.0, top, width - 24.0, 58.0));
        ui.interact(at(12.0, top, width - 24.0, 58.0), ui.id().with("timeline"), Sense::click_and_drag());
        let y = top + 5.0;
        if button(ui, at(24.0, y, 48.0, 48.0), I_RADIO_BUTTON_CHECKED, "", self.autokey, true) {
            self.autokey = !self.autokey;
        }
        if button(ui, at(76.0, y, 48.0, 48.0), I_SKIP_PREVIOUS, "", false, true) {
            self.frame = 1;
        }
        let playing = self.playing.is_some();
        if button(ui, at(128.0, y, 48.0, 48.0), if playing { I_PAUSE } else { I_PLAY_ARROW }, "", true, true) {
            self.playing = if playing { None } else { Some(ui.input(|i| i.time)) };
            self.between = 0.0;
        }
        if button(ui, at(180.0, y, 48.0, 48.0), I_SKIP_NEXT, "", false, true) {
            self.frame = 250;
        }
        let i = self.selected;
        if button(ui, at(232.0, y, 48.0, 48.0), I_ADD_CIRCLE, "", false, i < self.items.len()) {
            let v = self.pose(i);
            let list: Vec<String> = v.iter().map(f32::to_string).collect();
            self.run(&format!("set {i} {}", list.join(" ")));
            self.run(&format!("key {i} {}", self.frame));
        }
        let chip = at(292.0, y + 2.0, 100.0, 44.0);
        p.rect_filled(chip, 8.0, BOX);
        p.text(chip.center(), Align2::CENTER_CENTER, format!("Frame {:03}", self.frame), mono(12.0), TEXT);
        let end = at(width - 190.0, y + 2.0, 166.0, 44.0);
        p.rect_filled(end, 8.0, BOX);
        p.text(end.center(), Align2::CENTER_CENTER, "24 fps | End 250", mono(12.0), DIM);
        let track = Rect::from_min_max(pos2(408.0, y), pos2(width - 208.0, y + 48.0));
        let scrub = ui.interact(track, ui.id().with("scrub"), Sense::click_and_drag());
        let x = |f: u32| track.left() + (f as f32 - 1.0) / 249.0 * track.width();
        p.rect_filled(at(track.left(), y + 21.0, track.width(), 6.0), 3.0, BOX);
        p.rect_filled(at(track.left(), y + 21.0, x(self.frame) - track.left(), 6.0), 3.0, BLUE);
        if let Some(it) = self.items.get(i) {
            for k in &it.keys {
                let c = pos2(x(k.0.clamp(1, 250)), y + 24.0);
                p.add(Shape::convex_polygon(vec![c + vec2(0.0, -6.0), c + vec2(6.0, 0.0), c + vec2(0.0, 6.0), c + vec2(-6.0, 0.0)], TEXT, Stroke::NONE));
            }
        }
        if scrub.dragged() || scrub.clicked() {
            if let Some(q) = scrub.interact_pointer_pos() {
                self.frame = (1.0 + (q.x - track.left()) / track.width() * 249.0).clamp(1.0, 250.0) as u32;
            }
        }
        if let Some(start) = self.playing {
            let now = ui.input(|i| i.time);
            let step = ((now - start) * 24.0) as u32;
            if step > 0 {
                self.frame = (self.frame - 1 + step) % 250 + 1;
                self.playing = Some(start + step as f64 / 24.0);
            }
            self.between = ((now - self.playing.unwrap_or(now)) * 24.0).clamp(0.0, 0.99) as f32;
            ui.ctx().request_repaint();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.ready {
            setup(ctx);
            self.ready = true;
            ctx.request_repaint();
            return;
        }
        self.sync(ctx);
        self.export_step(ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let screen = ui.max_rect();
            let (w, h) = (screen.width(), screen.height());
            self.viewport(ui, screen);
            let side = w - 332.0;
            self.view_tools(ui, side);
            self.top_bars(ui, side);
            self.tools(ui);
            self.side_panel(ui, side, h);
            self.timeline(ui, w, h);
            self.edit_bar(ui, side / 2.0, h - 82.0);
        });
        self.mcp_window(ctx);
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use jni::objects::{JObject, JValue};
    let Some(files) = app.internal_data_path() else { return };
    command(&format!("store {}", files.join("materials.txt").display()));
    let handle = app.clone();
    let host: Host = std::rc::Rc::new(move |what: &str, a: &str, b: &str| {
        let call = || -> jni::errors::Result<String> {
            let vm = unsafe { jni::JavaVM::from_raw(handle.vm_as_ptr().cast()) }?;
            let mut env = vm.attach_current_thread()?;
            let activity = unsafe { JObject::from_raw(handle.activity_as_ptr().cast()) };
            env.with_local_frame(8, |env| {
                let (what, a, b) = (env.new_string(what)?, env.new_string(a)?, env.new_string(b)?);
                let out = env
                    .call_method(&activity, "minta", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&what), JValue::Object(&a), JValue::Object(&b)])?
                    .l()?;
                let out = jni::objects::JString::from(out);
                let text: String = env.get_string(&out)?.into();
                Ok(text)
            })
        };
        call().unwrap_or_default()
    });
    // tanda untuk RustUi.java: layar pertama berhasil digambar
    let marker = files.join("rust_start");
    let started = Box::new(move || {
        let _ = std::fs::remove_file(&marker);
    });
    let dir = files.join("projects");
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let _ = eframe::run_native("RuBlend", options, Box::new(|_| Ok(Box::new(Shell::new(dir, host, started)))));
}
