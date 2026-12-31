#!/usr/bin/env bash
# Manual smoke checklist for Windows / Linux (X11 or Wayland).
# Run after `cargo tauri build` on the target machine.
set -euo pipefail

echo "1. Launch from tray; status window shows idle after models load."
echo "2. PTT (Ctrl+Shift+Space): hold, speak, release → paste into focused editor."
echo "3. Toggle (Ctrl+Alt+Space, on macOS Ctrl+Option+Space): start/stop recording."
echo "4. Esc during recording cancels without paste (global on Win/X11; local on Wayland)."
echo "5. Settings: change shortcut, save, restart — shortcut persists."
echo "6. Paste into another app; clipboard restored after ~500ms when injection succeeds."
echo "7. Tray: toggle, cancel while recording, paste last, quit."
echo "8. CLI: second instance \`sotto --toggle\` / \`--cancel\` / \`--paste-last\`."
echo "9. Linux X11: without xclip/xsel paste reports blocked, transcript on clipboard."
echo "10. Wayland: overlay absent; status notice mentions portal or CLI toggle if needed."