#!/bin/bash
# Installs, updates, removes and purges the package with the real dpkg, in a throwaway view of this Ubuntu:
# its own /etc, /usr, /var, /run and network, all in memory. Nothing on the computer is changed.
# systemd, user accounts and changing file owners are replaced by small stand-ins, so those parts are NOT tested here.
#
#   bash packaging/test-deb.sh dist/mt-web_0.12.1-1_amd64.deb [release-key.pem]
# With the private release key, the update from the page is tested too.
set -euo pipefail
deb=$(readlink -f "${1:?Give the path of the .deb}")
here=$(dirname "$(readlink -f "$0")")
key=${2:+$(readlink -f "$2")}
if [ "${INSIDE:-}" != 1 ]; then INSIDE=1 exec unshare -rmn --propagation private bash "$0" "$deb" $key; fi

if [ -n "$key" ]; then exec 9< "$key"; fi
mount -t tmpfs t /tmp
if [ -n "$key" ]; then cat <&9 > /tmp/release-key.pem; exec 9<&-; fi
mkdir -p /tmp/stand /tmp/run
# Each folder that dpkg and the scripts write to is replaced by a copy in memory. (An overlay does not work here:
# files of the real root cannot be changed from inside this view, and /usr has mounts below /usr/lib/wsl.)
n=0
for d in /etc /usr/bin /usr/lib/systemd/system; do
  n=$((n + 1))
  mkdir -p /tmp/c$n
  cp -a --no-preserve=ownership "$d/." /tmp/c$n/ 2> /dev/null || true
  mount --bind /tmp/c$n "$d"
done
# Empty folders, except the dpkg database.
mkdir -p /tmp/dpkg
cp -a --no-preserve=ownership /var/lib/dpkg/. /tmp/dpkg/ 2> /dev/null || true
for d in /var /usr/share/doc /usr/share/man /usr/local/bin; do mount -t tmpfs e "$d"; done
mkdir -p /var/lib/dpkg /var/log /var/backups /var/cache /var/tmp
cp -a /tmp/dpkg/. /var/lib/dpkg/
mount -t tmpfs r /run
mkdir -p /run/systemd/system /run/lock
ip link set lo up
ip link add lan0 type dummy && ip addr add 192.0.2.10/24 dev lan0 && ip link set lan0 up
export PATH="/tmp/stand:/usr/sbin:/usr/bin:/sbin:/bin" CALLS=/tmp/calls

stand() { printf '#!/bin/bash\necho "%s $*" >> $CALLS\n' "$1" > "/tmp/stand/$1"; cat >> "/tmp/stand/$1"; chmod +x "/tmp/stand/$1"; }
stand journalctl <<< 'echo "(journal of mt-web: stand-in)"'
stand useradd <<< 'touch /tmp/user'
stand userdel <<< 'rm -f /tmp/user'
stand id <<< '[ "$1" != mt-web ] || { [ -f /tmp/user ]; exit; }; exec /usr/bin/id "$@"'
stand chown <<< ''
stand runuser <<< 'while [ "$1" != -- ]; do shift; done; shift; exec "$@"'
stand install <<'END'
args=(); while [ $# -gt 0 ]; do case $1 in -o | -g) shift ;; *) args+=("$1") ;; esac; shift; done
exec /usr/bin/install "${args[@]}"
END
# Like systemd: a service file in /etc wins over the one in /usr/lib.
stand systemctl <<'END'
# The parts that watch for updates and OS Update commands are only switched on and off here. The test starts the helpers itself.
case "$*" in
  *mt-web-update.path* | *mt-web-os.path*)
    unit=mt-web-update.path; case "$*" in *mt-web-os.path*) unit=mt-web-os.path ;; esac
    path=/etc/systemd/system/multi-user.target.wants/$unit
    case $1 in
      enable) mkdir -p "${path%/*}"; ln -sf /usr/lib/systemd/system/$unit $path; exit ;;
      is-enabled) [ -e $path ]; exit ;;
      restart) exit ;;
      disable) rm -f $path ;;
    esac ;;
