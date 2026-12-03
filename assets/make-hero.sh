#!/bin/sh
# Regenerates assets/hero.png from assets/hero.html (needs Google Chrome).
set -e
cd "$(dirname "$0")/.."
cargo run -q --release -- examples/demo.md -q
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
"$CHROME" --headless=new --hide-scrollbars --force-device-scale-factor=2 \
  --allow-file-access-from-files --window-size=1600,820 \
  --virtual-time-budget=2000 \
  --screenshot="$PWD/assets/hero.png" "file://$PWD/assets/hero.html" 2>/dev/null
echo "wrote assets/hero.png"
