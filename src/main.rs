mod command;
mod config;
mod error;

#[cfg(windows)]
mod process;
#[cfg(windows)]
mod service;

#[cfg(windows)]
fn main() {
    if let Err(error) = service::start() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("WslOpenCodeAgent only supports Windows targets.");
    std::process::exit(1);
}
