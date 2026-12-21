//! Stamps each build so a client never talks to a daemon started from a different binary.

use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    for path in ["src", "assets", "Cargo.toml", "Cargo.lock", "build.rs"] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let stamp = match std::env::var("SOURCE_DATE_EPOCH").ok().and_then(|v| v.parse::<u128>().ok()) {
        Some(epoch) => epoch,
        None => SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos()),
    };
    println!("cargo:rustc-env=HBA_BUILD_ID={stamp:x}");
}
