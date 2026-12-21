#!/bin/bash
# Checks docs/UNINSTALL-UBUNTU.md against the package scripts and install.sh, without running anything from it.
# Runs in Git Bash on Windows, in WSL and on Linux. Exit code 0 when every check says ok.
#
#   bash tests/uninstall-doc-check.sh
set -uo pipefail
cd "$(dirname "$0")/.."
manual=docs/UNINSTALL-UBUNTU.md
failed=0
ok() { echo "ok   $*"; }
fail() { echo "FAIL $*"; failed=1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

[ -f "$manual" ] || { echo "FAIL $manual is missing"; exit 1; }
tr -d '\r' < "$manual" > "$work/manual"

# Split the manual into its grey boxes. A box right after a line with "You should see" is output, the others are commands.
awk -v dir="$work" '
  /^```/ {
    if (inside) { inside = 0; close(file); next }
    inside = 1; n++
    kind = (last ~ /You should see/) ? "out" : "cmd"
    file = sprintf("%s/%02d.%s", dir, n, kind); printf "" > file; next
  }
  inside { print > file; next }
  NF { last = $0 }
' "$work/manual"
cmds=$(ls "$work"/*.cmd 2> /dev/null | wc -l)
outs=$(ls "$work"/*.out 2> /dev/null | wc -l)
[ "$cmds" -ge 20 ] && [ "$outs" -ge 3 ] || fail "found only $cmds command boxes and $outs output boxes"

# 1. Every command box is valid shell (RouterOS lines like /user remove [find ...] are valid words too).
bad=
for f in "$work"/*.cmd; do bash -n "$f" 2> "$work/err" || bad="$bad $(basename "$f") ($(head -1 "$work/err"))"; done
[ -z "$bad" ] && ok "all $cmds command boxes parse as shell" || fail "command boxes with a syntax error:$bad"

# 2. The output the manual quotes is really printed by the package or install.sh.
DATA=/var/lib/mt-web SETTINGS=/etc/mt-web.conf
sed -e "s|\$DATA|$DATA|g" -e "s|\$SETTINGS|$SETTINGS|g" packaging/debian/postrm install.sh > "$work/sources"
bad=
for f in "$work"/*.out; do
  while IFS= read -r line; do
    [ -n "${line// /}" ] || continue
    grep -qxF -- "$line" "$work/sources" || bad="$bad
     $line"
  done < "$f"
done
[ -z "$bad" ] && ok "every quoted output line occurs in postrm or install.sh" || fail "quoted lines that the scripts do not print:$bad"

# 3. Every place the package, the scripts and install.sh write to is named in the manual.
paths="/usr/bin/mt-web /usr/lib/systemd/system/mt-web /usr/share/doc/mt-web /etc/mt-web.conf /var/lib/mt-web /var/lib/mt-web-update /var/lib/mt-web-os
  /var/backups/mt-web-install-sh /usr/local/bin/mt-web /usr/local/bin/mt-web.old /etc/systemd/system/mt-web.service
  /etc/mt-web"  # /etc/mt-web: the example place for your own certificate in the settings file
# The paths named in the scripts must all be in the list above, so a new one is not forgotten here.
for p in $(grep -ohE '/(etc|var|usr)/[A-Za-z0-9/._-]*mt-web[A-Za-z0-9._-]*' packaging/debian/preinst packaging/debian/postinst packaging/debian/postrm install.sh mt-web.service mt-web-update.service mt-web-os.service | sort -u); do
  case $p in
    */multi-user.target.wants/*) ;; # systemctl enable and disable, and purge
    /usr/share/doc/mt-web/*) ;;     # inside /usr/share/doc/mt-web
    *) case " $(echo $paths) " in *" $p "* | *" ${p%.old} "*) ;; *) fail "the scripts write $p, which this check does not know" ;; esac ;;
  esac
done
bad=
for p in $paths; do grep -qF -- "$p" "$work/manual" || bad="$bad $p"; done
[ -z "$bad" ] && ok "every installed path is named" || fail "paths not named in the manual:$bad"

# 4. The block that deletes everything: marked once, and it deletes the data, the settings, the update state and the user.
begin=$(grep -c '^# BEGIN remove-everything$' "$work/manual")
end=$(grep -c '^# END remove-everything$' "$work/manual")
sed -n '/^# BEGIN remove-everything$/,/^# END remove-everything$/p' "$work/manual" > "$work/block"
need="sudo apt purge mt-web|/var/lib/mt-web |/var/lib/mt-web-update|/var/backups/mt-web-install-sh|/etc/mt-web.conf|-user mt-web|sudo userdel mt-web"
bad=
IFS='|' read -ra words <<< "$need"
for w in "${words[@]}"; do grep -qF -- "$w" "$work/block" || bad="$bad '$w'"; done
# find must come before userdel: without the user, -user mt-web cannot be found any more.
[ "$(grep -n -- '-user mt-web' "$work/block" | cut -d: -f1)" -lt "$(grep -n 'userdel' "$work/block" | cut -d: -f1)" ] 2> /dev/null || bad="$bad (find before userdel)"
[ "$begin" = 1 ] && [ "$end" = 1 ] && [ -z "$bad" ] && ok "the remove-everything block is marked once and complete" ||
  fail "remove-everything block: BEGIN $begin, END $end, missing:$bad"

# 5. The router user, ufw, the Cloudflare token and the check part are there.
bad=
for w in 'name=webpage' 'ufw delete' 'API Tokens' 'comment="MikroTik Web Overseer"' 'apt autoremove' 'libssl3t64' 'install.sh --uninstall' 'getent group mt-web'; do
  grep -qF -- "$w" "$work/manual" || bad="$bad '$w'"
done
[ -z "$bad" ] && ok "routers, firewall, token, libraries and install.sh are covered" || fail "not covered:$bad"

# 6. The manual is installed with the package, in the PDF, and linked.
bad=
grep -q 'manuals=.*docs/UNINSTALL-UBUNTU.md' packaging/build-deb.sh || bad="$bad build-deb.sh"
grep -qF '"docs/UNINSTALL-UBUNTU.md"' packaging/manual.py || bad="$bad manual.py"
grep -qF 'docs/UNINSTALL-UBUNTU.md' packaging/make-manual.sh || bad="$bad make-manual.sh"
grep -qF '(docs/UNINSTALL-UBUNTU.md)' README.md || bad="$bad README.md"
grep -qF 'UNINSTALL-UBUNTU.md' docs/INSTALL-UBUNTU.md || bad="$bad INSTALL-UBUNTU.md"
grep -qF 'UNINSTALL-UBUNTU.md' docs/UPDATE-BACKUP-REMOVE.md || bad="$bad UPDATE-BACKUP-REMOVE.md"
grep -qF 'UNINSTALL-UBUNTU.md' packaging/mt-web.8 || bad="$bad mt-web.8"
grep -qF '"UNINSTALL-UBUNTU.md"' tests/docs.rs || bad="$bad tests/docs.rs"
[ -z "$bad" ] && ok "installed by the package, in the PDF and linked" || fail "UNINSTALL-UBUNTU.md is missing in:$bad"

# 7. Deleting data is explained in one place only: UPDATE-BACKUP-REMOVE.md no longer has its own rm -r lines.
grep -qE 'rm -r[f]? /var/lib/mt-web' docs/UPDATE-BACKUP-REMOVE.md && fail "UPDATE-BACKUP-REMOVE.md still deletes the data itself" ||
  ok "the deletion commands are only in UNINSTALL-UBUNTU.md"

[ "$failed" = 0 ] && echo "All uninstall manual checks passed." || { echo "Some checks failed."; exit 1; }
