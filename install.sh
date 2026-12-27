#!/bin/sh
set -eu

cd "$(dirname "$0")"
dest="$HOME/.codex/codex-hud"
mkdir -p "$dest"
stage=$(mktemp -d "$dest/.install.XXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
echo "Building codex-hud..."
cargo install --quiet --locked --path . --bin codex-hud --root "$stage" --no-track
chmod 755 "$stage/bin/codex-hud"
install -m 644 integration/hud.zsh "$stage/hud.zsh"

# Both renames stay on the target filesystem. Keep the old executable until
# the wrapper is in place, without moving the user's other files.
bin="$dest/codex-hud"
wrapper="$dest/hud.zsh"
if [ -d "$bin" ] || [ -d "$wrapper" ]; then
    echo "Expected files at $bin and $wrapper" >&2
    exit 1
fi
if [ -e "$bin" ] || [ -L "$bin" ]; then
    ln -P "$bin" "$stage/previous"
fi
trap '' HUP INT TERM
mv -f "$stage/bin/codex-hud" "$bin"
if ! mv -f "$stage/hud.zsh" "$wrapper"; then
    if [ -e "$stage/previous" ] || [ -L "$stage/previous" ]; then
        if ! mv -f "$stage/previous" "$bin"; then
            trap - EXIT
            echo "Rollback failed. Previous executable saved at $stage/previous" >&2
        fi
    else
        rm -f "$bin"
    fi
    exit 1
fi
printf 'Installed in %s\n' "$dest"
printf '%s\n' 'export PATH="$HOME/.codex/codex-hud:$PATH"'
