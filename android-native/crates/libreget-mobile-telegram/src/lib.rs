#![allow(clippy::all)]

#[path = "../../../../src-tauri/plugins/telegram/src/lib.rs"]
mod inner;

pub use dirs::set_data_dir;
pub use inner::*;
