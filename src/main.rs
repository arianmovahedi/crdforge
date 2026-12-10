use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "crdforge",
    version,
    about = "Interactive TUI that scaffolds Kubernetes custom-resource manifests from parsed CRD documentation (CNPG first)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Load an existing manifest and edit it in the TUI (writes back to the
    /// same file by default)
    Edit {
        /// Path to the manifest YAML to edit
        file: std::path::PathBuf,
    },
    /// Re-download the bundled CRD schemas into a directory (maintainer task;
    /// the TUI itself works fully offline from the schemas compiled into the binary)
    Refresh {
        /// Target directory for the CRD YAML files
        #[arg(long, default_value = "src/bundled")]
        out: std::path::PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Some(Cmd::Edit { file }) => crdforge::tui::run_with_file(&file),
        Some(Cmd::Refresh { out }) => crdforge::refresh::run(&out),
        None => crdforge::tui::run(),
    }
}
