//! Jembatan JNI untuk com.nexsus.mesh3d.Core
use crate::scene::Scene;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, OnceLock};

static SCENE: OnceLock<Mutex<Scene>> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_com_nexsus_mesh3d_Core_command<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    input: JString<'l>,
) -> jstring {
    let text: String = match env.get_string(&input) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let out = catch_unwind(AssertUnwindSafe(|| {
        let scene = SCENE.get_or_init(|| Mutex::new(Scene::new()));
        let mut scene = scene.lock().unwrap_or_else(|e| e.into_inner());
        scene.command(&text)
    }))
    .unwrap_or_else(|_| "err\nkesalahan internal".to_string());
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
