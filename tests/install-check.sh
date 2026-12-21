#!/bin/bash
# Runs install.sh for real, but in a throwaway view of this Linux: its own /etc, /var, /usr/local/bin and network, all in memory.
# apt, systemd, user accounts and the build are replaced by small stand-ins, so those parts are NOT tested here.
#
#   bash tests/install-check.sh PATH-TO-A-LINUX-BUILD-OF-MT-WEB
set -euo pipefail
new=$(readlink -f "${1:?Give the path of a Linux build of mt-web}")
cd "$(dirname "$(readlink -f "$0")")/.."
if [ "${INSIDE:-}" != 1 ]; then INSIDE=1 exec unshare -rmn --propagation private bash "$0" "$new"; fi

src=$PWD
mount -t tmpfs t /tmp
mkdir -p /tmp/{etc,unit,var,bin}-{up,work} /tmp/stand /tmp/src
# Each folder that install.sh writes to, because only the top of such a layer can be written here.
for p in etc:/etc unit:/etc/systemd/system var:/var/lib bin:/usr/local/bin; do
  mount -t overlay o -o "lowerdir=${p#*:},upperdir=/tmp/${p%%:*}-up,workdir=/tmp/${p%%:*}-work" "${p#*:}"
done
ip link set lo up
ip link add lan0 type dummy && ip addr add 192.0.2.10/24 dev lan0 && ip link set lan0 up
cp -r "$src"/{Cargo.toml,Cargo.lock,mt-web.service,install.sh,src} /tmp/src/
cp "$new" /tmp/new
cd /tmp/src
export SUDO_USER=someone PATH="/tmp/stand:$PATH" CALLS=/tmp/calls

stand() { printf '#!/bin/bash\necho "%s $*" >> $CALLS\n' "$1" > "/tmp/stand/$1"; cat >> "/tmp/stand/$1"; chmod +x "/tmp/stand/$1"; }
stand apt-get <<< ''
stand journalctl <<< ''
stand dpkg-query <<< '[ -f /tmp/packages ] && echo installed; touch /tmp/packages.asked'
stand useradd <<< 'touch /tmp/user'
stand stat <<< 'echo someone'
stand id <<< '[ "$1" != mt-web ] || { [ -f /tmp/user ]; exit; }; exec /usr/bin/id "$@"'
stand install <<'END'
args=(); while [ $# -gt 0 ]; do case $1 in -o | -g) shift ;; *) args+=("$1") ;; esac; shift; done
exec /usr/bin/install "${args[@]}"
END
stand sudo <<'END'
while [ $# -gt 0 ]; do case $1 in -u) shift ;; -H) ;; *) break ;; esac; shift; done
case "$*" in
  *"cargo-1.85 build --release --locked") [ ! -f /tmp/build-fails ] || exit 101; mkdir -p target/release; cp /tmp/new target/release/mt-web ;;
  *set-login*) printf 'me\ninstall-check-password\n' | "$@" --stdin ;;
  *) exec "$@" ;;
esac
END
stand systemctl <<'END'
end() { [ ! -f /tmp/pid ] || { kill "$(cat /tmp/pid)" 2> /dev/null; sleep 0.2; rm -f /tmp/pid; }; }
case $1 in
  stop | disable) end ;;
  restart)
    end
    $(sed -n 's/^ExecStart=//p' /etc/systemd/system/mt-web.service) > /tmp/out 2>&1 < /dev/null &
    echo $! > /tmp/pid ;;
  is-active) kill -0 "$(cat /tmp/pid)" 2> /dev/null ;;
esac
END

bad() { echo "FAIL $*"; echo "--- output"; cat /tmp/log; echo "--- program"; cat /tmp/out 2> /dev/null; exit 1; }
answers() { curl -skf -o /dev/null "https://192.0.2.10:$1/"; }
same() { cmp -s "$1" /usr/local/bin/mt-web; }
data=/var/lib/mt-web

bash install.sh > /tmp/log 2>&1 || bad "first install"
answers 8480 || bad "the page does not answer"
grep -q 'sudo ufw allow from 192.0.2.0/24 to any port 8480 proto tcp' /tmp/log || bad "ufw command"
grep -q "https://192.0.2.10:8480" /tmp/log && grep -Eq 'Fingerprint: [0-9a-f]{64}' /tmp/log || bad "address and fingerprint"
[ "$(/usr/bin/stat -c %a $data)" = 700 ] && [ "$(/usr/bin/stat -c %a $data/secret.key)" = 600 ] || bad "data is readable by others"
! grep -rq install-check-password $data /tmp/log $CALLS || bad "the password was written somewhere"
! grep -q '^ufw' $CALLS || bad "the firewall was touched"
echo "ok   first install"

touch /tmp/packages
sed -i 's/8480/9000/' /etc/mt-web.conf
before=$(cat $data/secret.key $data/auth.json $data/tls/cert.pem /etc/mt-web.conf | sha256sum)
kept() { [ "$(cat $data/secret.key $data/auth.json $data/tls/cert.pem /etc/mt-web.conf | sha256sum)" = "$before" ]; }
rm $CALLS
bash install.sh > /tmp/log 2>&1 || bad "update"
answers 9000 && kept || bad "data and settings after an update"
! grep -Eq '^(apt-get|useradd)|set-login' $CALLS || bad "an update repeats the first steps"
[ ! -e /usr/local/bin/mt-web.old ] || bad "old program left behind"
echo "ok   update keeps the data"

pid=$(cat /tmp/pid)
touch /tmp/build-fails
! bash install.sh > /tmp/log 2>&1 || bad "a failed build must stop"
[ "$(cat /tmp/pid)" = "$pid" ] && answers 9000 || bad "a failed build must not touch the running program"
rm /tmp/build-fails
echo "ok   failed build"

printf '{\n  "active": true\n}' > $data/queue.json
! bash install.sh > /tmp/log 2>&1 || bad "an update of routers must stop the installation"
grep -q "Routers are being updated right now" /tmp/log && [ "$(cat /tmp/pid)" = "$pid" ] && answers 9000 || bad "a running update of routers must not be disturbed"
rm $data/queue.json
echo "ok   waits for a running update of routers"

cp /usr/local/bin/mt-web /tmp/good
printf '#!/bin/sh\n[ "$1" = --help ] || { echo broken >&2; exit 1; }\n' > /tmp/new
! bash install.sh > /tmp/log 2>&1 || bad "a broken version must be reported"
same /tmp/good && answers 9000 && kept && grep -q "the old version runs again" /tmp/log || bad "the old version must come back"
echo "ok   broken update goes back"

bash install.sh --uninstall > /tmp/log 2>&1 || bad "uninstall"
[ ! -e /usr/local/bin/mt-web ] && [ ! -e /etc/systemd/system/mt-web.service ] && kept && ! answers 9000 || bad "uninstall keeps only the data"
echo "ok   uninstall keeps the data"