esac
wants=/etc/systemd/system/multi-user.target.wants/mt-web.service
unit() { for d in /etc/systemd/system /usr/lib/systemd/system; do [ ! -f $d/mt-web.service ] || { echo $d/mt-web.service; return; }; done; }
active() { [ -f /tmp/pid ] && kill -0 "$(cat /tmp/pid)" 2> /dev/null; }
end() { [ ! -f /tmp/pid ] || { kill "$(cat /tmp/pid)" 2> /dev/null; sleep 0.3; rm -f /tmp/pid; }; }
begin() {
  [ -n "$(unit)" ] || { echo "Unit mt-web.service not found." >&2; exit 5; }
  $(sed -n 's/^ExecStart=//p' "$(unit)") > /tmp/out 2>&1 < /dev/null &
  echo $! > /tmp/pid
}
case $1 in
  daemon-reload) ;;
  stop) end ;;
  start) active || begin ;;
  restart) end; begin ;;
  is-active) active ;;
  enable) mkdir -p "${wants%/*}"; ln -sf "$(unit)" $wants; echo "Created symlink $wants → $(unit)." ;;
  disable) [ "$2" != --now ] || end; rm -f $wants ;;
  is-enabled) [ -e $wants ] ;;
  *) echo "systemctl stand-in: $* is not known" >&2; exit 1 ;;
esac
END

log=/tmp/log
bad() { echo "FAIL $*"; echo "--- output"; cat $log; echo "--- program"; cat /tmp/out 2> /dev/null; exit 1; }
answers() { curl -skf -o /dev/null "https://$1/"; }
data=/var/lib/mt-web
status() { dpkg-query -W -f='${db:Status-Abbrev}${Version}' mt-web 2> /dev/null || true; }
hash() { cat $data/secret.key $data/auth.json $data/tls/cert.pem /etc/mt-web.conf | sha256sum; }

# ---- the package itself ----

dpkg-deb --contents "$deb" | awk '{ print $2, $6 }' | sed 's|^root/root \./|ok |; t; s|^|BAD |' > /tmp/contents
! grep -q '^BAD' /tmp/contents || { cat /tmp/contents; echo "FAIL not every file belongs to root"; exit 1; }
cut -d' ' -f2 /tmp/contents | grep -v -e '/$' -e '^$' | LC_ALL=C sort > /tmp/files
cat > /tmp/expected <<'EOF'
usr/bin/mt-web
usr/lib/systemd/system/mt-web-os.path
usr/lib/systemd/system/mt-web-os.service
usr/lib/systemd/system/mt-web-update.path
usr/lib/systemd/system/mt-web-update.service
usr/lib/systemd/system/mt-web.service
usr/share/doc/mt-web/CHANGELOG.md
usr/share/doc/mt-web/FEATURES.md
usr/share/doc/mt-web/FIRST-STEPS.md
usr/share/doc/mt-web/INSTALL-UBUNTU.md
usr/share/doc/mt-web/LETS-ENCRYPT.md
usr/share/doc/mt-web/MikroTik-Web-Overseer.nfo
usr/share/doc/mt-web/README.md
usr/share/doc/mt-web/THIRD-PARTY-LICENSES.txt
usr/share/doc/mt-web/TROUBLESHOOTING.md
usr/share/doc/mt-web/UNINSTALL-UBUNTU.md
usr/share/doc/mt-web/UPDATE-BACKUP-REMOVE.md
usr/share/doc/mt-web/USERS-AND-UPDATES.md
usr/share/doc/mt-web/changelog.Debian.gz
usr/share/doc/mt-web/copyright
usr/share/man/man8/mt-web.8.gz
EOF
# Packages built before UNINSTALL-UBUNTU.md existed lack it. Everything else is still tested with them.
if ! grep -qx usr/share/doc/mt-web/UNINSTALL-UBUNTU.md /tmp/files; then
  echo "--   this package was built before UNINSTALL-UBUNTU.md: rebuild it to ship the manual"
  sed -i '/UNINSTALL-UBUNTU.md/d' /tmp/expected
