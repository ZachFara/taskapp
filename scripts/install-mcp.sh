#!/usr/bin/env bash
# Builds taskapp-mcp (release) and installs it next to the taskapp CLI in ~/.local/bin.
# Installers add, never overwrite: an existing taskapp-mcp is archived beside it first. The owner runs this.
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
bin_dir="$HOME/.local/bin"
dest="$bin_dir/taskapp-mcp"

cargo build --release -q -p taskapp-mcp --manifest-path "$repo/Cargo.toml"
built="${CARGO_TARGET_DIR:-$repo/target}/release/taskapp-mcp"
[[ -x "$built" ]] || { echo "The build left no binary at $built" >&2; exit 1; }

mkdir -p "$bin_dir"
[[ ! -L "$dest" ]] || { echo "$dest is a symlink; refusing to replace it." >&2; exit 1; }
if [[ -e "$dest" ]]; then
  archive="$dest-before-$(date +%Y%m%d-%H%M%S)"
  [[ ! -e "$archive" ]] || { echo "$archive already exists; refusing to overwrite it." >&2; exit 1; }
  mv "$dest" "$archive"
  echo "Previous server archived at $archive"
fi
(set -o noclobber; cat "$built" > "$dest")
chmod 755 "$dest"
echo "Proof: installed taskapp-mcp SHA-256:"
shasum -a 256 "$dest"
echo "Register it with Claude Code (it reads the app's own database):"
echo "  claude mcp add --scope user cairn -- $dest"
