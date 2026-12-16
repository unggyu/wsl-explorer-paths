#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(test, windows))]
mod path;

#[cfg(windows)]
mod explorer;

#[cfg(windows)]
fn main() {
    if let Err(error) = explorer::run() {
        explorer::show_error(&error.to_string());
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("WSL Explorer Paths runs on Windows.");
    std::process::exit(1);
}
