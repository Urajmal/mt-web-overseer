#!/bin/bash
# Installs the package on a throwaway Ubuntu 22.04, with 22.04's own apt and dpkg, and runs the program there.
# This checks the Depends line against 22.04's packages and the program against 22.04's glibc and OpenSSL.
# It downloads the official Ubuntu 22.04.5 base image (about 30 MB, kept in .cache/) and packages from archive.ubuntu.com.
# Everything runs in a view in memory; nothing on this computer is installed or changed.
# Not checked: systemd (there is none in the base image), so the service is not started here.
#
#   bash packaging/check-jammy.sh dist/mt-web_0.9.1-1_amd64.deb
set -euo pipefail
deb=$(readlink -f "${1:?Give the path of the .deb}")
cd "$(dirname "$(readlink -f "$0")")/.."
image=.cache/jammy/ubuntu-base-22.04.5-base-amd64.tar.gz
sum=242cd8898b33ea806ef5f13b1076ed7c76f9f989d18384452f7166692438ff1a

if [ "${INSIDE:-}" != 1 ]; then
  if ! echo "$sum  $image" | sha256sum -c --quiet 2> /dev/null; then
    mkdir -p .cache/jammy
    echo "Downloading the Ubuntu 22.04.5 base image"
    curl -fL --retry 2 -o "$image" "https://cdimage.ubuntu.com/ubuntu-base/releases/22.04/release/${image##*/}"
    echo "$sum  $image" | sha256sum -c --quiet || { echo "FAIL the download does not have the expected SHA-256"; exit 1; }
  fi
  INSIDE=1 exec unshare -rm --propagation private bash "$0" "$deb"
fi

r=/tmp/jammy
mount -t tmpfs t /tmp
mkdir -p $r
tar -xzf "$image" -C $r --no-same-owner --exclude='./dev/*' 2> /dev/null || true
cp "$deb" $r/tmp/
cp /etc/resolv.conf $r/etc/resolv.conf 2> /dev/null || echo "nameserver 1.1.1.1" > $r/etc/resolv.conf
for d in dev proc sys; do mkdir -p $r/$d; mount --rbind /$d $r/$d; done
# Changing a file's owner to the user mt-web is not possible in this view, so "install -o" is replaced by a stand-in.
cat > $r/usr/local/sbin/install << 'EOF'
#!/bin/bash
args=(); while [ $# -gt 0 ]; do case $1 in -o | -g) shift ;; *) args+=("$1") ;; esac; shift; done
exec /usr/bin/install "${args[@]}"
EOF
chmod +x $r/usr/local/sbin/install

cat > $r/tmp/check << 'EOF'
#!/bin/bash
set -euo pipefail
. /etc/os-release
echo "== $PRETTY_NAME, glibc $(ldd --version | head -1 | awk '{ print $NF }')"
# apt normally downloads as the user _apt, which does not exist in this view, and resets PATH, which would skip the stand-in.
apt=(apt-get -q -o APT::Sandbox::User=root -o Dpkg::Use-Pty=0 -o Dpkg::Path=/usr/local/sbin:/usr/sbin:/usr/bin:/sbin:/bin)
"${apt[@]}" update > /tmp/apt-update.log 2>&1 || { cat /tmp/apt-update.log; echo "FAIL apt-get update"; exit 1; }
echo "== apt install ./$(basename /tmp/mt-web_*.deb)"
DEBIAN_FRONTEND=noninteractive "${apt[@]}" install -y --no-install-recommends /tmp/mt-web_*.deb
echo "== installed"
dpkg-query -W -f='${Package} ${Version} ${db:Status-Abbrev}\n' mt-web libssl3 libc6 libgcc-s1
[ "$(dpkg-query -W -f='${db:Status-Abbrev}' mt-web)" = "ii " ] || { echo "FAIL mt-web is not installed"; exit 1; }
echo "== the program on 22.04 (every library symbol resolved at start)"
export LD_BIND_NOW=1
mt-web --help | head -1
ldd /usr/bin/mt-web | grep -E 'ssl|crypto|libc\.'
mkdir -p /tmp/d
mt-web new-cert --data /tmp/d
[ "$(mt-web fingerprint --data /tmp/d)" = "$(mt-web new-cert --data /tmp/d > /dev/null; mt-web fingerprint --data /tmp/d)" ] && { echo "FAIL new-cert did not change the fingerprint"; exit 1; }
echo "fingerprint: $(mt-web fingerprint --data /tmp/d)"
grep -q '^MT_WEB_DATA=/var/lib/mt-web' /etc/mt-web.conf && id mt-web > /dev/null || { echo "FAIL settings or user"; exit 1; }
# Starting the page once, without systemd, checks that the server part runs on 22.04 too.
printf 'admin\njammy-check-password\n' | mt-web set-login --stdin --data /tmp/d > /dev/null
mt-web --data /tmp/d --port 18480 > /tmp/run.log 2>&1 &
sleep 3
kill -0 $! 2> /dev/null || { cat /tmp/run.log; echo "FAIL the web page does not start on 22.04"; exit 1; }
kill $!
head -2 /tmp/run.log
echo "== remove and purge"
dpkg -P mt-web | tail -3
[ ! -e /etc/mt-web.conf ] && [ -d /var/lib/mt-web ] || { echo "FAIL purge"; exit 1; }
echo "ALL 22.04 CHECKS PASSED"
EOF
chmod +x $r/tmp/check
chroot $r /usr/bin/env -i PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin HOME=/root /tmp/check 2>&1 | tee /tmp/check.log
mkdir -p .cache/jammy && cp /tmp/check.log .cache/jammy/check.log
grep -q "ALL 22.04 CHECKS PASSED" /tmp/check.log
