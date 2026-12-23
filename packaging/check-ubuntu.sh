#!/bin/bash
# Installs the package on a throwaway Ubuntu 22.04, 26.04 or 26.10, with that version's own apt and dpkg, and runs the program there.
# This checks the Depends line against its packages, and the program against its glibc and OpenSSL.
# It downloads the official Ubuntu base image (about 30 MB, kept in .cache/) and packages from archive.ubuntu.com.
# Everything runs in a view in memory; nothing on this computer is installed or changed.
# Not checked: systemd (there is none in the base image), so the service is not started here.
#
#   bash packaging/check-ubuntu.sh 22.04 dist/mt-web_0.10.0-1_amd64.deb
#   bash packaging/check-ubuntu.sh 26.10 dist/mt-web_0.10.0-1_amd64.deb
#   bash packaging/check-ubuntu.sh 26.10 --build      build the source there with the packages that install.sh installs
set -euo pipefail
version=${1:?Give the Ubuntu version, 22.04, 26.04 or 26.10}
what=${2:?Give the path of the .deb, or --build}
[ "$what" = --build ] || what=$(readlink -f "$what")
cd "$(dirname "$(readlink -f "$0")")/.."
case $version in
  22.04) file=ubuntu-base-22.04.5-base-amd64.tar.gz sum=242cd8898b33ea806ef5f13b1076ed7c76f9f989d18384452f7166692438ff1a ;;
  26.04) file=ubuntu-base-26.04.1-base-amd64.tar.gz sum=a496a960472ce474a59590b8987d3a1135d3cbef1991f3b1abe8cacfea8bf85a ;;
  26.10) file=ubuntu-base-26.10-base-amd64.tar.gz sum=ff50c868fa972e956b6406d7efc6e3e47746247f5b301a7c29465e609788c3fc ;;
  *) echo "Unknown Ubuntu version $version"; exit 1 ;;
esac
cache=.cache/ubuntu-$version
image=$cache/$file

if [ "${INSIDE:-}" != 1 ]; then
  mkdir -p "$cache"
  if ! echo "$sum  $image" | sha256sum -c --quiet 2> /dev/null; then
    echo "Downloading the Ubuntu $version base image"
    curl -fL --retry 2 -sS -o "$image" "https://cdimage.ubuntu.com/ubuntu-base/releases/$version/release/$file"
    echo "$sum  $image" | sha256sum -c --quiet || { echo "FAIL the download does not have the expected SHA-256"; exit 1; }
  fi
  INSIDE=1 exec unshare -rm --propagation private bash "$0" "$version" "$what"
fi

r=/tmp/ubuntu
mount -t tmpfs t /tmp
mkdir -p $r
tar -xzf "$image" -C $r --no-same-owner --exclude='./dev/*' 2> /dev/null || true
if [ "$what" = --build ]; then
  mkdir -p $r/src $r/cargo
  tar -c Cargo.toml Cargo.lock src web tests docs packaging *.md *.txt *.sh *.service *.path LICENSE | tar -x -C $r/src
  # The crates that are already here, so that only Ubuntu's packages are downloaded.
  cp -r .cargo-home/registry $r/cargo/
else
  cp "$what" $r/tmp/
fi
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
if [ -d /src ]; then
  read -r -a packages <<< "$PACKAGES"
  echo "== apt install ${packages[*]}"
  DEBIAN_FRONTEND=noninteractive "${apt[@]}" install -y --no-install-recommends "${packages[@]}" > /tmp/apt.log 2>&1 || { tail -30 /tmp/apt.log; echo "FAIL apt install"; exit 1; }
  cd /src
  cargo=$(compgen -c | grep -xE 'cargo(-1\.[0-9]+)?' | sort -V | tail -1)
  "$cargo" --version
  export CARGO_HOME=/cargo
  "$cargo" build --release --locked --offline 2>&1 | tail -15
  target/release/mt-web --help | head -1
  ldd target/release/mt-web | grep -E 'ssl|crypto|libc\.'
  # Encrypted connections to old and new simulated routers go through this version's OpenSSL.
  "$cargo" test --release --locked --offline --test api > /tmp/test.log 2>&1 || { tail -40 /tmp/test.log; echo "FAIL the tests"; exit 1; }
  grep '^test result' /tmp/test.log
  echo "ALL CHECKS PASSED"
  exit 0
fi
echo "== apt install ./$(basename /tmp/mt-web_*.deb)"
DEBIAN_FRONTEND=noninteractive "${apt[@]}" install -y --no-install-recommends /tmp/mt-web_*.deb
echo "== installed"
dpkg-query -W -f='${Package} ${Version} ${db:Status-Abbrev}\n' mt-web libssl3 libssl3t64 libc6 libgcc-s1 2> /dev/null || true
[ "$(dpkg-query -W -f='${db:Status-Abbrev}' mt-web)" = "ii " ] || { echo "FAIL mt-web is not installed"; exit 1; }
echo "== the program (every library symbol resolved at start)"
export LD_BIND_NOW=1
mt-web --help | head -1
ldd /usr/bin/mt-web | grep -E 'ssl|crypto|libc\.'
mkdir -p /tmp/d
mt-web new-cert --data /tmp/d
[ "$(mt-web fingerprint --data /tmp/d)" = "$(mt-web new-cert --data /tmp/d > /dev/null; mt-web fingerprint --data /tmp/d)" ] && { echo "FAIL new-cert did not change the fingerprint"; exit 1; }
echo "fingerprint: $(mt-web fingerprint --data /tmp/d)"
grep -q '^MT_WEB_DATA=/var/lib/mt-web' /etc/mt-web.conf && id mt-web > /dev/null || { echo "FAIL settings or user"; exit 1; }
# Starting the page once, without systemd, checks that the server part runs here too.
printf 'admin\nubuntu-check-password\n' | mt-web set-login --stdin --data /tmp/d > /dev/null
# A port for each version, because the network is shared and the checks may run at the same time.
mt-web --data /tmp/d --port "$PORT" > /tmp/run.log 2>&1 &
sleep 3
kill -0 $! 2> /dev/null || { cat /tmp/run.log; echo "FAIL the web page does not start"; exit 1; }
kill $!
head -2 /tmp/run.log
echo "== remove and purge"
dpkg -P mt-web | tail -3
[ ! -e /etc/mt-web.conf ] && [ -d /var/lib/mt-web ] || { echo "FAIL purge"; exit 1; }
echo "ALL CHECKS PASSED"
EOF
chmod +x $r/tmp/check
list=NEW_PACKAGES
[ "$version" = 22.04 ] && list=PACKAGES
packages=$(sed -n "s/^$list=(\\(.*\\)).*/\\1/p" install.sh)
chroot $r /usr/bin/env -i PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin HOME=/root PACKAGES="$packages" PORT="1${version/./}" /tmp/check 2>&1 | tee /tmp/check.log
cp /tmp/check.log "$cache/check.log"
grep -q "ALL CHECKS PASSED" /tmp/check.log
