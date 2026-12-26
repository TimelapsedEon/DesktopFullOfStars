// OS boundaries for headless interaction tests on non-Windows builders.
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicUsize,
};
pub static ACTION: AtomicUsize = AtomicUsize::new(0);
pub const LABELS: [&str; 6] = [
    "File",
    "Folder",
    "Command",
    "Container",
    "Settings",
    "Toggle",
];
pub fn data() -> PathBuf {
    std::env::temp_dir().join(format!("dfos-test-{}", std::process::id()))
}
pub fn notice(_: &str) {}
pub fn launch(_: &str, _: &str, _: &str) {
    panic!("Unexpected launch")
}
pub fn pick(_: bool) -> Option<String> {
    None
}
pub fn apply_wallpaper(_: &Path) {}
pub struct Work {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
pub fn work() -> Work {
    Work {
        left: 0,
        top: 0,
        right: 1200,
        bottom: 800,
    }
}
pub fn cursor() -> (i32, i32, bool, bool) {
    (0, 0, false, false)
}
pub fn double_time() -> u32 {
    500
}
pub fn monitor(_: bool, _: egui::Context) {}
pub fn modifiers() -> u8 {
    0
}
pub fn tray(_: usize, _: bool) {}
pub fn native_menu(_: usize, _: &str) -> std::io::Result<()> {
    Ok(())
}

thread_local! {pub static PRESS:std::cell::Cell<Option<(i16,i16,u8)>>=const{std::cell::Cell::new(None)};}
pub fn right_press() -> Option<(i16, i16, u8)> {
    PRESS.with(|p| p.take())
}
