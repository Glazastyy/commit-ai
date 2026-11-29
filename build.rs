use std::env;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=.git/HEAD");
    println!("cargo::rerun-if-changed=.git/index");
    let directory = env::var("CARGO_MANIFEST_DIR").expect("Cargo manifest directory is required");
    let revision = Command::new("git")
        .args(["-C", &directory, "rev-parse", "--verify", "HEAD"])
        .output();
    let clean = Command::new("git")
        .args(["-C", &directory, "diff", "--quiet", "HEAD", "--"])
        .status();
    let commit = match (revision, clean) {
        (Ok(revision), Ok(clean)) if revision.status.success() && clean.success() => {
            let value = String::from_utf8_lossy(&revision.stdout).trim().to_string();
            if value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                value
            } else {
                "unknown".to_string()
            }
        }
        _ => "unknown".to_string(),
    };
    println!("cargo::rustc-env=COMMIT_AI_BUILD_COMMIT={commit}");
}