fi
diff /tmp/expected /tmp/files || { echo "FAIL the package holds other files than expected"; exit 1; }
dpkg-deb --field "$deb" Depends | grep -qx 'libc6 (>= 2.3[0-5]), libgcc-s1, libssl3 (>= 3.0.2) | libssl3t64' || { dpkg-deb --field "$deb" Depends; echo "FAIL Depends"; exit 1; }
mkdir -p /tmp/ctrl && dpkg-deb --control "$deb" /tmp/ctrl
for s in preinst postinst prerm postrm; do bash -n /tmp/ctrl/$s || { echo "FAIL $s syntax"; exit 1; }; done
echo "ok   package: files, owners, Depends and scripts"

# ---- fresh install ----

dpkg -i "$deb" > $log 2>&1 || bad "fresh install"
[ "$(status | cut -c1-2)" = ii ] || bad "not installed: $(status)"
grep -q '^ExecStart=/usr/bin/mt-web --config /etc/mt-web.conf' /usr/lib/systemd/system/mt-web.service || bad "service file"
grep -q '^AmbientCapabilities=CAP_NET_BIND_SERVICE$' /usr/lib/systemd/system/mt-web.service || bad "right to open port 80"
[ -L /etc/systemd/system/multi-user.target.wants/mt-web.service ] || bad "service not enabled"
[ -L /etc/systemd/system/multi-user.target.wants/mt-web-update.path ] || bad "update watcher not enabled"
[ -L /etc/systemd/system/multi-user.target.wants/mt-web-os.path ] || bad "OS Update watcher not enabled"
[ -f /tmp/user ] && grep -q '^useradd --system --user-group --home-dir /var/lib/mt-web --no-create-home --shell /usr/sbin/nologin mt-web' $CALLS || bad "service user"
[ "$(stat -c %a $data)" = 700 ] && [ "$(stat -c %a /etc/mt-web.conf)" = 644 ] || bad "permissions"
grep -q '^MT_WEB_DATA=/var/lib/mt-web' /etc/mt-web.conf || bad "settings file"
answers 127.0.0.1:8480 || bad "the page does not answer on the server itself"
! answers 192.0.2.10:8480 || bad "without a login the page must not answer from the LAN"
grep -q "Address:     https://192.0.2.10:8480" $log && grep -Eq '^Fingerprint: [0-9a-f]{64}$' $log || bad "address and fingerprint"
[ "$(sed -n 's/^Fingerprint: //p' $log)" = "$(/usr/bin/mt-web fingerprint)" ] || bad "fingerprint differs from mt-web fingerprint"
grep -q "No login yet" $log && grep -q 'sudo -u mt-web mt-web set-login' $log || bad "login step"
grep -q 'sudo ufw allow from 192.0.2.0/24 to any port 8480 proto tcp' $log || bad "ufw command"
! grep -q '^ufw' $CALLS || bad "the firewall was touched"
/usr/bin/mt-web --help | grep -q '^Usage: mt-web' || bad "mt-web --help"
man -l /usr/share/man/man8/mt-web.8.gz > /dev/null 2>&1 || zcat /usr/share/man/man8/mt-web.8.gz | grep -q '^.TH MT-WEB' || bad "man page"
cp $log /tmp/fresh.log
echo "ok   fresh install"

printf 'admin\ntest-deb-password-123\n' | runuser -u mt-web -- mt-web set-login --stdin > $log 2>&1 || bad "set-login"
systemctl restart mt-web
sleep 1
answers 192.0.2.10:8480 || bad "with a login the page must answer from the LAN"
echo "ok   login set, the page answers from the LAN"

# ---- reinstall keeps the settings ----

