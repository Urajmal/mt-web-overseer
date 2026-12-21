#!/bin/bash
# The commands an administrator runs with sudo must never change anything outside the data folder, even when the
# service user has put links there. Needs real root, works only in a temporary folder, and removes it at the end.
#
#   sudo bash tests/owner-check.sh PATH-TO-A-LINUX-BUILD-OF-MT-WEB
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run this as root" >&2; exit 1; }
T=$(mktemp -d /tmp/mt-web-owner.XXXXXX)
trap 'rm -rf "$T"' EXIT
chmod 755 "$T"
install -m 755 "${1:?Give the path of a Linux build of mt-web}" "$T/mt-web"
bad() { echo "FAIL $*"; cat "$T/log"; exit 1; }
as_service() { setpriv --reuid=65534 --regid=65534 --clear-groups "$@"; }
run() { "$T/mt-web" "$@" --config "$T/conf" > "$T/log" 2>&1; }
untouched() {
  [ "$(stat -c '%u %a' "$T/victim" "$T/victim/file" | tr '\n' ' ')" = "0 755 0 644 " ] && [ "$(ls "$T/victim")" = file ] && [ "$(cat "$T/victim/file")" = root-only ]
}
mkdir "$T/data" "$T/victim" "$T/mine"
chmod 700 "$T/mine" "$T/data"
echo root-only > "$T/victim/file"
chmod 644 "$T/victim/file"
chown 65534:65534 "$T/data"
printf '# notes\nMT_WEB_DATA=%s\n' "$T/data" > "$T/conf"
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$T/mine/k.pem" -out "$T/mine/c.pem" -days 2 -subj /CN=test 2> /dev/null

as_service ln -s "$T/victim" "$T/data/tls"
before=$(cat "$T/conf")
! run use-cert "$T/mine/c.pem" "$T/mine/k.pem" || bad "use-cert followed a link"
untouched || bad "use-cert changed the folder behind the link"
[ "$(cat "$T/conf")" = "$before" ] || bad "the settings were changed"
! run new-cert || bad "new-cert followed a link"
untouched || bad "new-cert changed the folder behind the link"
echo "ok   a linked tls folder is refused and nothing behind it changes"

as_service rm "$T/data/tls"
as_service ln -s "$T/victim/file" "$T/data/auth.json.tmp"
printf 'me\nowner-check-password\n' | run set-login --stdin || bad "set-login"
untouched || bad "set-login changed the file behind the link"
echo "ok   set-login replaces a linked file instead of following it"

run use-cert "$T/mine/c.pem" "$T/mine/k.pem" || bad "use-cert with a key that only root can read"
run new-cert || bad "new-cert"
grep -q '^# notes' "$T/conf" && grep -q '^MT_WEB_KEY=' "$T/conf" && [ "$(stat -c %u "$T/conf")" = 0 ] || bad "settings file"
[ -z "$(find "$T/data" ! -uid 65534)" ] || bad "files that do not belong to the service user"
[ -z "$(find "$T/data" -type f ! -perm 600)" ] || bad "files that others can read"
as_service cat "$T/data/tls/own-key.pem" "$T/data/auth.json" > /dev/null || bad "the service cannot read its files"
echo "ok   new files belong to the service user, mode 0600"
