//! Records the compiler version for `charify version`, and which files of the neural networks fit this version.

use std::{env, fs, process::Command};

include!("src/networks/hash.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc).arg("--version").output().ok();
    let text = output.and_then(|o| String::from_utf8(o.stdout).ok());
    // "rustc 1.90.0 (hash date)"
    let version = text.as_deref().and_then(|t| t.split(' ').nth(1));
    println!(
        "cargo::rustc-env=CHARIFY_RUST_VERSION={}",
        version.unwrap_or("unknown")
    );
    println!("cargo::rerun-if-changed=src/networks/hash.rs");
    for name in ["u2netp", "teed", "deepaa"] {
        let path = format!("assets/networks/{name}.net");
        let file = fs::read(&path).expect("the networks are in the repository");
        println!("cargo::rerun-if-changed={path}");
        println!("cargo::rustc-env=CHARIFY_NETWORK_{name}={}", hash(&file));
    }
}
