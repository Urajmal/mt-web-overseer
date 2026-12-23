#!/bin/bash
# Signs the package in dist/ and, with --publish, puts it on GitHub as a new release.
# Servers then offer it on the page "About and updates". Run it on the PC that has the release key.
#
#   bash packaging/release.sh --notes     print the release text and the files, sign nothing, send nothing
#   bash packaging/release.sh             only sign and check, send nothing
#   bash packaging/release.sh --publish   also make the release on GitHub (needs gh, logged in)
#
# The key is in ../mt-web-release-key/release-key.pem, or where MT_WEB_RELEASE_KEY says. Never put it into this folder.
set -euo pipefail
cd "$(dirname "$0")/.."
stop() { printf 'Stopped: %s\n' "$*" >&2; exit 1; }

repo=Urajmal/mt-web-overseer
key=${MT_WEB_RELEASE_KEY:-../mt-web-release-key/release-key.pem}
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
deb=dist/mt-web_$version-1_amd64.deb
# Everything that goes into the release besides the signature. The page itself only picks the .deb and the .sig.
files="$deb dist/SHA256SUMS dist/MikroTik-Web-Overseer-Manual.pdf dist/MikroTik-Web-Overseer.nfo dist/LICENSE dist/THIRD-PARTY-LICENSES.txt"

# The text of this version in the changelog becomes the text of the release, with a footer.
entry=$(sed -n "/^mt-web ($version-/,/^ -- /p" packaging/debian/changelog | sed '1d;$d' | sed 's/^  //')
[ -n "$entry" ] || stop "packaging/debian/changelog has no entry for $version"
notes="$entry

---

**Install on Ubuntu Server 22.04, 24.04, 26.04 or 26.10 (amd64):** download \`mt-web_$version-1_amd64.deb\` and \`SHA256SUMS\`, then

\`\`\`
sha256sum -c --ignore-missing SHA256SUMS
sudo apt install ./mt-web_$version-1_amd64.deb
sudo -u mt-web mt-web set-login
sudo systemctl restart mt-web
\`\`\`

A server with 0.5.1 or newer finds this version under **About and updates > Check for updates**.

- Manual: \`MikroTik-Web-Overseer-Manual.pdf\` (install, first steps and users, updates, Let's Encrypt, backup, troubleshooting)
- What changed before: [CHANGELOG.md](https://github.com/$repo/blob/v$version/CHANGELOG.md)
- Made by [Urajmal](https://github.com/Urajmal). MIT License ([LICENSE](https://github.com/$repo/blob/v$version/LICENSE)); the licenses of the bundled Rust crates are in \`THIRD-PARTY-LICENSES.txt\`."
# The page shows at most 5000 characters of it.
[ ${#notes} -lt 5000 ] || stop "The release text has ${#notes} characters. The page shows only 5000"

if [ "${1:-}" = --notes ]; then
  printf 'Release v%s on %s\nTitle: v%s\n\n%s\n\n%s characters. Files:\n' "$version" "$repo" "$version" "$notes" "${#notes}"
  for f in $files "$deb.sig"; do
    if [ -f "$f" ]; then echo "  $f"; else echo "  $f   (not there yet)"; fi
  done
  exit 0
fi

for f in $files; do
  [ -f "$f" ] || stop "$f is missing. Make it with packaging/build-deb.sh, the PDF with packaging/make-manual.sh"
done
[ -f "$key" ] || stop "The release key $key is missing"
(cd dist && sha256sum -c SHA256SUMS)
for f in $files; do
  [ "$f" = dist/SHA256SUMS ] || grep -q " $(basename "$f")\$" dist/SHA256SUMS || stop "SHA256SUMS does not cover $f. Run packaging/build-deb.sh after packaging/make-manual.sh"
done

public=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | base64)
grep -q "\"$public\"" src/release.rs || stop "This key does not belong to the one in src/release.rs, so servers would refuse the package"
openssl pkeyutl -sign -rawin -inkey "$key" -in "$deb" -out "$deb.sig"
openssl pkeyutl -verify -rawin -inkey "$key" -in "$deb" -sigfile "$deb.sig"
echo "Signed: $deb.sig"
[ "${1:-}" = --publish ] || exit 0

[ -z "$(git status --porcelain)" ] || stop "There are changes that are not committed"
gh repo view "$repo" > /dev/null || stop "$repo does not exist on GitHub"
commit=$(git rev-parse HEAD)
gh api "repos/$repo/commits/$commit" > /dev/null 2>&1 || stop "This version of the source is not on GitHub yet. Push it first"
# shellcheck disable=SC2086
gh release create "v$version" $files "$deb.sig" --repo "$repo" --target "$commit" --title "v$version" --notes "$notes"
