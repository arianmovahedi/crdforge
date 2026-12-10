//! Prints a sample Cluster manifest produced by the emitter, using values as
//! if a user had answered the TUI questions.
//!
//! Run: cargo run --example sample

use crdforge::emit;
use crdforge::schema::load_crd;
use serde_json::json;

fn main() -> anyhow::Result<()> {
    let crd = load_crd("cluster")?;
    let values = json!({
        "metadata": {
            "name": "pg-cluster",
            "labels": { "app": "pg" },
        },
        "spec": {
            "instances": 3,
            "storage": { "size": "10Gi", "storageClass": "fast-ssd" },
            "postgresql": {
                "parameters": { "shared_buffers": "1GB", "work_mem": "32MB" },
            },
            "backup": { "target": "prefer-standby" },
            "bootstrap": {
                "initdb": { "database": "app", "owner": "app" },
            },
            "externalClusters": [
                {
                    "name": "source",
                    "barmanObjectStore": { "destinationPath": "s3://bucket/pg" },
                }
            ],
            "env": [
                { "name": "FOO", "value": "bar" },
                { "name": "TZ", "value": "UTC" },
            ],
        },
    });
    print!("{}", emit::emit_manifest(&crd, &values));
    println!("\n--- validation ---");
    for w in emit::validate(&crd, &values) {
        println!("! {w}");
    }
    Ok(())
}
