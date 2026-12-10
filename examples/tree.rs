//! Dumps the browser row layout (indices, labels, depth) for a CRD with
//! metadata and spec expanded — used to design the smoke-test keystrokes.
//!
//! Run: cargo run --example tree -- configmap

use crdforge::tui::App;

fn main() -> anyhow::Result<()> {
    let key = std::env::args().nth(1).unwrap_or_else(|| "cluster".into());
    let mut app = App::new();
    app.select_crd(&key)?;
    // expand the root's direct children (depth-2 view)
    if let Some(children) = app.crd.as_ref().and_then(|c| c.root.kind.object_children()) {
        for c in children {
            app.expanded
                .insert(crdforge::tui::path_str(&[crdforge::tui::Seg::Key(
                    c.name.clone(),
                )]));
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
