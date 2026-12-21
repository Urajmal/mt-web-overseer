#!/bin/bash
# Makes dist/MikroTik-Web-Overseer-Manual.pdf from the Markdown manuals, on Windows (Git Bash) with headless Edge.
#
#   bash packaging/make-manual.sh
#
# The manuals, in this order: docs/INSTALL-UBUNTU.md docs/FIRST-STEPS.md docs/USERS-AND-UPDATES.md
# docs/LETS-ENCRYPT.md docs/UPDATE-BACKUP-REMOVE.md docs/UNINSTALL-UBUNTU.md docs/TROUBLESHOOTING.md, then LICENSE (packaging/manual.py).
# If dist/SHA256SUMS exists (made by build-deb.sh), the PDF's line in it is renewed, so release.sh finds it.
set -euo pipefail
cd "$(dirname "$0")/.."
stop() { printf 'Stopped: %s\n' "$*" >&2; exit 1; }

edge=${EDGE:-"/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"}
[ -f "$edge" ] || edge="/c/Program Files/Microsoft/Edge/Application/msedge.exe"
[ -f "$edge" ] || stop "Microsoft Edge was not found. Set EDGE to msedge.exe"
python=$(command -v python || command -v python3) || stop "Python 3 was not found"

mkdir -p target/manual dist
html=target/manual/manual.html
pdf=dist/MikroTik-Web-Overseer-Manual.pdf
"$python" -I packaging/manual.py "$html"

win() { if command -v cygpath > /dev/null; then cygpath -w "$(pwd)/$1"; else echo "$(pwd)/$1"; fi; }
url="file:///$(win "$html" | tr '\\' '/')"
rm -f "$pdf"
# A profile of its own, so an open Edge window does not take the job over.
"$edge" --headless=new --disable-gpu --no-first-run --no-pdf-header-footer --user-data-dir="$(win target/manual/edge)" \
  --print-to-pdf="$(win "$pdf")" "$url" > /dev/null 2>&1 || true
for _ in $(seq 1 30); do [ -s "$pdf" ] && break; sleep 1; done
[ -s "$pdf" ] || stop "Edge made no PDF"
echo "Made: $pdf ($(( $(wc -c < "$pdf") / 1024 )) KiB)"

if [ -f dist/SHA256SUMS ]; then
  (cd dist && { grep -v 'MikroTik-Web-Overseer-Manual.pdf$' SHA256SUMS || true; sha256sum MikroTik-Web-Overseer-Manual.pdf | sed "s| \*|  |"; } > SHA256SUMS.new && mv SHA256SUMS.new SHA256SUMS)
  echo "Renewed its line in dist/SHA256SUMS"
fi
