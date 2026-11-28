//! `fanalor-mcp`: the MCP server for a Fanalor project, over stdio.
//!
//! `fanalor-mcp --project <dir> [--assets <dir>] [--editor-port <port>]` —
//! the asset root is `<project>/assets` unless `--assets` names another;
//! the `editor_*` tools reach an editor started with `--bridge` on the
//! bridge's default port unless `--editor-port` names another. The log goes
//! to stderr: stdout is the protocol's.

use std::path::PathBuf;

use fanalor_mcp::{FanalorMcp, Project};
use rmcp::ServiceExt;

fn main() {
    fanalor_core::logging::init(false);
    let Some((project, editor_port)) = parse(std::env::args().skip(1)) else {
        eprintln!("usage: fanalor-mcp --project <dir> [--assets <dir>] [--editor-port <port>]");
        std::process::exit(2);
    };
    log::info!(
        "fanalor-mcp serving {} (assets {})",
        project.root().display(),
        project.assets().display()
    );
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(e) => {
            log::error!("could not start the async runtime: {e}");
            std::process::exit(1);
        }
    };
    let served = runtime.block_on(async move {
        let service = FanalorMcp::with_editor_port(project, editor_port)
            .serve(rmcp::transport::stdio())
            .await?;
        service.waiting().await?;
        Ok::<(), Box<dyn std::error::Error>>(())
    });
    if let Err(e) = served {
        log::error!("the MCP session ended with an error: {e}");
        std::process::exit(1);
    }
}

/// The project the arguments name, or `None` for arguments that do not
/// make sense.
fn parse(mut args: impl Iterator<Item = String>) -> Option<(Project, u16)> {
    let mut root: Option<PathBuf> = None;
    let mut assets: Option<PathBuf> = None;
    let mut port = fanalor_bridge::DEFAULT_PORT;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => root = Some(args.next()?.into()),
            "--assets" => assets = Some(args.next()?.into()),
            "--editor-port" => port = args.next()?.parse().ok()?,
            _ => return None,
        }
    }
    let root = root.or_else(|| std::env::current_dir().ok())?;
    Some((Project::new(root, assets), port))
}
