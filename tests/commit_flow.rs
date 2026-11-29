use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture() -> PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("commit-ai-{}-{id}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let status = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&path)
        .status()
        .unwrap();
    assert!(status.success());
    path
}

fn git(path: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(path)
        .status()
        .unwrap();
    assert!(status.success());
}

fn hooked(command: &mut Command) -> &mut Command {
    command
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", ".hooks")
}

#[test]
fn setup_and_later_configuration_select_commit_language() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\ncase \"$*\" in *pt-BR*) printf 'feat: adiciona saudacao\\n';; *) printf 'feat: add greeting\\n';; esac").unwrap();
    git(&path, &["add", "-N", "."]);
    let status = Command::new("chmod").arg("+x").arg(&model).status().unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .args(["--language", "pt-BR"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let message = path.join("message.txt");
    fs::write(&message, "").unwrap();
    let hook = path.join(".hooks/prepare-commit-msg");
    let result = Command::new(&hook).env("XDG_CONFIG_HOME", &config_home).arg(&message).current_dir(&path).output().unwrap();
    assert!(result.status.success());
    assert_eq!(fs::read_to_string(&message).unwrap(), "feat: adiciona saudacao\n");
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["config", "set", "language", "en"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    fs::write(&message, "").unwrap();
    let result = Command::new(&hook).env("XDG_CONFIG_HOME", &config_home).arg(&message).current_dir(&path).output().unwrap();
    assert!(result.status.success());
    assert_eq!(fs::read_to_string(&message).unwrap(), "feat: add greeting\n");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn installs_and_generates_only_for_empty_commit_message() {
    let path = fixture();
    let model = path.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'feat: add greeting\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .args(["install", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let message = path.join("message.txt");
    fs::write(&message, "").unwrap();
    let hook = path.join(".hooks/prepare-commit-msg");
    let result = Command::new(&hook)
        .arg(&message)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(&message).unwrap(),
        "feat: add greeting\n"
    );
    fs::write(&message, "manual message\n").unwrap();
    let result = Command::new(&hook)
        .args([message.to_str().unwrap(), "message"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(fs::read_to_string(&message).unwrap(), "manual message\n");
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn rejects_existing_hook_without_overwriting_it() {
    let path = fixture();
    let hook = path.join(".hooks/prepare-commit-msg");
    fs::create_dir(path.join(".hooks")).unwrap();
    fs::write(&hook, "existing").unwrap();
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .args(["install", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read_to_string(hook).unwrap(), "existing");
    fs::remove_dir_all(path).unwrap();
}