sed -i 's/^MT_WEB_PORT=8480/MT_WEB_PORT=9000/' /etc/mt-web.conf
systemctl restart mt-web
before=$(hash)
rm -f $CALLS
dpkg -i "$deb" > $log 2>&1 || bad "reinstall"
[ "$(hash)" = "$before" ] || bad "settings, key, login or certificate changed"
sleep 1
answers 192.0.2.10:9000 || bad "the page does not answer on the changed port"
! grep -q "No login yet" $log || bad "asks for a login that exists"
! grep -q '^useradd' $CALLS || bad "user created twice"
grep -q "https://192.0.2.10:9000" $log || bad "address with the changed port"
cp $log /tmp/reinstall.log

# A port chosen in the web page is used and shown, until the settings file changes.
echo '{"mode": "plain", "port": 9050, "settings-port": 9000}' > $data/site.json
chown mt-web:mt-web $data/site.json
dpkg -i "$deb" > $log 2>&1 || bad "reinstall with a chosen port"
sleep 1
answers 192.0.2.10:9050 && grep -q "https://192.0.2.10:9050" $log || bad "the port chosen in the page"
rm $data/site.json
systemctl restart mt-web
sleep 1
echo "ok   reinstall keeps settings, login and certificate"

# ---- update refused while routers are being updated ----

pid=$(cat /tmp/pid)
printf '{\n  "active": true\n}' > $data/queue.json
! dpkg -i "$deb" > $log 2>&1 || bad "an update during a router update must fail"
grep -q "Routers are being updated right now" $log || bad "message for the refused update"
[ "$(cat /tmp/pid)" = "$pid" ] && answers 192.0.2.10:9000 || bad "the running program was disturbed"
[ "$(status | cut -c1-2)" = ii ] || bad "package state after the refused update: $(status)"
rm $data/queue.json
cp $log /tmp/refused.log
echo "ok   update refused during a router update, the running program untouched"

# ---- an update that does not start, and going back ----

mkdir -p /tmp/broken && dpkg-deb -R "$deb" /tmp/broken
printf '#!/bin/sh\n[ "$1" = --help ] && exit 0\necho "broken on purpose" >&2; exit 1\n' > /tmp/broken/usr/bin/mt-web
sed -i 's/^Version: .*/Version: 0.12.1-2/' /tmp/broken/DEBIAN/control
dpkg-deb --root-owner-group -Zxz -b /tmp/broken /tmp/mt-web_0.12.1-2_amd64.deb > /dev/null
dpkg -i /tmp/mt-web_0.12.1-2_amd64.deb > $log 2>&1 || bad "a broken update still installs"
grep -q "THE SERVICE DOES NOT START" $log && grep -q "sudo apt install --allow-downgrades ./mt-web_$(dpkg-deb --field "$deb" Version)_amd64.deb" $log || bad "hint for a broken update"
[ "$(hash)" = "$before" ] || bad "a broken update changed the data"
cp $log /tmp/broken.log
dpkg -i "$deb" > $log 2>&1 || bad "going back"
sleep 1
answers 192.0.2.10:9000 && [ "$(hash)" = "$before" ] || bad "after going back"
echo "ok   broken update: data kept, hint shown, going back works"

# ---- the update that the page asks for ----

