#!/bin/sh
# Installs Hesychia, or reinstalls it when run again: the compiler `hsy` goes to ~/.hesychia/bin,
# which bash and zsh find on their PATH.
#
#   chmod +x install.sh && ./install.sh
#
# Each run starts from a clean state: ~/.hesychia is deleted first, then `hsy` comes ready-built
# from the latest release when there is one for this system; else it is built from the C in the
# sources' `bootstrap/`, cloned into ~/.hesychia/src, which needs git and the C compiler programs
# need anyway.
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

# Deletes the previous installation, so that this one starts from a clean state. Only a folder
# that holds nothing but what this script puts there is deleted: a HESYCHIA_HOME pointing to
# another folder (the home folder, a project) is refused rather than wiped.
clean() {
    case "$HOME_DIR" in
        "" | / | "$HOME" | "$HOME/") fail "HESYCHIA_HOME=$HOME_DIR cannot be the installation folder" ;;
    esac
    [ -e "$HOME_DIR" ] || return 0
    [ -d "$HOME_DIR" ] || fail "$HOME_DIR exists and is not a folder: remove it, then run this script again"
    for entry in "$HOME_DIR"/* "$HOME_DIR"/.[!.]* "$HOME_DIR"/..?*; do
        [ -e "$entry" ] || [ -L "$entry" ] || continue
        case "${entry##*/}" in
            bin | src) ;;
            *) fail "$HOME_DIR holds $entry, which is not Hesychia's: remove it, or the folder, then run this script again" ;;
        esac
    done
    say "removing the previous installation in $HOME_DIR"
    rm -rf "$HOME_DIR"
}

# The name of the release's binary for this system, or nothing when it has none.
asset() {
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) echo hsy-x86_64-linux ;;
        Linux-aarch64 | Linux-arm64) echo hsy-aarch64-linux ;;
        Darwin-x86_64) echo hsy-x86_64-macos ;;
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

# Builds hsy from a fresh clone of the sources into $1, with the C compiler alone.
build() {
    command -v git >/dev/null 2>&1 || fail "git is needed to build hsy: install it, then run this script again"
    say "downloading Hesychia into $SOURCES"
    git clone --quiet "$REPOSITORY" "$SOURCES"
    say "building hsy (about a minute)"
    if [ -z "${CC:-}" ]; then
        CC=cc
        command -v cc >/dev/null 2>&1 || CC=$(command -v gcc || command -v clang)
    fi
    CC="$CC" sh "$SOURCES/bootstrap/build.sh" >/dev/null
    cp "$SOURCES/bootstrap/hsy" "$1"
}

clean
mkdir -p "$BIN"
if [ "${HESYCHIA_FROM_SOURCE:-}" != 1 ] && download "$BIN/hsy"; then
    say "downloaded hsy from the latest release"
else
    rm -f "$BIN/hsy"
    build "$BIN/hsy"
fi
chmod +x "$BIN/hsy"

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
