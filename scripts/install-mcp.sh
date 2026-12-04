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

# Claude Desktop: add a "cairn" server pointing here when there is none. An existing entry is left as it is (installers
# add, never overwrite); the config is backed up beside itself before the one write.
desktop="$HOME/Library/Application Support/Claude/claude_desktop_config.json"
if [[ -f "$desktop" ]]; then
  python3 - "$desktop" "$dest" <<'PY'
import json, shutil, sys, time
path, dest = sys.argv[1], sys.argv[2]
cfg = json.load(open(path))
servers = cfg.setdefault("mcpServers", {})
now = servers.get("cairn")
if now is None:
    shutil.copy2(path, f"{path}.before-cairn-{time.strftime('%Y%m%d-%H%M%S')}")
    servers["cairn"] = {"command": dest, "args": []}
    json.dump(cfg, open(path, "w"), indent=2)
    print("Claude Desktop: added the cairn server.")
elif now.get("command") == dest:
    print("Claude Desktop: cairn already points here.")
else:
    print(f"Claude Desktop: cairn points at {now.get('command')}, left as it is.")
PY
  echo "Quit and reopen Claude Desktop to load the new server."
fi
echo "Register it with Claude Code (it reads the app's own database):"
echo "  claude mcp add --scope user cairn -- $dest"