if [ -n "$key" ]; then
  # apt itself cannot work in this view, so dpkg takes its place. systemd makes the folder of the helper.
  stand apt-get <<< 'exec dpkg -i "${@: -1}"'
  mkdir -p /var/lib/mt-web-update
  result=/var/lib/mt-web-update/result.json
  ask() { cp "$1" $data/update.deb; cp "$2" $data/update.sig; echo "$3" > $data/update.ready; }
  sign() { openssl pkeyutl -sign -rawin -inkey /tmp/release-key.pem -in "$1" -out "$1.sig"; }
  rm -rf /tmp/next && dpkg-deb -R "$deb" /tmp/next
  sed -i 's/^Version: .*/Version: 0.12.1-3/' /tmp/next/DEBIAN/control
  dpkg-deb --root-owner-group -Zxz -b /tmp/next /tmp/next.deb > /dev/null
  cp "$deb" /tmp/same.deb
  sign /tmp/next.deb; sign /tmp/same.deb
  installed=$(status)

  ask /tmp/next.deb /tmp/same.deb.sig u1
  ! mt-web install-update > $log 2>&1 || bad "a package with a wrong signature was accepted"
  grep -q '"id":"u1","state":"failed"' $result && grep -q "not signed" $result || bad "result of the wrong signature: $(cat $result)"
  ask /tmp/same.deb /tmp/same.deb.sig u2
  ! mt-web install-update > $log 2>&1 || bad "the same version was accepted"
  grep -q "not newer" $result || bad "result of the same version: $(cat $result)"
  ask /tmp/next.deb /tmp/next.deb.sig u3
  ln -sf /etc/hostname $data/update.deb
  ! mt-web install-update > $log 2>&1 || bad "a link was accepted as a package"
  [ "$(status)" = "$installed" ] || bad "a refused update changed something"

  ask /tmp/next.deb /tmp/next.deb.sig u4
  mt-web install-update > $log 2>&1 || bad "the update from the page"
  grep -q '"id":"u4","state":"ok"' $result && [ "$(stat -c %a $result)" = 644 ] || bad "result: $(cat $result)"
  [ "$(status)" = "ii 0.12.1-3" ] || bad "version after the update: $(status)"
  [ ! -e $data/update.ready ] && [ ! -e $data/update.deb ] && [ ! -e /var/lib/mt-web-update/mt-web.deb ] || bad "files left after the update"
  sleep 1
  answers 192.0.2.10:9000 && [ "$(hash)" = "$before" ] || bad "after the update from the page"
  mt-web install-update > $log 2>&1 && grep -q "No update was requested" $log && grep -q '"u4"' $result || bad "without a request nothing may happen"
  dpkg -i "$deb" > $log 2>&1 || bad "going back after the update from the page"
  sleep 1
  echo "ok   update from the page: only signed and newer packages"
else
  echo "--   update from the page NOT tested: no release key given"
fi

# ---- OS Update from the page: the helper runs only the named command, and the page reads its output ----

# apt and do-release-upgrade cannot work in this view: stand-ins that print what they were given.
stand apt-get <<< 'echo "Hit:1 http://archive.ubuntu.com/ubuntu stand-in InRelease"; echo "apt-get was given: $*"'
stand do-release-upgrade <<< 'echo "No new release found."; exit 1'
os=/var/lib/mt-web-os
osask() { echo "$1" > $data/os.request; mt-web os-command > $log 2>&1; }
osask '{"id":"o1","command":"update"}' || bad "OS Update: apt update"
grep -q '"id":"o1"' $os/state.json && grep -q '"state":"ok"' $os/state.json && grep -q '"exit":0' $os/state.json || bad "OS Update state: $(cat $os/state.json)"
grep -qx '$ sudo apt update' $os/output.txt && grep -qx 'apt-get was given: update' $os/output.txt && grep -q 'ended with exit code 0' $os/output.txt || bad "OS Update output: $(cat $os/output.txt)"
[ "$(stat -c %a $os/output.txt)" = 644 ] && [ ! -e $data/os.request ] || bad "OS Update: output not readable, or the request was left"
osask '{"id":"o2","command":"upgrade"}' || bad "OS Update: apt upgrade"
grep -q 'apt-get was given: -o Dpkg::Options::=--force-confdef -o Dpkg::Options::=--force-confold -y upgrade' $os/output.txt || bad "OS Update upgrade: $(cat $os/output.txt)"
osask '{"id":"o3","command":"release-check"}' || bad "OS Update: release check"
grep -q '"state":"failed"' $os/state.json && grep -q '"exit":1' $os/state.json && grep -q 'No new release found' $os/output.txt || bad "OS Update failed command: $(cat $os/state.json)"
! osask '{"id":"o4","command":"sh -c id"}' && [ ! -e $data/os.request ] && grep -q '"id":"o3"' $os/state.json || bad "OS Update ran an unknown command"
mt-web os-command > $log 2>&1 && grep -q "No command was requested" $log || bad "OS Update without a request"
echo "ok   OS Update from the page: only the fixed commands, output for the page"

