//! run_script: skrip Rhai yang bisa memanggil semua tool MCP, dengan loop dan rumus.

use crate::scene::Scene;
use rhai::{Dynamic, Engine, EvalAltResult, Map};
use std::{cell::RefCell, rc::Rc};

const MAX_CALLS: usize = 10_000;

pub fn run(s: &mut Scene, code: &str) -> Result<String, String> {
    let mark = s.checkpoint();
    let saved = s.saved_materials();
    let scene = Rc::new(RefCell::new(std::mem::replace(s, Scene::new())));
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let result = {
        let mut engine = Engine::new();
        engine.set_max_operations(5_000_000);
        engine.set_max_string_size(2_000_000);
        engine.set_max_array_size(100_000);
        engine.set_max_expr_depths(64, 64);
        let (target, calls) = (scene.clone(), RefCell::new(0usize));
        engine.register_fn("tool", move |name: &str, args: Map| -> Result<String, Box<EvalAltResult>> {
            *calls.borrow_mut() += 1;
            if *calls.borrow() > MAX_CALLS {
                return Err(format!("lebih dari {MAX_CALLS} panggilan tool").into());
            }
            if matches!(name, "run_script" | "batch" | "undo" | "screenshot") {
                return Err(format!("{name} tidak bisa dipakai di script").into());
            }
            let value: serde_json::Value = rhai::serde::from_dynamic(&Dynamic::from_map(args))?;
            let args = value.as_object().cloned().unwrap_or_default();
            if name == "check_scene" {
                return Ok(crate::render::check(&target.borrow().save()));
            }
            if name.starts_with("fx_") {
                let text = args.get("ops").and_then(serde_json::Value::as_str).unwrap_or("");
                return match name {
                    "fx_draw" => crate::app::studio().add(text).map(|n| format!("{n} tahap")),
                    "fx_undo" => crate::app::studio().undo().map(|_| "OK".to_string()),
                    "fx_clear" => crate::app::studio().clear().map(|_| "OK".to_string()),
                    _ => Err(format!("{name} tidak bisa dipakai di script")),
                }.map_err(Into::into);
            }
            crate::mcp::call(&mut target.borrow_mut(), name, &args).map_err(|e| format!("{name}: {e}").into())
        });
        let lines = log.clone();
        engine.on_print(move |t| {
            if lines.borrow().len() < 100 {
                lines.borrow_mut().push(t.to_string());
            }
        });
        engine.run(code).map_err(|e| e.to_string())
    };
    std::mem::swap(s, &mut scene.borrow_mut());
    match result {
        Ok(()) => {
            s.commit(mark);
            let printed = log.borrow().join("\n");
            Ok(if printed.is_empty() { "Skrip selesai".to_string() } else { printed })
        }
        Err(e) => {
            s.rollback(mark);
            s.restore_materials(saved);
            Err(format!("{e}. Semua perubahan dibatalkan."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_builds_and_error_rolls_back() {
        let mut s = Scene::new();
        run(&mut s, r#"for x in 0..5 { tool("add_object", #{type: "cube"}); tool("set_transform", #{index: x, location: [x * 1.5, 0, 0]}); }"#).unwrap();
        assert_eq!(s.save().lines().count(), 6);
        assert!(run(&mut s, r#"tool("add_object", #{type: "cube"}); tool("nope", #{});"#).is_err());
        assert_eq!(s.save().lines().count(), 6);
    }
}
