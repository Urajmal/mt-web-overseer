#!/bin/bash
# Builds the Ubuntu package dist/mt-web_<version>-1_amd64.deb and copies the manuals, LICENSE, THIRD-PARTY-LICENSES.txt
# and the NFO to dist/, with SHA256SUMS for all release files.
#
#   bash packaging/build-deb.sh                 build the program with Rust 1.85, test it, then package it
#   bash packaging/build-deb.sh --binary FILE   package a Linux build that already exists
#   bash packaging/build-deb.sh --online        allow cargo to download crates (default: offline)
#
# Needs: dpkg-deb, gzip, and for building: rustc-1.85 cargo-1.85 gcc libssl-dev pkg-config.
# packaging/README.md says how to run it on Ubuntu 24.04 or in WSL.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."

binary=
offline=--offline
while [ $# -gt 0 ]; do
  case $1 in
    --binary) binary=$(readlink -f "${2:?--binary needs a file}"); shift ;;
    --online) offline= ;;
    -h | --help) sed -n '2,8s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "Unknown option $1. Try --help" >&2; exit 1 ;;
  esac
  shift
done

stop() { printf '\nStopped: %s\n' "$*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }

version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
[ -n "$version" ] || stop "No version found in Cargo.toml"
revision=1
arch=amd64
full=$version-$revision
# The manuals, in reading order. They go into the package and to dist/.
manuals="docs/INSTALL-UBUNTU.md docs/FIRST-STEPS.md docs/USERS-AND-UPDATES.md docs/LETS-ENCRYPT.md docs/UPDATE-BACKUP-REMOVE.md docs/UNINSTALL-UBUNTU.md docs/TROUBLESHOOTING.md"
# The newest glibc the program may need: Ubuntu 22.04 has 2.35.
glibc_limit=2.35

if [ -z "$binary" ]; then
  # Shown on the page "About and updates".
  MT_WEB_BUILT=$(date -u +%F)
  export MT_WEB_BUILT
  say "Building mt-web $version with Rust 1.85"
  export CARGO=/usr/bin/cargo-1.85 RUSTC=/usr/bin/rustc-1.85
  cargo-1.85 build --release --locked $offline
  say "Running the tests"
  log=$(mktemp)
  if ! cargo-1.85 test --release --locked $offline --lib --bins --tests > "$log" 2>&1; then
    tail -n 40 "$log"
    stop "The tests failed. No package was made"
  fi
  grep '^test result' "$log"
  rm -f "$log"
  binary=${CARGO_TARGET_DIR:-target}/release/mt-web
fi
[ -f "$binary" ] || stop "$binary does not exist"

say "Checking the program"
[ "$(head -c 4 "$binary" | od -An -c | tr -d ' ')" = '177ELF' ] || stop "$binary is not a Linux program"
[ "$(od -An -tx1 -j18 -N2 "$binary" | tr -d ' ')" = 3e00 ] || stop "$binary is not built for amd64 (x86-64)"
glibc=$(grep -ao 'GLIBC_2\.[0-9]\+' "$binary" | sed 's/GLIBC_//' | sort -uV | tail -1)
[ -n "$glibc" ] || stop "No glibc version found in $binary"
newest=$(printf '%s\n%s\n' "$glibc" "$glibc_limit" | sort -V | tail -1)
[ "$newest" = "$glibc_limit" ] || stop "The program needs glibc $glibc, but Ubuntu 22.04 has only $glibc_limit. Build it on Ubuntu 22.04 or 24.04 with an older glibc"
echo "   needs glibc $glibc (limit $glibc_limit)"
libs=$(grep -ao 'lib[a-z0-9_+-]*\.so\.[0-9.]*' "$binary" | sort -u | tr '\n' ' ')
echo "   links: $libs"
case " $libs " in *" libssl.so.3 "*) ;; *) stop "The program does not link libssl.so.3, so the Depends line would be wrong" ;; esac
"$binary" --help > /dev/null || stop "$binary --help does not run"