# ---- backup and restore, with the commands of docs/UPDATE-BACKUP-REMOVE.md (/root cannot be written here) ----

backup=/var/tmp/mt-web-backup.tar.gz
sh -c "umask 077; tar -czf $backup -C / var/lib/mt-web etc/mt-web.conf" || bad "backup"
[ "$(stat -c %a $backup)" = 600 ] || bad "the backup can be read by others"
systemctl stop mt-web
rm -r $data /etc/mt-web.conf
tar -xzf $backup -C / || bad "restore"
chown -R mt-web:mt-web $data
systemctl start mt-web
sleep 1
answers 192.0.2.10:9000 && [ "$(hash)" = "$before" ] || bad "after the restore"
grep -q '^chown -R mt-web:mt-web /var/lib/mt-web' $CALLS || bad "chown after restore"
echo "ok   backup and restore"

# ---- remove ----

dpkg -r mt-web > $log 2>&1 || bad "remove"
[ ! -e /usr/bin/mt-web ] && [ ! -e /usr/lib/systemd/system/mt-web.service ] || bad "program left after remove"
[ ! -e /etc/systemd/system/multi-user.target.wants/mt-web.service ] || bad "still enabled after remove"
[ ! -e /etc/systemd/system/multi-user.target.wants/mt-web-update.path ] && [ ! -e /etc/systemd/system/multi-user.target.wants/mt-web-os.path ] || bad "update or OS watcher still enabled after remove"
! answers 192.0.2.10:9000 || bad "still running after remove"
[ "$(hash)" = "$before" ] || bad "remove must keep settings and data"
[ "$(status | cut -c1-2)" = rc ] || bad "state after remove, UNINSTALL-UBUNTU.md says rc: $(status)"
cp $log /tmp/remove.log
echo "ok   remove keeps settings and data"
echo "ok   remove leaves state rc"

# ---- purge ----

dpkg -P mt-web > $log 2>&1 || bad "purge"
[ ! -e /etc/mt-web.conf ] && [ ! -e /var/lib/mt-web-update ] && [ ! -e /var/lib/mt-web-os ] || bad "purge keeps the settings"
[ -f $data/secret.key ] && [ -f $data/auth.json ] && [ -f $data/tls/cert.pem ] || bad "purge deleted the data"
[ -f /tmp/user ] && ! grep -q '^userdel' $CALLS || bad "purge deleted the user"
grep -q 'sudo rm -r /var/lib/mt-web' $log && grep -q 'sudo userdel mt-web' $log || bad "purge message"
case "$(status | cut -c1-2)" in "" | un | pn) ;; *) bad "state after purge: $(status)" ;; esac
cp $log /tmp/purge.log
echo "ok   purge deletes the settings, keeps data and user"

# ---- switch from install.sh ----
# The state install.sh leaves: program in /usr/local/bin, service file in /etc, settings, data and user.

