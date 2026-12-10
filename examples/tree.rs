//! Dumps the browser row layout (indices, labels, depth) for the Cluster CRD
//! with metadata and spec expanded — used to design the smoke-test keystrokes.
//!
//! Run: cargo run --example tree

use crdforge::tui::App;

fn main() -> anyhow::Result<()> {
    let mut app = App::new();
    app.select_crd("cluster")?;
    // expand metadata and spec (the root is already expanded)
    for key in ["metadata", "spec"] {
        let path = vec![crdforge::tui::Seg::Key(key.into())];
        let s = crdforge::tui::path_str(&path);
        if !app.expanded.contains(&s) {
            app.expanded.insert(s);
        }
    }
    app.rebuild_rows();
    for (i, row) in app.rows.iter().enumerate() {
        if row.depth <= 2 {
            println!(
                "{i:3}  {}{}{}",
                "  ".repeat(row.depth),
                if row.is_add { "+ add " } else { "" },
                row.label
            );
        }
    }
    Ok(())
}
