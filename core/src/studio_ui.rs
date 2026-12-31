//! Layar Studio Efek: kanvas berlapis. Setiap gerakan menjadi satu tahap (lihat studio.rs).
use super::*;
use std::path::PathBuf;

const W: f32 = 960.0;
const H: f32 = 540.0;
const TOOLS: [&str; 11] = ["Kuas", "Hapus", "Garis", "Kotak", "Lingkaran", "Gradasi", "Isi", "Petir", "Percikan", "Asap", "Titik cahaya"];
const BLENDS: [&str; 5] = ["normal", "add", "screen", "multiply", "overlay"];

pub struct Studio {
    folder: PathBuf,
    number: u32,
    host: Host,
    tool: usize,
    color: [u8; 3],
    second: [u8; 3],
    size: f32,
    alpha: f32,
    soft: f32,
    layer: usize,
    blend: [usize; 8],
    opacity: [f32; 8],
    points: Vec<Pos2>,
    shown: Option<usize>,
    playing: bool,
    canvas: Option<egui::TextureHandle>,
    seen: String,
    checked: f64,
    count: usize,
    seed: u32,
    sure: bool,
    pub message: String,
    pub leave: bool,
}

fn hex(c: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl Studio {
    pub fn new(folder: PathBuf, host: Host) -> Self {
        let _ = std::fs::create_dir_all(folder.join("studio"));
        let mut s = Studio {
            folder,
            number: 1,
            host,
            tool: 0,
            color: [255, 150, 40],
            second: [20, 10, 60],
            size: 18.0,
            alpha: 1.0,
            soft: 0.5,
            layer: 0,
            blend: [0; 8],
            opacity: [1.0; 8],
            points: Vec::new(),
            shown: None,
            playing: false,
            canvas: None,
            seen: String::new(),
            checked: 0.0,
            count: 0,
            seed: 1,
            sure: false,
            message: String::new(),
            leave: false,
        };
        s.open(1);
        s
    }

    fn open(&mut self, number: u32) {
        self.number = number;
        command(&format!("fx open {}", self.folder.join("studio").join(format!("{number}.fx")).display()));
        self.shown = None;
        self.seen.clear();
        // pulihkan setelan layer dari tahap yang tersimpan
        (self.blend, self.opacity) = ([0; 8], [1.0; 8]);
        for line in data("fx ops").unwrap_or_default().lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            if let ["layer", l, b, o] = w[..] {
                if let (Ok(l), Some(b), Ok(o)) = (l.parse::<usize>(), BLENDS.iter().position(|x| *x == b), o.parse()) {
                    if l < 8 {
                        (self.blend[l], self.opacity[l]) = (b, o);
                    }
                }
            }
        }
    }

    fn add(&mut self, line: String) {
        let out = command(&format!("fx add\n{line}"));
        self.message = out.strip_prefix("err\n").unwrap_or("").to_string();
        self.shown = None;
        self.seed += 1;
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let due = self.canvas.is_none() || self.seen.is_empty() || now - self.checked > 0.4;
        if !due && !self.playing {
            return;
        }
        self.checked = now;
        self.count = data("fx count").and_then(|s| s.parse().ok()).unwrap_or(0);
        if self.playing {
            let next = self.shown.unwrap_or(0) + 1;
            self.shown = (next < self.count).then_some(next);
            self.playing = self.shown.is_some();
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        let key = format!("{} {:?}", data("fx version").unwrap_or_default(), self.shown);
        if key == self.seen {
            return;
        }
        self.seen = key;
        let steps = self.shown.unwrap_or(self.count);
        if let Some(px) = data(&format!("fx rgba {steps}")).and_then(|s| decode_base64(&s)).filter(|p| p.len() == 960 * 540 * 4) {
            let image = egui::ColorImage::from_rgba_unmultiplied([960, 540], &px);
            match &mut self.canvas {
                Some(t) => t.set(image, egui::TextureOptions::LINEAR),
                None => self.canvas = Some(ctx.load_texture("kanvas", image, egui::TextureOptions::LINEAR)),
            }
        }
    }

    /// Gerakan selesai: ubah menjadi satu baris tahap.
    fn commit(&mut self, points: &[[f32; 2]]) {
        let (Some(&a), Some(&b)) = (points.first(), points.last()) else { return };
        let (l, c, size, alpha, soft, seed) = (self.layer, hex(self.color), self.size, self.alpha, self.soft, self.seed);
        let at = |p: [f32; 2]| format!("{:.0},{:.0}", p[0], p[1]);
        let drag = (b[0] - a[0]).hypot(b[1] - a[1]);
        // coretan panjang diringkas supaya tahapnya tidak melebihi 500 titik
        let step = points.len() / 400 + 1;
        let mut path: Vec<String> = points.iter().step_by(step).map(|&p| at(p)).collect();
        path.push(at(b));
        let path = path.join(" ");
        let line = match TOOLS[self.tool] {
            "Kuas" => format!("stroke {l} {c} {size:.0} {alpha:.2} {soft:.2} {path}"),
            "Hapus" => format!("erase {l} {size:.0} {path}"),
            "Garis" => format!("stroke {l} {c} {size:.0} {alpha:.2} {soft:.2} {} {}", at(a), at(b)),
            "Kotak" => format!("rect {l} {c} {alpha:.2} {:.0} {:.0} {:.0} {:.0}", a[0].min(b[0]), a[1].min(b[1]), (b[0] - a[0]).abs(), (b[1] - a[1]).abs()),
            "Lingkaran" => format!("circle {l} {c} {alpha:.2} {:.0} {:.0} {:.0} {soft:.2}", a[0], a[1], drag.max(size)),
            "Gradasi" => format!("gradient {l} {c} {} {} {}", hex(self.second), at(a), at(b)),
            "Isi" => format!("fill {l} {c} {alpha:.2}"),
            "Petir" => format!("lightning {l} {c} {} {} {:.0} {seed}", at(a), at(b), (size / 3.0).max(1.0)),
            "Percikan" => format!("particles {l} {c} {:.0} {:.0} {:.0} 160 {:.0} {seed}", a[0], a[1], drag.max(60.0), (size / 3.0).max(2.0)),
            "Asap" => format!("smoke {l} {c} {:.0} {:.0} {:.0} {alpha:.2} {seed}", a[0], a[1], drag.max(60.0)),
            _ => format!("circle {l} {c} {alpha:.2} {:.0} {:.0} {:.0} 1", a[0], a[1], drag.max(size * 2.0)),
        };
        self.add(line);
    }

    fn layer_setting(&mut self) {
        let l = self.layer;
        self.add(format!("layer {l} {} {:.2}", BLENDS[self.blend[l]], self.opacity[l]));
    }

    fn export(&mut self) {
        let Some(png) = data("fx png").and_then(|s| decode_base64(&s)) else { return };
        match std::fs::write(self.folder.join("export.tmp"), png) {
            Ok(()) => {
                (self.host)("ekspor", &format!("efek-{}.png", self.number), "");
            }
            Err(e) => self.message = format!("gagal export: {e}"),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.refresh(ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let screen = ui.max_rect();
            let p = ui.painter().clone();
            p.rect_filled(screen, 0.0, BG);
            self.top(ui, screen.width());
            self.tool_list(ui);
            self.right(ui, screen.width() - 292.0, screen.height());

            // kanvas di tengah, 16:9
            let area = Rect::from_min_max(pos2(176.0, 82.0), pos2(screen.width() - 304.0, screen.height() - 82.0));
            let scale = (area.width() / W).min(area.height() / H);
            let canvas = Rect::from_center_size(area.center(), vec2(W * scale, H * scale));
            // kotak-kotak tanda transparan
            p.rect_filled(canvas, 0.0, Color32::from_gray(38));
            for y in 0..(canvas.height() / 24.0) as usize + 1 {
                for x in 0..(canvas.width() / 24.0) as usize + 1 {
                    if (x + y) % 2 == 0 {
                        p.rect_filled(Rect::from_min_size(canvas.min + vec2(x as f32 * 24.0, y as f32 * 24.0), vec2(24.0, 24.0)).intersect(canvas), 0.0, Color32::from_gray(52));
                    }
                }
            }
            if let Some(t) = &self.canvas {
                p.image(t.id(), canvas, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let response = ui.interact(canvas, ui.id().with("kanvas"), Sense::click_and_drag());
            if response.drag_started() {
                self.points = ui.input(|i| i.pointer.press_origin()).into_iter().collect();
            }
            if response.dragged() {
                if let Some(q) = response.interact_pointer_pos() {
                    if self.points.last().is_none_or(|l| l.distance(q) > 2.0) {
                        self.points.push(q);
                    }
                }
                // pratinjau sebelum jari diangkat
                let color = Color32::from_rgb(self.color[0], self.color[1], self.color[2]);
                let width = if matches!(TOOLS[self.tool], "Kuas" | "Hapus" | "Garis") { (self.size * scale).max(1.0) } else { 2.0 };
                if matches!(TOOLS[self.tool], "Kuas" | "Hapus") {
                    p.add(Shape::line(self.points.clone(), Stroke::new(width, color)));
                } else if let (Some(&a), Some(&b)) = (self.points.first(), self.points.last()) {
                    p.line_segment([a, b], Stroke::new(width, color));
                }
            }
            if response.drag_stopped() || response.clicked() {
                if response.clicked() {
                    self.points = response.interact_pointer_pos().into_iter().collect();
                }
                let points: Vec<[f32; 2]> = self.points.drain(..).map(|q| [(q.x - canvas.left()) / scale, (q.y - canvas.top()) / scale]).collect();
                self.commit(&points);
            }
            self.steps(ui, screen.width(), screen.height());
        });
    }

    fn top(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = ui.painter().clone();
        panel(&p, at(12.0, 12.0, width - 24.0, 58.0));
        if button(ui, at(20.0, 19.0, 44.0, 44.0), I_HOME, "", false, true) {
            self.leave = true;
        }
        p.text(pos2(78.0, 41.0), Align2::LEFT_CENTER, format!("Studio Efek  #{}", self.number), title(16.0), TEXT);
        if button(ui, at(250.0, 19.0, 44.0, 44.0), I_UNDO, "", false, true) {
            command("fx undo");
            self.shown = None;
        }
        if button(ui, at(298.0, 19.0, 44.0, 44.0), I_REDO, "", false, true) {
            command("fx redo");
            self.shown = None;
        }
        if button(ui, at(354.0, 22.0, 46.0, 38.0), "", "<", false, self.number > 1) {
            self.open(self.number - 1);
        }
        if button(ui, at(402.0, 22.0, 46.0, 38.0), "", ">", false, self.number < 99) {
            self.open(self.number + 1);
        }
        if button(ui, at(456.0, 22.0, 110.0, 38.0), "", if self.sure { "Yakin?" } else { "Kosongkan" }, self.sure, true) {
            if self.sure {
                command("fx clear");
                self.shown = None;
            }
            self.sure = !self.sure;
        }
        p.text(pos2(580.0, 41.0), Align2::LEFT_CENTER, &self.message, body(13.0), AXIS[0]);
        let info = (self.host)("mcpInfo", "", "");
        let mut lines = info.lines();
        let on = lines.next() == Some("on");
        let url = lines.next().unwrap_or("").to_string();
        let x = width - 20.0;
        if on && button(ui, at(x - 396.0, 22.0, 96.0, 38.0), "", "Salin URL", false, true) {
            (self.host)("salin", &url, "");
        }
        if button(ui, at(x - 294.0, 22.0, 110.0, 38.0), "", if on { "● MCP: On" } else { "MCP: Off" }, false, true) {
            self.message = (self.host)("mcp", "", "");
        }
        let save = at(x - 174.0, 19.0, 166.0, 44.0);
        p.rect_filled(save, 10.0, BLUE);
        if button(ui, save, I_ADD, "Export PNG", true, true) {
            self.export();
        }
    }

    fn tool_list(&mut self, ui: &mut egui::Ui) {
        panel(ui.painter(), at(12.0, 82.0, 152.0, 11.0 * 44.0 + 12.0));
        for (n, name) in TOOLS.iter().enumerate() {
            if button(ui, at(18.0, 88.0 + n as f32 * 44.0, 140.0, 42.0), "", name, self.tool == n, true) {
                self.tool = n;
            }
        }
    }

    fn right(&mut self, ui: &mut egui::Ui, left: f32, height: f32) {
        let area = at(left, 82.0, 280.0, height - 164.0);
        panel(ui.painter(), area);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(12.0)));
        child.set_clip_rect(area.shrink(4.0));
        egui::ScrollArea::vertical().show(&mut child, |ui| {
            ui.horizontal(|ui| {
                ui.label("Warna");
                ui.color_edit_button_srgb(&mut self.color);
                ui.label("Warna 2");
                ui.color_edit_button_srgb(&mut self.second);
            });
            ui.horizontal_wrapped(|ui| {
                for c in [[255, 255, 255], [0, 0, 0], [255, 60, 40], [255, 150, 40], [255, 230, 90], [70, 220, 120], [60, 200, 255], [80, 90, 255], [190, 80, 255], [20, 10, 60]] {
                    let (r, response) = ui.allocate_exact_size(vec2(42.0, 30.0), Sense::click());
                    ui.painter().rect_filled(r, 7.0, Color32::from_rgb(c[0], c[1], c[2]));
                    if response.clicked() {
                        self.color = c;
                    }
                }
            });
            ui.add(egui::Slider::new(&mut self.size, 1.0..=200.0).text("Ukuran").logarithmic(true).max_decimals(0));
            ui.add(egui::Slider::new(&mut self.alpha, 0.05..=1.0).text("Pekat").max_decimals(2));
            ui.add(egui::Slider::new(&mut self.soft, 0.0..=1.0).text("Lembut").max_decimals(2));
            ui.separator();
            ui.label("Layer (0 paling bawah)");
            ui.horizontal_wrapped(|ui| {
                for l in 0..8 {
                    if ui.add_sized([56.0, 34.0], egui::Button::new(format!("{l}")).selected(self.layer == l)).clicked() {
                        self.layer = l;
                    }
                }
            });
            let l = self.layer;
            ui.horizontal_wrapped(|ui| {
                for (n, name) in BLENDS.iter().enumerate() {
                    if ui.selectable_label(self.blend[l] == n, *name).clicked() {
                        self.blend[l] = n;
                        self.layer_setting();
                    }
                }
            });
            let r = ui.add(egui::Slider::new(&mut self.opacity[l], 0.0..=1.0).text("Opacity").max_decimals(2));
            if r.drag_stopped() {
                self.layer_setting();
            }
            ui.separator();
            ui.label("Efek untuk layer ini");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Glow").clicked() {
                    self.add(format!("glow {l} {:.0} 1.4", self.size.clamp(4.0, 40.0)));
                }
                if ui.button("Blur").clicked() {
                    self.add(format!("blur {l} {:.0}", (self.size / 4.0).clamp(2.0, 40.0)));
                }
                if ui.button("Noise").clicked() {
                    self.add(format!("noise {l} 0.25 {}", self.seed));
                }
            });
        });
    }

    fn steps(&mut self, ui: &mut egui::Ui, width: f32, height: f32) {
        let top = height - 70.0;
        panel(ui.painter(), at(12.0, top, width - 24.0, 58.0));
        if button(ui, at(24.0, top + 5.0, 48.0, 48.0), if self.playing { I_PAUSE } else { I_PLAY_ARROW }, "", true, self.count > 0) {
            self.playing = !self.playing;
            if self.playing {
                self.shown = Some(0);
                self.seen.clear();
            }
        }
        let mut step = self.shown.unwrap_or(self.count);
        ui.painter().text(pos2(88.0, top + 29.0), Align2::LEFT_CENTER, format!("Tahap {step} / {}", self.count), mono(12.0), TEXT);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at(230.0, top + 16.0, width - 270.0, 28.0)));
        child.spacing_mut().slider_width = width - 280.0;
        let r = child.add(egui::Slider::new(&mut step, 0..=self.count.max(1)).show_value(false));
        // digambar ulang saat dilepas supaya tidak berat
        if r.drag_stopped() || (r.changed() && !r.dragged()) {
            self.shown = (step < self.count).then_some(step);
            self.seen.clear();
        } else if r.dragged() {
            self.shown = Some(step);
        }
    }
}