dpkg-deb --fsys-tarfile "$deb" | tar -x -O ./usr/bin/mt-web > /usr/local/bin/mt-web
chmod 0755 /usr/local/bin/mt-web
cp "$here/../mt-web.service" /etc/systemd/system/mt-web.service
cat > /etc/mt-web.conf <<'EOF'
MT_WEB_PORT=9100
MT_WEB_LISTEN=0.0.0.0
MT_WEB_DATA=/var/lib/mt-web
EOF
systemctl enable mt-web > /dev/null
systemctl restart mt-web
sleep 1
answers 192.0.2.10:9100 || bad "the install.sh setup does not run"
before=$(hash)
dpkg -i "$deb" > $log 2>&1 || bad "switch from install.sh"
keep=/var/backups/mt-web-install-sh
[ -f $keep/mt-web ] && [ -f $keep/mt-web.service ] || bad "old program and service file not kept"
[ ! -e /usr/local/bin/mt-web ] && [ ! -e /etc/systemd/system/mt-web.service ] || bad "old program or service file left in place"
[ "$(stat -c %a $keep)" = 700 ] || bad "permissions of $keep"
sleep 1
answers 192.0.2.10:9100 && [ "$(hash)" = "$before" ] || bad "settings, data and login after the switch"
[ "$(readlink /proc/"$(cat /tmp/pid)"/exe)" = /usr/bin/mt-web ] || bad "the old program still runs"
grep -q "found a setup made by install.sh" $log || bad "switch message"
! grep -q "No login yet" $log || bad "the login was lost"
cp $log /tmp/switch.log
echo "ok   switch from install.sh keeps settings, data and login"

# ---- the block of docs/UNINSTALL-UBUNTU.md that deletes everything, exactly as written there ----
# Run on the setup just switched from install.sh, so /var/backups/mt-web-install-sh exists too.
# The user mt-web is a stand-in, so find looks for leftovers by name instead of by owner.

manual=$here/../docs/UNINSTALL-UBUNTU.md
tr -d '\r' < "$manual" | sed -n '/^# BEGIN remove-everything$/,/^# END remove-everything$/p' > /tmp/block
[ -s /tmp/block ] || bad "no remove-everything block in $manual"
# The backup made above stands for the ones in /root, which belong to root and are Part 7 of the manual.
rm -f $backup
mkdir -p /var/lib/mt-web-update /var/lib/mt-web-os && echo '{}' > /var/lib/mt-web-update/result.json && echo '{}' > /var/lib/mt-web-os/state.json
stand sudo <<< 'exec "$@"'
# apt itself cannot work in this view, so dpkg takes its place.
stand apt <<< '[ "$1" = purge ] || { echo "apt stand-in: $* is not known" >&2; exit 1; }; shift; exec dpkg -P "$@"'
stand find <<< 'case "$*" in *"-user mt-web"*) /usr/bin/find /etc /usr /var /usr/local/bin -name "*mt-web*" 2> /dev/null | tee /tmp/found ;; *) exec /usr/bin/find "$@" ;; esac'
rm -f $CALLS
bash -e /tmp/block > $log 2>&1 || bad "the remove-everything block of the manual stopped"
grep -q '^find .*-user mt-web' $CALLS && grep -qx 'userdel mt-web' $CALLS || bad "the block did not run find and userdel"
[ ! -s /tmp/found ] || bad "find shows leftovers: $(cat /tmp/found)"
for p in /var/lib/mt-web /var/lib/mt-web-update /var/lib/mt-web-os /var/backups/mt-web-install-sh /etc/mt-web.conf /usr/bin/mt-web /usr/share/doc/mt-web \
  /usr/lib/systemd/system/mt-web.service /etc/systemd/system/multi-user.target.wants/mt-web.service /etc/systemd/system/multi-user.target.wants/mt-web-update.path /etc/systemd/system/multi-user.target.wants/mt-web-os.path; do
  [ ! -e $p ] || bad "$p is left after the remove-everything block"
done
[ ! -f /tmp/user ] || bad "the user mt-web is left"
case "$(status | cut -c1-2)" in "" | un | pn) ;; *) bad "state after the remove-everything block: $(status)" ;; esac
! answers 192.0.2.10:9100 || bad "still running after the remove-everything block"
grep -q 'mt-web: the settings file /etc/mt-web.conf was deleted.' $log || bad "purge message in the block"
cp $log /tmp/everything.log
echo "ok   the manual's remove-everything block leaves nothing"

systemctl stop mt-web
mkdir -p "$here/../.cache/test-deb"
cp /tmp/*.log "$here/../.cache/test-deb/" 2> /dev/null || true
echo "All package checks passed. The output of each step is in .cache/test-deb/"
