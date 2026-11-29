use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn installer_builds_from_locked_source_and_runs_setup_with_options() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "commit-ai-installer-{}-{nonce}",
        std::process::id()
    ));
    let bin = directory.join("bin");
    let log = directory.join("log");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir(&log).unwrap();
    fs::write(
        bin.join("cargo"),
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_LOG/cargo\"\n",
    )
    .unwrap();
    fs::write(
        bin.join("commit-ai"),
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_LOG/setup\"\n",
    )
    .unwrap();
    for executable in ["cargo", "commit-ai"] {
        let status = Command::new("chmod")
            .arg("+x")
            .arg(bin.join(executable))
            .status()
            .unwrap();
        assert!(status.success());
    }
    let current_path = std::env::var("PATH").unwrap();
    let result = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--model", "qwen-0.8b", "--language", "en"])
        .env("PATH", format!("{}:{current_path}", bin.display()))
        .env("TEST_LOG", &log)
        .env("HOME", &directory)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let cargo = fs::read_to_string(log.join("cargo")).unwrap();
    assert!(
        cargo.contains("install --git https://github.com/Glazastyy/commit-ai.git --locked --force")
    );
    assert_eq!(
        fs::read_to_string(log.join("setup")).unwrap().trim(),
        "setup --model qwen-0.8b --language en"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn installer_bootstraps_rust_when_cargo_is_missing() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "commit-ai-rustup-test-{}-{nonce}",
        std::process::id()
    ));
    let bin = directory.join("bin");
    let log = directory.join("log");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir(&log).unwrap();
    let fake_cargo = directory.join("fake-cargo");
    let fake_app = directory.join("fake-app");
    fs::write(
        &fake_cargo,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_LOG/cargo\"\n",
    )
    .unwrap();
    fs::write(
        &fake_app,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_LOG/setup\"\n",
    )
    .unwrap();
    let fake_rustup = directory.join("fake-rustup");
    fs::write(&fake_rustup, "#!/bin/sh\nmkdir -p \"$HOME/.cargo/bin\"\ncp \"$TEST_FAKE_CARGO\" \"$HOME/.cargo/bin/cargo\"\ncp \"$TEST_FAKE_APP\" \"$HOME/.cargo/bin/commit-ai\"\nprintf 'PATH=\"%s:$PATH\"; export PATH\\n' \"$HOME/.cargo/bin\" > \"$HOME/.cargo/env\"\n").unwrap();
    fs::write(bin.join("curl"), "#!/bin/sh\nwhile [ \"$1\" != '--output' ]; do shift; done\nshift\ncp \"$TEST_FAKE_RUSTUP\" \"$1\"\n").unwrap();
    for executable in [&fake_cargo, &fake_app, &fake_rustup, &bin.join("curl")] {
        let status = Command::new("chmod")
            .arg("+x")
            .arg(executable)
            .status()
            .unwrap();
        assert!(status.success());
    }
    let result = Command::new("sh")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--model", "qwen-0.8b", "--language", "en"])
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HOME", &directory)
        .env("TEST_LOG", &log)
        .env("TEST_FAKE_CARGO", &fake_cargo)
        .env("TEST_FAKE_APP", &fake_app)
        .env("TEST_FAKE_RUSTUP", &fake_rustup)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(log.join("cargo").exists());
    assert_eq!(
        fs::read_to_string(log.join("setup")).unwrap().trim(),
        "setup --model qwen-0.8b --language en"
    );
    fs::remove_dir_all(directory).unwrap();
}
