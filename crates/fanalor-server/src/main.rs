//! `fanalor-server`: a scene run headless at a fixed tick, hosted for
//! clients. See [`fanalor_server`] for the library a game's own server
//! binary is built on, and [`fanalor_server::cli`] for the command line it
//! shares with this one.

use std::process::ExitCode;

use fanalor_core::{App, WindowConfig};

fn main() -> ExitCode {
    fanalor_server::cli::main("fanalor-server", |_| {
        App::new(WindowConfig {
            title: "fanalor-server".into(),
            ..WindowConfig::default()
        })
    })
}
