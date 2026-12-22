//! Stamps each build so a client never talks to a daemon started from a different binary.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn hash_path(hash: &mut u64, path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                let mut children: Vec<_> = entries.flatten().map(|e| e.path()).collect();
                children.sort();
                for child in children {
                    hash_path(hash, &child);
                }
            }
        } else if let Ok(bytes) = fs::read(path) {
            for b in path.to_string_lossy().as_bytes() {
                *hash ^= u64::from(*b);
                *hash = hash.wrapping_mul(0x100_0000_01b3);
            }
            for b in bytes {
                *hash ^= u64::from(b);
                *hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        }
    }
}

fn main() {
    let inputs = ["src", "assets", "Cargo.toml", "Cargo.lock", "build.rs"];
    for path in inputs {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    for path in inputs {
        hash_path(&mut digest, Path::new(path));
    }
    let stamp = if let Ok(val) = std::env::var("SOURCE_DATE_EPOCH") {
        match val.parse::<u128>() {
            Ok(epoch) => format!("{epoch:x}-{digest:016x}"),
            Err(err) => {
                println!("cargo:warning=ignoring unparseable SOURCE_DATE_EPOCH ({val:?}): {err}");
                let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos());
                format!("{nanos:x}-{digest:016x}")
            }
        }
    } else {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos());
        format!("{nanos:x}-{digest:016x}")
    };
    println!("cargo:rustc-env=HBA_BUILD_ID={stamp}");
}
