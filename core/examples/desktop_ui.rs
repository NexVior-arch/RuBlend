//! Coba UI native di komputer: cargo run --example desktop_ui
use mesh3d::app::command;
#[allow(unused_imports)]
use mesh3d::glb;
#[allow(unused_imports)]
use mesh3d::material;
#[allow(unused_imports)]
use mesh3d::rig;
use mesh3d::shape;
use mesh3d::particles;
use mesh3d::render;

#[cfg(not(target_os = "android"))]
#[path = "../src/ui.rs"]
mod ui;

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result {
    let dir = std::env::temp_dir().join("rublend-projects");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1600.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native("RuBlend", options, Box::new(|_| Ok(Box::new(ui::Shell::new(dir, std::rc::Rc::new(|_, _, _| String::new()), Box::new(|| {}))))))
}

#[cfg(target_os = "android")]
fn main() {
    let _ = command;
}
