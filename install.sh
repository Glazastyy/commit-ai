#!/bin/sh
set -eu

if ! command -v curl >/dev/null 2>&1; then
    printf '%s\n' 'commit-ai installer: curl is required.' >&2
    exit 1
fi

if ! command -v git >/dev/null 2>&1; then
    printf '%s\n' 'commit-ai installer: Git is required.' >&2
    exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
    rustup_script=$(mktemp "${TMPDIR:-/tmp}/commit-ai-rustup.XXXXXX")
    trap 'rm -f "$rustup_script"' EXIT HUP INT TERM
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 --fail --silent --show-error --location --output "$rustup_script" https://sh.rustup.rs
    sh "$rustup_script" -y --no-modify-path --profile minimal
    cargo_env="${CARGO_HOME:-$HOME/.cargo}/env"
    if [ ! -f "$cargo_env" ]; then
        printf '%s\n' 'commit-ai installer: Rust installed, but the Cargo environment file was not found.' >&2
        exit 1
    fi
    . "$cargo_env"
fi

cargo install --git https://github.com/Glazastyy/commit-ai.git --locked --force

if command -v commit-ai >/dev/null 2>&1; then
    commit_ai_bin=$(command -v commit-ai)
else
    commit_ai_bin="${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin/commit-ai"
fi

if [ ! -x "$commit_ai_bin" ]; then
    printf '%s\n' 'commit-ai installer: the installed executable was not found.' >&2
    exit 1
fi

if [ "$#" -gt 0 ]; then
    "$commit_ai_bin" setup "$@"
elif [ -r /dev/tty ]; then
    "$commit_ai_bin" setup </dev/tty
else
    printf '%s\n' 'commit-ai is installed. Run commit-ai setup in an interactive terminal to choose a model.'
fi
