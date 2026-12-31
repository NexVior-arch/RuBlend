//! Layar awal: riwayat project sebagai kartu bergambar, terbaru paling depan.
use super::*;
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

struct Card {
    id: String,
    name: String,
    modified: SystemTime,
    objects: usize,
    cover: Option<egui::TextureHandle>,
}

pub struct Shell {
    dir: PathBuf,
    editor: Option<(String, App)>,
    cards: Vec<Card>,
    remove: Option<String>,
    home: Rc<Cell<bool>>,
    host: Host,
    logo: Option<egui::TextureHandle>,
    polled: f64,
    studio: Option<super::studio_ui::Studio>,
    scanned: f64,
    ready: bool,
    started: Box<dyn Fn()>,
    message: String,
}

fn ago(t: SystemTime) -> String {
    let s = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=59 => "baru saja".into(),
        60..=3599 => format!("{} menit lalu", s / 60),
        3600..=86_399 => format!("{} jam lalu", s / 3600),
        _ => format!("{} hari lalu", s / 86_400),
    }
}

impl Shell {
    pub fn new(dir: PathBuf, host: Host, started: Box<dyn Fn()>) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Shell { dir, editor: None, cards: Vec::new(), remove: None, home: Rc::default(), host, logo: None, polled: 0.0, studio: None, scanned: -10.0, ready: false, started, message: String::new() }
    }

    fn path(&self, id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{id}.{ext}"))
    }

    fn scan(&mut self, ctx: &egui::Context) {
        let mut old: HashMap<String, Card> = self.cards.drain(..).map(|c| (c.id.clone(), c)).collect();
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "m3d") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
            let modified = path.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if let Some(card) = old.remove(&id).filter(|c| c.modified == modified && c.cover.is_some()) {
                self.cards.push(card);
                continue;
            }
            let data = std::fs::read_to_string(&path).unwrap_or_default();
            let cover_path = self.path(&id, "rgb");
            let fresh = cover_path.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= modified);
            if !fresh {
                if let Some(rgb) = command(&format!("cover\n{data}")).strip_prefix("ok\n").and_then(decode_base64) {
                    let _ = std::fs::write(&cover_path, rgb);
                }
            }
            let cover = std::fs::read(&cover_path).ok().filter(|b| b.len() == 320 * 180 * 3).map(|b| {
                ctx.load_texture(format!("cover-{id}"), egui::ColorImage::from_rgb([320, 180], &b), egui::TextureOptions::LINEAR)
            });
            let name = std::fs::read_to_string(self.path(&id, "name")).unwrap_or_else(|_| "Tanpa nama".into());
            // satu model library (banyak bagian dalam satu grup) dihitung satu
            let mut groups = std::collections::HashSet::new();
            let objects = data.lines().skip(1).filter(|l| !l.is_empty()).filter(|l| l.split(';').nth(8).is_none_or(|g| g.is_empty() || groups.insert(g.to_string()))).count();
            self.cards.push(Card { id, name, modified, objects, cover });
        }
        self.cards.sort_by(|a, b| b.modified.cmp(&a.modified));
    }

    fn fresh_id(&self) -> String {
        let base = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        (0..).map(|n| format!("{}", base + n)).find(|id| !self.path(id, "m3d").exists()).unwrap_or_default()
    }

    fn open(&mut self, id: String) {
        let path = self.path(&id, "m3d");
        let data = match std::fs::read_to_string(&path) {
            Ok(d) => d,
            Err(e) => {
                self.message = format!("gagal membuka: {e}");
                return;
            }
        };
        command("autosave");
        // "open" melewati data kalau id sama; muat ulang supaya sesuai isi file
        command("open -\n");
        let out = command(&format!("open {id}\n{data}"));
        if let Some(e) = out.strip_prefix("err\n") {
            self.message = format!("project rusak: {e}");
            return;
        }
        let home = self.home.clone();
        command(&format!("autosave {}", path.display()));
        let mut app = App::new(Some(path), Box::new(move |_| home.set(true)));
        app.host = self.host.clone();
        app.ready = true;
        self.editor = Some((id, app));
    }

    fn create(&mut self) {
        let id = self.fresh_id();
        let name = (1..).map(|n| format!("Project {n}")).find(|n| !self.cards.iter().any(|c| &c.name == n)).unwrap_or_default();
        command("autosave");
        command("open -\n");
        command(&format!("open {id}\n"));
        command("add 0");
        let saved = data("save").unwrap_or_default();
        if let Err(e) = std::fs::write(self.path(&id, "m3d"), saved).and_then(|_| std::fs::write(self.path(&id, "name"), name)) {
            self.message = format!("gagal membuat project: {e}");
            return;
        }
        self.open(id);
    }

    fn duplicate(&mut self, id: &str, name: &str) {
        let new = self.fresh_id();
        let result = std::fs::copy(self.path(id, "m3d"), self.path(&new, "m3d")).and_then(|_| std::fs::write(self.path(&new, "name"), format!("{name} (salinan)")));
        if let Err(e) = result {
            self.message = format!("gagal menyalin: {e}");
        }
    }

    /// Hasil dari Android (pilih file, ketik nama) dititipkan lewat file "hasil".
    fn inbox(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        ctx.request_repaint_after(std::time::Duration::from_millis(400));
        if now - self.polled < 0.3 {
            return;
        }
        self.polled = now;
        let Some(folder) = self.dir.parent().map(PathBuf::from) else { return };
        let Ok(text) = std::fs::read_to_string(folder.join("hasil")) else { return };
        let _ = std::fs::remove_file(folder.join("hasil"));
        let mut x = text.splitn(3, '\n');
        match (x.next(), x.next(), x.next()) {
            (Some("nama"), Some(id), Some(name)) if self.path(id, "m3d").exists() && !name.trim().is_empty() => {
                if let Err(e) = std::fs::write(self.path(id, "name"), name.trim()) {
                    self.message = format!("gagal ganti nama: {e}");
                }
                self.cards.clear();
                self.scanned = -10.0;
            }
            (Some("nama"), Some(key), Some(text)) => {
                if let Some((_, app)) = &mut self.editor {
                    app.answer(key, text);
                }
            }
            (Some("import"), Some(name), _) => {
                let Ok(bytes) = std::fs::read(folder.join("import.data")) else { return };
                if name.to_lowercase().ends_with(".m3d") {
                    // file project menjadi project baru
                    let id = self.fresh_id();
                    let title = name.rsplit_once('.').map_or(name, |x| x.0);
                    if let Err(e) = std::fs::write(self.path(&id, "m3d"), bytes).and_then(|_| std::fs::write(self.path(&id, "name"), title)) {
                        self.message = format!("gagal import: {e}");
                        return;
                    }
                    self.open(id);
                } else if let Some((_, app)) = &mut self.editor {
                    app.import(name, &bytes);
                }
            }
            (Some("pesan"), Some(message), _) => {
                self.message = message.to_string();
                if let Some(studio) = &mut self.studio {
                    studio.message = message.to_string();
                }
                if let Some((_, app)) = &mut self.editor {
                    app.message = message.to_string();
                }
            }
            _ => {}
        }
    }

    fn cover(p: &egui::Painter, card: &Card, r: Rect) {
        match &card.cover {
            Some(t) => {
                p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                p.rect_filled(r, 8.0, BG);
                p.text(r.center(), Align2::CENTER_CENTER, I_DEPLOYED_CODE, icon_font(40.0), OFF);
            }
        }
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        let screen = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(screen, 0.0, BG);
        panel(&p, at(12.0, 12.0, 240.0, screen.height() - 24.0));
        let logo = self.logo.get_or_insert_with(|| logo_texture(ui.ctx()));
        p.image(logo.id(), at(26.0, 28.0, 36.0, 36.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        p.text(pos2(72.0, 46.0), Align2::LEFT_CENTER, "RuBlend", title(20.0), TEXT);
        button(ui, at(24.0, 88.0, 216.0, 46.0), I_HOME, "Project saya", true, true);
        if button(ui, at(24.0, 196.0, 216.0, 46.0), I_FLARE, "Studio Efek", false, true) {
            if let Some(folder) = self.dir.parent() {
                self.studio = Some(super::studio_ui::Studio::new(folder.into(), self.host.clone()));
            }
        }
        if button(ui, at(24.0, 142.0, 216.0, 46.0), I_FOLDER_OPEN, "Ambil project lama", false, true) {
            (self.host)("lama", "1", "");
        }
        if button(ui, at(24.0, screen.height() - 72.0, 216.0, 46.0), I_SETTINGS, "Editor lama & MCP", false, true) {
            (self.host)("lama", "0", "");
        }
        p.text(pos2(280.0, 46.0), Align2::LEFT_CENTER, "Lanjutkan kerja", title(24.0), TEXT);
        let new = at(screen.width() - 208.0, 22.0, 188.0, 48.0);
        p.rect_filled(new, 10.0, BLUE);
        let mut create = button(ui, new, I_ADD, "Project baru", true, true);
        if !self.message.is_empty() {
            p.text(pos2(500.0, 46.0), Align2::LEFT_CENTER, &self.message, body(13.0), AXIS[0]);
        }

        let area = Rect::from_min_max(pos2(268.0, 88.0), pos2(screen.width() - 8.0, screen.height() - 8.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.set_clip_rect(area);
        let (mut open, mut copy, mut rename) = (None, None, None);
        let cards = &self.cards;
        let remove = &mut self.remove;
        egui::ScrollArea::vertical().show(&mut child, |ui| {
            let Some(last) = cards.first() else {
                let (r, _) = ui.allocate_exact_size(vec2(area.width() - 20.0, 300.0), Sense::hover());
                panel(ui.painter(), r);
                ui.painter().text(r.center() - vec2(0.0, 34.0), Align2::CENTER_CENTER, "Belum ada project", title(20.0), TEXT);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "Buat yang baru, atau ambil project dari editor lama.", body(14.0), DIM);
                let b = Rect::from_center_size(r.center() + vec2(0.0, 54.0), vec2(190.0, 46.0));
                ui.painter().rect_filled(b, 10.0, BLUE);
                create |= button(ui, b, I_ADD, "Project baru", true, true);
                return;
            };
            // kartu besar: yang terakhir diubah
            let (r, response) = ui.allocate_exact_size(vec2(area.width() - 20.0, 248.0), Sense::click());
            panel(ui.painter(), r);
            let picture = at(r.left() + 12.0, r.top() + 12.0, 398.0, 224.0);
            Self::cover(ui.painter(), last, picture);
            let x = picture.right() + 28.0;
            ui.painter().text(pos2(x, r.top() + 44.0), Align2::LEFT_CENTER, "TERAKHIR DIKERJAKAN", mono(11.0), BLUE);
            ui.painter().text(pos2(x, r.top() + 82.0), Align2::LEFT_CENTER, &last.name, title(28.0), TEXT);
            ui.painter().text(pos2(x, r.top() + 120.0), Align2::LEFT_CENTER, format!("Diubah {} · {} objek", ago(last.modified), last.objects), body(14.0), DIM);
            let go = at(x, r.bottom() - 72.0, 190.0, 48.0);
            ui.painter().rect_filled(go, 10.0, BLUE);
            if button(ui, go, I_PLAY_ARROW, "Lanjutkan", true, true) || response.clicked() {
                open = Some(last.id.clone());
            }
            ui.add_space(14.0);
            ui.label(egui::RichText::new("Semua project").font(title(16.0)).color(TEXT));
            ui.add_space(6.0);
            let columns = (((area.width() - 20.0) / 316.0) as usize).max(1);
            egui::Grid::new("cards").spacing(vec2(12.0, 12.0)).show(ui, |ui| {
                for (n, card) in cards.iter().enumerate() {
                    let (r, response) = ui.allocate_exact_size(vec2(300.0, 270.0), Sense::click());
                    panel(ui.painter(), r);
                    Self::cover(ui.painter(), card, at(r.left() + 10.0, r.top() + 10.0, 280.0, 157.5));
                    let p = ui.painter();
                    p.text(pos2(r.left() + 14.0, r.top() + 188.0), Align2::LEFT_CENTER, &card.name, title(15.0), TEXT);
                    p.text(pos2(r.left() + 14.0, r.top() + 210.0), Align2::LEFT_CENTER, format!("{} · {} objek", ago(card.modified), card.objects), body(12.0), DIM);
                    let y = r.top() + 224.0;
                    let asking = remove.as_deref() == Some(card.id.as_str());
                    let slot = |i: f32| at(r.left() + 10.0 + i * 71.0, y, 67.0, 38.0);
                    for i in 0..4 {
                        p.rect_filled(slot(i as f32), 8.0, if asking && i == 3 { Color32::from_rgb(140, 47, 42) } else { BOX });
                    }
                    if button(ui, slot(0.0), "", "Buka", false, true) {
                        open = Some(card.id.clone());
                    }
                    if button(ui, slot(1.0), "", "Salin", false, true) {
                        copy = Some((card.id.clone(), card.name.clone()));
                    }
                    if button(ui, slot(2.0), "", "Nama", false, true) {
                        rename = Some((card.id.clone(), card.name.clone()));
                    }
                    if button(ui, slot(3.0), "", if asking { "Yakin?" } else { "Hapus" }, false, true) {
                        *remove = Some(card.id.clone() + if asking { "!" } else { "" });
                    } else if response.clicked() {
                        open = Some(card.id.clone());
                    }
                    if n % columns == columns - 1 {
                        ui.end_row();
                    }
                }
            });
        });
        // ketukan kedua pada "Yakin?" baru menghapus
        if let Some(id) = self.remove.as_ref().and_then(|r| r.strip_suffix('!')).map(String::from) {
            for ext in ["m3d", "name", "rgb"] {
                let _ = std::fs::remove_file(self.path(&id, ext));
            }
            self.remove = None;
            self.scanned = -10.0;
        }
        if let Some((id, name)) = rename {
            (self.host)("tanya", &id, &name);
        }
        if let Some((id, name)) = copy {
            self.duplicate(&id, &name);
            self.scanned = -10.0;
        }
        if create {
            self.create();
        } else if let Some(id) = open {
            self.message.clear();
            self.open(id);
        }
    }
}

impl eframe::App for Shell {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.ready {
            setup(ctx);
            self.ready = true;
            ctx.request_repaint();
            return;
        }
        (self.started)();
        self.started = Box::new(|| {});
        // tinggi layar selalu 720 satuan, seperti desain HTML
        let wanted = (ctx.screen_rect().height() * ctx.pixels_per_point() / 720.0).max(0.5);
        if (ctx.pixels_per_point() - wanted).abs() > 0.01 {
            ctx.set_pixels_per_point(wanted);
        }
        if self.home.replace(false) {
            self.editor = None;
            // tanpa project terbuka, MCP menolak perubahan
            command("autosave");
            command("open\n");
            self.scanned = -10.0;
        }
        self.inbox(ctx);
        if let Some(studio) = &mut self.studio {
            studio.show(ctx);
            if studio.leave {
                self.studio = None;
            }
            return;
        }
        match &mut self.editor {
            Some((_, app)) => app.update(ctx, frame),
            None => {
                let now = ctx.input(|i| i.time);
                // project bisa bertambah dari luar (ambil project lama)
                if now - self.scanned > 2.0 {
                    self.scan(ctx);
                    self.scanned = now;
                }
                ctx.request_repaint_after(std::time::Duration::from_secs(2));
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| self.dashboard(ui));
            }
        }
    }
}
