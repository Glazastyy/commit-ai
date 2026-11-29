# commit-ai

`commit-ai` is a small Rust app that writes a suggested commit message from your staged changes. It runs locally with [Mozilla AI's llamafile](https://github.com/mozilla-ai/llamafile), so your diff stays on your computer.

## Get started

You need Git and `curl`. If Rust is missing, the installer installs it through the [official rustup installer](https://rust-lang.github.io/rustup/installation/other) with the minimal profile.

```sh
curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/Glazastyy/commit-ai/main/install.sh | sh
```

The installer builds `commit-ai` from the repository's locked dependencies and starts setup in your terminal. Setup shows a model picker, downloads your choice, asks for a commit language, and installs the Git hook globally. You do not need to repeat setup in every repository.

If you already have the source, run `cargo install --path .` from the project directory and then `commit-ai setup` from any directory. You can also inspect and run [install.sh](install.sh) directly.

| Choice | Model | Download size |
| --- | --- | ---: |
| 1, default | Qwen3.5 0.8B | 1.2 GB |
| 2 | Bonsai 1.7B | 292 MB |
| 3 | Qwen3.5 2B | 2.9 GB |
| 4 | Your own llamafile | No download |

The downloads come from [Mozilla AI's model repository](https://huggingface.co/mozilla-ai/llamafile_0.10). `commit-ai` pins the model revision and verifies the file size and SHA-256 before using a download. Verified models are reused from `~/.local/share/commit-ai/models` or `$XDG_DATA_HOME/commit-ai/models`. Bonsai is the smallest option, but its aggressive quantization may produce less reliable messages.

If Git already has a global `core.hooksPath`, setup adds `prepare-commit-msg` there and leaves the other hooks alone. Otherwise, it creates a global hooks directory and forwards other Git hook events to existing repository hooks. Setup will not overwrite an unrelated `prepare-commit-msg` hook.

## Limit it to one repository

Run this inside the repository:

```sh
commit-ai setup --local
```

Or specify its path from anywhere:

```sh
commit-ai setup --repository /path/to/repository
```

Both options show the same model picker and limit message generation to the selected repository. For unattended setup, supply the model and language explicitly:

```sh
commit-ai setup --model qwen-0.8b --language en
commit-ai setup --repository /path/to/repository --model bonsai-1.7b --language pt-BR
commit-ai setup --llamafile /path/to/model.llamafile --language en
```

## Use it

```sh
git add file.txt
git commit -m :ai
```

Run `git commit` to review the suggestion in Git's editor. Run `git commit -m :ai` to generate the message and commit without opening the editor. If generation fails in this mode, the commit is aborted. Other messages supplied with `-m` remain unchanged. Filled templates, merges, squashes, and amends also remain unchanged.

On Unix systems that reject llamafile's portable executable format, `commit-ai` starts the model through `sh` automatically.

```sh
commit-ai generate
commit-ai config show
commit-ai config set language pt-BR
commit-ai config set model /path/to/another-model.llamafile
commit-ai config set github-repo owner/repository
commit-ai update check
commit-ai update
```

Settings live in `~/.config/commit-ai/config` or `$XDG_CONFIG_HOME/commit-ai/config`. `update check` compares the commit built into the installed binary with the default branch's latest commit on GitHub. The repository defaults to `Glazastyy/commit-ai`; no tag or release is needed. Run `commit-ai update` to install the exact commit found on GitHub using Cargo. Cargo must be available on your `PATH`.

The staged diff is limited to 48 KiB, model output to 8 KiB, and inference to 120 seconds. The app does not send diffs to a remote service.

## Check the project

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
cargo build --release
```
