#![cfg_attr(windows, windows_subsystem = "windows")]
mod model;
#[cfg(windows)]
mod shell;
#[cfg(all(test, not(windows)))]
#[path = "mock.rs"]
mod shell;
#[cfg(any(test, windows))]
mod ui;
#[cfg(windows)]
fn main() {
    if let Err(e) = ui::run() {
        shell::notice(&e.to_string())
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Requires Windows 10 or newer.")
}
#[cfg(windows)]
mod desktop;
#[cfg(any(test, windows))]
mod placement;
