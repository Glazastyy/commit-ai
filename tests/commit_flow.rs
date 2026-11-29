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
        .args(["setup", "--local", "--llamafile"])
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
    fs::write(&model, "#!/bin/sh\ncase \"$*\" in *--nothink*) printf 'feat: add greeting\\n';; *) printf 'invalid output\\n';; esac").unwrap();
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
fn checks_github_head_commit_with_configured_repository() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--local", "--llamafile"])
        .arg(&model)
        .args(["--github-repo", "andre/commit-ai"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    let tools = path.join("tools");
    fs::create_dir(&tools).unwrap();
    let git = tools.join("git");
    fs::write(
        &git,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_GIT_LOG\"\nprintf '0123456789abcdef0123456789abcdef01234567\\tHEAD\\n'",
    )
    .unwrap();
    let status = Command::new("chmod").arg("+x").arg(&git).status().unwrap();
    assert!(status.success());
    let current_path = std::env::var("PATH").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", &config_home)
        .env("TEST_GIT_LOG", path.join("git-call.txt"))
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
            .contains("0123456789abcdef0123456789abcdef01234567")
    );
    let call = fs::read_to_string(path.join("git-call.txt")).unwrap();
    assert!(call.contains("https://github.com/andre/commit-ai.git HEAD"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn updates_from_the_checked_github_commit() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let setup = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--local", "--llamafile"])
        .arg(&model)
        .args(["--github-repo", "andre/commit-ai"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(setup.status.success());
    let tools = path.join("tools");
    fs::create_dir(&tools).unwrap();
    let git = tools.join("git");
    fs::write(
        &git,
        "#!/bin/sh\nprintf '0123456789abcdef0123456789abcdef01234567\\tHEAD\\n'",
    )
    .unwrap();
    let cargo = tools.join("cargo");
    fs::write(
        &cargo,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" > \"$TEST_CARGO_LOG\"\nexit \"${TEST_CARGO_EXIT:-0}\"",
    )
    .unwrap();
    for binary in [&git, &cargo] {
        assert!(
            Command::new("chmod")
                .arg("+x")
                .arg(binary)
                .status()
                .unwrap()
                .success()
        );
    }
    let current_path = std::env::var("PATH").unwrap();
    let run = |exit: &str| {
        Command::new(env!("CARGO_BIN_EXE_commit-ai"))
            .env("XDG_CONFIG_HOME", &config_home)
            .env("TEST_CARGO_LOG", path.join("cargo-call.txt"))
            .env("TEST_CARGO_EXIT", exit)
            .env("PATH", format!("{}:{current_path}", tools.display()))
            .arg("update")
            .current_dir(&path)
            .output()
            .unwrap()
    };
    let result = run("0");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        String::from_utf8_lossy(&result.stdout)
            .contains("0123456789abcdef0123456789abcdef01234567")
    );
    assert_eq!(
        fs::read_to_string(path.join("cargo-call.txt"))
            .unwrap()
            .trim(),
        "install --git https://github.com/andre/commit-ai.git --rev 0123456789abcdef0123456789abcdef01234567 --locked --force"
    );
    let failed = run("7");
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("Cargo install failed"));
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn interactive_setup_accepts_model_language_and_repository() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let input = format!("4\n{}\npt-BR\nandre/commit-ai\n", model.display());
    let mut child = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--local"])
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
        .args(["setup", "--local", "--llamafile"])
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

#[test]
fn setup_defaults_to_existing_global_hooks_outside_a_repository() {
    let path = fixture();
    let home = path.with_extension("home");
    fs::create_dir(&home).unwrap();
    let hooks = home.join("git-hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(hooks.join("commit-msg"), "existing hook").unwrap();
    let global_config = home.join("gitconfig");
    let status = Command::new("git")
        .args(["config", "--file"])
        .arg(&global_config)
        .arg("core.hooksPath")
        .arg(&hooks)
        .status()
        .unwrap();
    assert!(status.success());
    let model = path.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .current_dir(&home)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(hooks.join("prepare-commit-msg").exists());
    assert_eq!(
        fs::read_to_string(hooks.join("commit-msg")).unwrap(),
        "existing hook"
    );
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn global_setup_configures_git_and_preserves_repository_hooks() {
    let path = fixture();
    let home = path.with_extension("home-global");
    fs::create_dir(&home).unwrap();
    let global_config = home.join("gitconfig");
    let model = home.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .current_dir(&home)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let hooks = home.join("config/commit-ai/hooks");
    assert!(hooks.join("prepare-commit-msg").exists());
    assert!(hooks.join("post-commit").exists());
    let repository_hook = path.join(".git/hooks/post-commit");
    fs::write(&repository_hook, "#!/bin/sh\nprintf delegated > \"$1\"\n").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&repository_hook)
        .status()
        .unwrap();
    assert!(status.success());
    let marker = path.join("delegated.txt");
    let status = Command::new(hooks.join("post-commit"))
        .arg(&marker)
        .current_dir(&path)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(fs::read_to_string(marker).unwrap(), "delegated");
    let value = Command::new("git")
        .args(["config", "--file"])
        .arg(&global_config)
        .arg("--get")
        .arg("core.hooksPath")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(value.stdout).unwrap().trim(),
        hooks.to_str().unwrap()
    );
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn local_setup_limits_generation_to_selected_repository() {
    let path = fixture();
    let other = fixture();
    let home = path.with_extension("home-local");
    fs::create_dir(&home).unwrap();
    let hooks = home.join("hooks");
    fs::create_dir(&hooks).unwrap();
    let global_config = home.join("gitconfig");
    let status = Command::new("git")
        .args(["config", "--file"])
        .arg(&global_config)
        .arg("core.hooksPath")
        .arg(&hooks)
        .status()
        .unwrap();
    assert!(status.success());
    let model = home.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'feat: selected only\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--local", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(other.join("greeting.txt"), "hello\n").unwrap();
    git(&other, &["add", "greeting.txt"]);
    let message = other.join("message.txt");
    fs::write(&message, "").unwrap();
    let result = Command::new(hooks.join("prepare-commit-msg"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .arg(&message)
        .current_dir(&other)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(fs::read_to_string(message).unwrap(), "");
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(other).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setup_can_target_repository_path_from_elsewhere() {
    let path = fixture();
    let home = path.with_extension("home-target");
    fs::create_dir(&home).unwrap();
    let hooks = home.join("hooks");
    fs::create_dir(&hooks).unwrap();
    let global_config = home.join("gitconfig");
    let status = Command::new("git")
        .args(["config", "--file"])
        .arg(&global_config)
        .arg("core.hooksPath")
        .arg(&hooks)
        .status()
        .unwrap();
    assert!(status.success());
    let model = home.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--repository"])
        .arg(&path)
        .args(["--llamafile"])
        .arg(&model)
        .current_dir(&home)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(hooks.join("prepare-commit-msg").exists());
    let config = fs::read_to_string(home.join("config/commit-ai/config")).unwrap();
    assert!(config.contains(&format!("enabled_repo={}", path.display())));
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn setup_upgrades_its_previous_hook_without_touching_other_hooks() {
    let path = fixture();
    let home = path.with_extension("home-upgrade");
    fs::create_dir(&home).unwrap();
    let hooks = home.join("hooks");
    fs::create_dir(&hooks).unwrap();
    let global_config = home.join("gitconfig");
    let status = Command::new("git")
        .args(["config", "--file"])
        .arg(&global_config)
        .arg("core.hooksPath")
        .arg(&hooks)
        .status()
        .unwrap();
    assert!(status.success());
    let old_hook = hooks.join("prepare-commit-msg");
    fs::write(
        &old_hook,
        format!(
            "#!/bin/sh\nexec '{}' hook \"$@\"\n",
            env!("CARGO_BIN_EXE_commit-ai")
        ),
    )
    .unwrap();
    fs::write(hooks.join("commit-msg"), "existing hook").unwrap();
    let model = home.join("model.llamafile");
    fs::write(&model, "model").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .current_dir(&home)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read_to_string(old_hook)
            .unwrap()
            .contains("hook \"$@\"")
    );
    assert_eq!(
        fs::read_to_string(hooks.join("commit-msg")).unwrap(),
        "existing hook"
    );
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn global_setup_generates_message_during_real_git_commit() {
    let path = fixture();
    let home = path.with_extension("home-real-commit");
    fs::create_dir(&home).unwrap();
    let global_config = home.join("gitconfig");
    let model = home.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'feat: add greeting\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .args(["setup", "--llamafile"])
        .arg(&model)
        .current_dir(&home)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let result = Command::new("git")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--no-gpg-sign",
        ])
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("GIT_CONFIG_GLOBAL", &global_config)
        .env("GIT_EDITOR", "true")
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let message = Command::new("git")
        .args(["log", "-1", "--format=%s"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(message.stdout).unwrap().trim(),
        "feat: add greeting"
    );
    fs::remove_dir_all(path).unwrap();
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn generates_with_shell_bootstrapped_llamafile() {
    let path = fixture();
    let model = path.join("model.llamafile");
    fs::write(&model, "printf 'feat: add greeting\\n'\n").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let result = Command::new(env!("CARGO_BIN_EXE_commit-ai"))
        .env("XDG_CONFIG_HOME", path.join("config"))
        .args(["generate", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap().trim(),
        "feat: add greeting"
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn commit_marker_generates_without_opening_editor() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'feat: add greeting\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--local", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let result = hooked(&mut Command::new("git"))
        .env("XDG_CONFIG_HOME", &config_home)
        .env("GIT_EDITOR", "false")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-m",
            ":ai",
        ])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let message = Command::new("git")
        .args(["log", "-1", "--format=%s"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(message.stdout).unwrap().trim(),
        "feat: add greeting"
    );
    fs::write(path.join("notes.txt"), "manual\n").unwrap();
    git(&path, &["add", "notes.txt"]);
    let result = hooked(&mut Command::new("git"))
        .env("XDG_CONFIG_HOME", &config_home)
        .env("GIT_EDITOR", "false")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-m",
            "docs: keep manual message",
        ])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    let message = Command::new("git")
        .args(["log", "-1", "--format=%s"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(message.stdout).unwrap().trim(),
        "docs: keep manual message"
    );
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn commit_marker_aborts_if_model_fails() {
    let path = fixture();
    let config_home = path.join("config-home");
    let model = path.join("model.llamafile");
    fs::write(&model, "#!/bin/sh\nprintf 'invalid output\\n'").unwrap();
    let status = Command::new("chmod")
        .arg("+x")
        .arg(&model)
        .status()
        .unwrap();
    assert!(status.success());
    let result = hooked(&mut Command::new(env!("CARGO_BIN_EXE_commit-ai")))
        .env("XDG_CONFIG_HOME", &config_home)
        .args(["setup", "--local", "--llamafile"])
        .arg(&model)
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(result.status.success());
    fs::write(
        path.join(".hooks/prepare-commit-msg"),
        format!(
            "#!/bin/sh\n'{}' hook \"$@\"\nexit 0\n",
            env!("CARGO_BIN_EXE_commit-ai")
        ),
    )
    .unwrap();
    fs::write(path.join("greeting.txt"), "hello\n").unwrap();
    git(&path, &["add", "greeting.txt"]);
    let result = hooked(&mut Command::new("git"))
        .env("XDG_CONFIG_HOME", &config_home)
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-m",
            ":ai",
        ])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(!result.status.success());
    let result = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD"])
        .current_dir(&path)
        .output()
        .unwrap();
    assert!(!result.status.success());
    fs::remove_dir_all(path).unwrap();
}
