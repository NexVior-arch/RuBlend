//! Inti scene RuBlend. Format .m3d sama dengan aplikasi Java lama.
mod android;
pub mod app;
#[cfg(target_os = "android")]
pub(crate) use app::command;
#[cfg(target_os = "android")]
mod ui;
pub mod edit;
pub mod glb;
pub mod library;
pub mod material;
pub mod mcp;
mod photos;
pub mod render;
pub mod shape;
pub mod particles;
pub mod script;
pub mod rig;
pub mod studio;
pub mod scene;
