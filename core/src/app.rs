//! Pintu masuk tunggal dari Java: perintah scene, "obj", dan "mcp ...".
use crate::scene::Scene;
use std::sync::{Mutex, MutexGuard, OnceLock};

static SCENE: OnceLock<Mutex<Scene>> = OnceLock::new();

pub(crate) fn scene() -> MutexGuard<'static, Scene> {
    SCENE.get_or_init(|| Mutex::new(Scene::new())).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn command(input: &str) -> String {
    let (head, body) = input.split_once('\n').unwrap_or((input, ""));
    let mut words = head.split_whitespace();
    match words.next() {
        Some("mcp") => crate::mcp::command(words.next().unwrap_or(""), words.collect(), body),
        Some("geom") => format!("ok\n{}", crate::render::geometry(words.next().and_then(|k| k.parse().ok()).unwrap_or(99), body)),
        Some("png") => {
            let frame = words.next().and_then(|f| f.parse().ok()).unwrap_or(0);
            format!("ok\n{}", crate::material::base64(&crate::render::render(body, frame, 1280, 720)))
        }
        Some("blender") => format!("ok\n{}", crate::render::blender(body)),
        Some("obj") => format!("ok\n{}", crate::render::obj(body)),
        _ => scene().command(input),
    }
}
