//! Ship every camera profile in `share/cameras`: generates the list `init` installs
//! (`src/init.rs` STARTER_CAMERAS), so a new `.cam` file there needs no code change.
//! Also records which commit the program is built from (`MAGVAULT_COMMIT`, with
//! `-dirty` for uncommitted changes) and that commit's date (`MAGVAULT_COMMIT_DATE`), for
//! `--version` and the About page. A build from a source package with no git sets both
//! from the environment, or gets `unknown`.

use std::path::Path;

fn main() {
    commit();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("share/cameras");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("share/cameras")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".cam"))
        .collect();
    names.sort();
    let mut out = String::from("&[\n");
    for n in &names {
        println!("cargo:rerun-if-changed={}", dir.join(n).display());
        out.push_str(&format!("    ({n:?}, include_str!({:?})),\n", dir.join(n).display().to_string()));
    }
    out.push(']');
    let dest =
        Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR for a build script")).join("starter_cameras.rs");
    std::fs::write(dest, out).expect("cannot write the starter camera list into OUT_DIR");
}

/// The commit and its date, from git when this is a checkout.
fn commit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in [".git/HEAD", ".git/index"] {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }
    println!("cargo:rerun-if-env-changed=MAGVAULT_COMMIT");
    println!("cargo:rerun-if-env-changed=MAGVAULT_COMMIT_DATE");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let commit = std::env::var("MAGVAULT_COMMIT")
        .ok()
        .or_else(|| git(&["describe", "--always", "--dirty", "--abbrev=7", "--exclude=*"]))
        .unwrap_or_else(|| "unknown".into());
    let date = std::env::var("MAGVAULT_COMMIT_DATE")
        .ok()
        .or_else(|| git(&["log", "-1", "--format=%cs"]))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=MAGVAULT_COMMIT={commit}");
    println!("cargo:rustc-env=MAGVAULT_COMMIT_DATE={date}");
}
