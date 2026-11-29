use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

fn fixture() -> PathBuf {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = loop {
        let next = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let candidate =
            std::env::temp_dir().join(format!("commit-ai-{}-{id}-{next}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("unable to create test repository: {error}"),
        }
    };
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
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .args(["--language", "pt-BR"])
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
        .env("XDG_CONFIG_HOME", &config_home)
        .arg(&message)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        fs::read_to_string(&message).unwrap(),
        "feat: adiciona saudacao\n"
    );
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["config", "set", "language", "en"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    fs::write(&message, "").unwrap();
    let result = Command::new(&hook)
        .env("XDG_CONFIG_HOME", &config_home)
        .arg(&message)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        fs::read_to_string(&message).unwrap(),
        "feat: add greeting\n"
    );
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

#[test]
fn checks_github_release_with_configured_repository() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .args(["--github-repo", "andre/commit-ai"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    let tools = path.join("tools");
    fs::create_dir(&tools).unwrap();
    let curl = tools.join("curl");
    fs::write(
        &curl,
        "#!/bin/sh\nprintf 'https://github.com/andre/commit-ai/releases/tag/v9.2.1'",
    )
    .unwrap();
    let status = Command::new("chmod").arg("+x").arg(&curl).status().unwrap();
    assert!(status.success());
    let current_path = std::env::var("PATH").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", &config_home)
        .env("PATH", format!("{}:{current_path}", tools.display()))
        .args(["update", "check"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .contains("Update available: v9.2.1")
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn interactive_setup_accepts_model_language_and_repository() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let input = format!("{}\npt-BR\nandre/commit-ai\n", model.display());
    let mut child = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .arg("setup")
        .current_dir(&path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    let config = fs::read_to_string(config_home.join("commit-ai/config")).unwrap();
    assert!(config.contains("language=pt-BR"));
    assert!(config.contains("github_repo=andre/commit-ai"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn invalid_model_output_preserves_manual_commit_flow() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'invalid message\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let message = path.join("message.txt");
    fs::write(&message, "").unwrap();
    let result = Command::new(path.join(".hooks/prepare-commit-msg"))
        .env("XDG_CONFIG_HOME", &config_home)
        .arg(&message)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("generation failed"));
    assert_eq!(fs::read_to_string(&message).unwrap(), "");
    fs::remove_dir_all(path).unwrap();
}