say "Checking the release files"
for f in LICENSE THIRD-PARTY-LICENSES.txt CHANGELOG.md docs/MikroTik-Web-Overseer.nfo; do [ -f "$f" ] || stop "$f is missing"; done
grep -q "  -  v$version\$" docs/MikroTik-Web-Overseer.nfo || stop "docs/MikroTik-Web-Overseer.nfo does not say v$version"
grep -q "^## $version (" CHANGELOG.md || stop "CHANGELOG.md has no $version. Run: bash packaging/changelog-md.sh"

say "Laying out the package"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root
doc=$root/usr/share/doc/mt-web
install -d "$root/DEBIAN" "$root/usr/bin" "$root/usr/lib/systemd/system" "$doc" "$root/usr/share/man/man8"
install -m 0755 "$binary" "$root/usr/bin/mt-web"
strip --strip-unneeded "$root/usr/bin/mt-web" 2> /dev/null || true
# The same service as install.sh uses, only with the program in /usr/bin.
sed 's|^ExecStart=/usr/local/bin/mt-web|ExecStart=/usr/bin/mt-web|' mt-web.service > "$root/usr/lib/systemd/system/mt-web.service"
grep -q '^ExecStart=/usr/bin/mt-web ' "$root/usr/lib/systemd/system/mt-web.service" || stop "mt-web.service has no ExecStart=/usr/local/bin/mt-web line to change"
chmod 0644 "$root/usr/lib/systemd/system/mt-web.service"
install -m 0644 mt-web-update.service mt-web-update.path mt-web-os.service mt-web-os.path "$root/usr/lib/systemd/system/"
install -m 0644 packaging/debian/copyright "$doc/copyright"
gzip -9n < packaging/debian/changelog > "$doc/changelog.Debian.gz"
for f in README.md FEATURES.md CHANGELOG.md THIRD-PARTY-LICENSES.txt docs/MikroTik-Web-Overseer.nfo $manuals; do
  [ -f "$f" ] || stop "$f is missing"
  install -m 0644 "$f" "$doc/$(basename "$f")"
done
gzip -9n < packaging/mt-web.8 > "$root/usr/share/man/man8/mt-web.8.gz"
chmod 0644 "$doc/changelog.Debian.gz" "$root/usr/share/man/man8/mt-web.8.gz"
for s in preinst postinst prerm postrm; do
  bash -n "packaging/debian/$s" || stop "packaging/debian/$s has a syntax error"
  install -m 0755 "packaging/debian/$s" "$root/DEBIAN/$s"
done

depends="libc6 (>= $glibc), libgcc-s1, libssl3 (>= 3.0.2) | libssl3t64"
size=$(du -sk --exclude=DEBIAN "$root" | cut -f1)
sed -e "s/@VERSION@/$full/" -e "s/@ARCH@/$arch/" -e "s/@DEPENDS@/$depends/" -e "s/@SIZE@/$size/" \
  packaging/debian/control.in > "$root/DEBIAN/control"
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
chmod 0644 "$root/DEBIAN/control" "$root/DEBIAN/md5sums"

say "Making the package"
mkdir -p dist
deb=dist/mt-web_${full}_${arch}.deb
dpkg-deb --root-owner-group -Zxz --build "$root" "$deb"
for f in $manuals LICENSE THIRD-PARTY-LICENSES.txt docs/MikroTik-Web-Overseer.nfo; do cp "$f" dist/; done
# The files of the GitHub release. The PDF is made on Windows (packaging/make-manual.sh); it is counted when it is there.
release="$(basename "$deb") LICENSE THIRD-PARTY-LICENSES.txt MikroTik-Web-Overseer.nfo"
[ -f dist/MikroTik-Web-Overseer-Manual.pdf ] && release="$release MikroTik-Web-Overseer-Manual.pdf"
(cd dist && sha256sum $release > SHA256SUMS)
dpkg-deb --info "$deb" | sed -n '/Package:/,$p'
echo
echo "Made: $deb"
echo "SHA-256: $(grep "$(basename "$deb")" dist/SHA256SUMS | cut -d' ' -f1)"
