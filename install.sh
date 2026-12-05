#!/bin/sh
# Installs Hesychia, or updates it when run again: the compiler `hsy` goes to ~/.hesychia/bin,
# which bash and zsh find on their PATH.
#
#   chmod +x install.sh && ./install.sh
#
# `hsy` comes ready-built from the latest release when there is one for this system; else it is
# built from the sources, cloned into ~/.hesychia/src, which needs git and Rust.
#
# HESYCHIA_HOME sets another folder than ~/.hesychia, HESYCHIA_REPOSITORY another repository,
# and HESYCHIA_FROM_SOURCE=1 builds from the sources even when a release has a binary.
set -eu

REPOSITORY="${HESYCHIA_REPOSITORY:-https://github.com/The-Hesychia-language/Hesychia.git}"
HOME_DIR="${HESYCHIA_HOME:-$HOME/.hesychia}"
SOURCES="$HOME_DIR/src"
BIN="$HOME_DIR/bin"
MARK="# Hesychia"

say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

# Building programs needs a C compiler, however hsy itself is installed.
if ! command -v cc >/dev/null 2>&1 && ! command -v gcc >/dev/null 2>&1 && ! command -v clang >/dev/null 2>&1; then
    case "$(uname -s)" in
        Darwin) fail "a C compiler is needed: run \`xcode-select --install\`, then this script again" ;;
        *) fail "a C compiler is needed: install gcc or clang (\`sudo apt install build-essential\` on Debian or Ubuntu), then run this script again" ;;
    esac
fi

# The name of the release's binary for this system, or nothing when it has none.
asset() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) echo hsy-x86_64-linux ;;
        Darwin-arm64) echo hsy-aarch64-macos ;;
        *) echo "" ;;
    esac
}

# Downloads the latest release's binary into $1; fails when there is none, or it does not run.
download() {
    name=$(asset)
    [ -n "$name" ] || return 1
    url="${REPOSITORY%.git}/releases/latest/download/$name"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$1" 2>/dev/null || return 1
    elif command -v wget >/dev/null 2>&1; then
        wget -q "$url" -O "$1" || return 1
    else
        return 1
    fi
    chmod +x "$1"
    "$1" --version >/dev/null 2>&1
}

# Builds hsy from the sources into $1: cloned the first time, brought up to date after.
build() {
    command -v git >/dev/null 2>&1 || fail "git is needed to build hsy: install it, then run this script again"
    if ! command -v cargo >/dev/null 2>&1; then
        [ -x "$HOME/.cargo/bin/cargo" ] && PATH="$HOME/.cargo/bin:$PATH"
    fi
    command -v cargo >/dev/null 2>&1 || fail "Rust is needed to build hsy: install it from https://rustup.rs, then run this script again"
    # The oldest Rust that builds hsy, as `rust-version` in Cargo.toml says.
    need_minor=88
    have=$(rustc --version 2>/dev/null | cut -d' ' -f2)
    minor=$(printf '%s' "$have" | cut -d. -f2)
    if [ "$(printf '%s' "$have" | cut -d. -f1)" = 1 ] && [ "${minor:-0}" -lt "$need_minor" ]; then
        if command -v rustup >/dev/null 2>&1; then
            fail "Rust $have is too old: hsy needs 1.$need_minor or later. Run \`rustup update stable\`, then this script again"
        fi
        fail "Rust $have is too old: hsy needs 1.$need_minor or later. Update Rust, then run this script again"
    fi
    if [ -d "$SOURCES/.git" ]; then
        say "updating Hesychia in $SOURCES"
        git -C "$SOURCES" fetch --quiet origin
        git -C "$SOURCES" reset --quiet --hard origin/HEAD
    else
        say "downloading Hesychia into $SOURCES"
        rm -rf "$SOURCES"
        mkdir -p "$HOME_DIR"
        git clone --quiet "$REPOSITORY" "$SOURCES"
    fi
    say "building hsy (a few minutes the first time)"
    cargo build --quiet --release --manifest-path "$SOURCES/Cargo.toml"
    cp "$SOURCES/target/release/hsy" "$1"
}

mkdir -p "$BIN"
fresh="$BIN/hsy.new"
rm -f "$fresh"
if [ "${HESYCHIA_FROM_SOURCE:-}" != 1 ] && download "$fresh"; then
    say "downloaded hsy from the latest release"
else
    rm -f "$fresh"
    build "$fresh"
fi
# The new binary replaces the old one.
chmod +x "$fresh"
mv -f "$fresh" "$BIN/hsy"

# Each shell finds hsy on its PATH, once: the line is added only if it is not there yet.
line="export PATH=\"$BIN:\$PATH\""
added=""
for rc in "$HOME/.bashrc" "$HOME/.zshrc"; do
    if ! grep -qs "$MARK" "$rc"; then
        printf '\n%s\n%s\n' "$MARK" "$line" >> "$rc"
        added="$added $rc"
    fi
done
# macOS opens bash as a login shell, which reads .bash_profile rather than .bashrc.
if [ "$(uname -s)" = Darwin ] && [ -f "$HOME/.bash_profile" ] && ! grep -qs "$MARK" "$HOME/.bash_profile"; then
    printf '\n%s\n%s\n' "$MARK" "$line" >> "$HOME/.bash_profile"
    added="$added $HOME/.bash_profile"
fi

say "installed $("$BIN/hsy" --version) in $BIN"
if [ -n "$added" ]; then
    say "added $BIN to PATH in:$added"
    say "open a new terminal, or run: export PATH=\"$BIN:\$PATH\""
fi
