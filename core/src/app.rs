//! Pintu masuk tunggal dari Java: perintah scene, "obj", dan "mcp ...".
use crate::scene::Scene;
use std::sync::{Mutex, MutexGuard, OnceLock};

static SCENE: OnceLock<Mutex<Scene>> = OnceLock::new();

pub(crate) fn scene() -> MutexGuard<'static, Scene> {
    SCENE.get_or_init(|| Mutex::new(Scene::new())).lock().unwrap_or_else(|e| e.into_inner())
}

/// File project yang ikut ditulis setiap MCP mengubah scene (dipakai UI Rust).
static AUTOSAVE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub(crate) fn autosave(scene: &Scene) {
    let path = AUTOSAVE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(path) = path {
        if let Err(e) = std::fs::write(&path, scene.save()) {
            eprintln!("autosave gagal: {e}");
        }
    }
}

static STUDIO: OnceLock<Mutex<crate::studio::Doc>> = OnceLock::new();

pub(crate) fn studio() -> MutexGuard<'static, crate::studio::Doc> {
    STUDIO.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

/// "fx open <file>", "fx add\n<tahap>", "fx undo|redo|clear|version|count|ops", "fx rgba <n>", "fx png <n>"
fn effects(head: &str, body: &str) -> String {
    let mut words = head.split_whitespace().skip(1);
    let verb = words.next().unwrap_or("");
    let mut doc = studio();
    let steps = |w: Option<&str>| w.and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    let result: Result<String, String> = match verb {
        "open" => {
            doc.open(head.splitn(3, ' ').nth(2).unwrap_or(""));
            Ok(String::new())
        }
        "add" => doc.add(body).map(|n| n.to_string()),
        "undo" => doc.undo().map(|_| String::new()),
        "redo" => doc.redo().map(|_| String::new()),
        "clear" => doc.clear().map(|_| String::new()),
        "version" => Ok(doc.version.to_string()),
        "count" => Ok(doc.ops.len().to_string()),
        "ops" => Ok(doc.ops.join("\n")),
        "rgba" => Ok(crate::material::base64(&doc.render(steps(words.next())))),
        "png" => {
            let px = doc.render(steps(words.next()));
            Ok(crate::material::base64(&crate::render::png_rgba(&px, crate::studio::W, crate::studio::H)))
        }
        _ => Err("perintah fx tidak dikenal".into()),
    };
    match result {
        Ok(d) => format!("ok\n{d}"),
        Err(e) => format!("err\n{e}"),
    }
}

pub fn command(input: &str) -> String {
    let (head, body) = input.split_once('\n').unwrap_or((input, ""));
    let mut words = head.split_whitespace();
    match words.next() {
        Some("fx") => effects(head, body),
        Some("glb") => format!("ok\n{}", crate::material::base64(&crate::render::glb(body))),
        Some("autosave") => {
            let path = head.trim_start_matches("autosave").trim();
            *AUTOSAVE.lock().unwrap_or_else(|e| e.into_inner()) = (!path.is_empty()).then(|| path.into());
            "ok\n".into()
        }
        Some("mcp") => crate::mcp::command(words.next().unwrap_or(""), words.collect(), body),
        Some("geom") => format!("ok\n{}", crate::render::geometry(words.next().and_then(|k| k.parse().ok()).unwrap_or(99), body)),
        Some("cover") => format!("ok\n{}", crate::material::base64(&crate::render::cover(body))),
        Some("png") => {
            let frame = words.next().and_then(|f| f.parse().ok()).unwrap_or(0);
            format!("ok\n{}", crate::material::base64(&crate::render::render(body, frame, 1280, 720)))
        }
        Some("blender") => format!("ok\n{}", crate::render::blender(body)),
        Some("obj") => format!("ok\n{}", crate::render::obj(body)),
        _ => scene().command(input),
    }
}
