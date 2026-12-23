#!/bin/bash
# Installs or updates MikroTik Web Overseer on Ubuntu Server 22.04, 24.04, 26.04 or 26.10.
#
#   sudo ./install.sh              install, or update and keep all data
#   ./install.sh --dry-run         only show what would be done, change nothing
#   sudo ./install.sh --uninstall  remove the program and keep the data
set -euo pipefail

PROGRAM=/usr/local/bin/mt-web
OLD=/usr/local/bin/mt-web.old
SETTINGS=/etc/mt-web.conf
UNIT=/etc/systemd/system/mt-web.service
DATA=/var/lib/mt-web
PACKAGES=(rustc-1.85 cargo-1.85 gcc libc6-dev libssl-dev pkg-config)
# From 26.04 on, Ubuntu's normal Rust is new enough, and rustc-1.85 does not exist there.
NEW_PACKAGES=(rustc cargo gcc libc6-dev libssl-dev pkg-config)
rust=-1.85

dry=no
mode=install
for a in "$@"; do
  case $a in
    --dry-run) dry=yes ;;
    --uninstall) mode=uninstall ;;
    -h | --help) sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "Unknown option $a. Try --help" >&2; exit 1 ;;
  esac
done

say() { printf '\n== %s\n' "$*"; }
stop() { printf '\nStopped: %s\n' "$*" >&2; exit 1; }
# Runs a command, or only prints it with --dry-run.
run() {
  if [ "$dry" = yes ]; then printf '   would run:'; printf ' %q' "$@"; printf '\n'; else "$@"; fi
}

[ "$dry" = yes ] || [ "$(id -u)" = 0 ] || stop "Start it with sudo: sudo ./install.sh"
cd "$(dirname "$(readlink -f "$0")")"

# ---- remove ----

if [ "$mode" = uninstall ]; then
  say "Removing the program"
  if [ -f "$UNIT" ]; then
    run systemctl disable --now mt-web.service
    run rm -f "$UNIT"
    run systemctl daemon-reload
  fi
  run rm -f "$PROGRAM" "$OLD" "$UNIT.old"
  cat <<EOF

The program is removed. Your data and settings are still there.
To delete them too, for ever, with all saved routers and backups:

  sudo rm -r $DATA $SETTINGS
  sudo userdel mt-web
EOF
  exit 0
fi

# ---- check ----

say "Checking this computer"
for f in Cargo.toml Cargo.lock mt-web.service src/main.rs; do
  [ -f "$f" ] || stop "$f is missing. Run this from the complete source folder"
done
release=$(. /etc/os-release && echo "${ID:-} ${VERSION_ID:-}")
case $release in
  "ubuntu 22.04" | "ubuntu 24.04") echo "   $release" ;;
  "ubuntu 26.04" | "ubuntu 26.10") echo "   $release"; PACKAGES=("${NEW_PACKAGES[@]}"); rust= ;;
  *) stop "This is made for Ubuntu 22.04, 24.04, 26.04 and 26.10, and this is: $release" ;;
esac
command -v systemctl > /dev/null || stop "systemd is missing"

# Only copying files and setting up the service run as root. The build runs as the user who called sudo.
builder=${SUDO_USER:-}
if [ "$dry" = yes ] && [ -z "$builder" ]; then builder=$(id -un); fi
if [ -z "$builder" ] || [ "$builder" = root ]; then
  stop "Log in as your normal user and use sudo, so that the program is not built as root"
fi
[ "$(stat -c %U .)" = "$builder" ] || stop "The folder $PWD must belong to $builder. Fix it with: sudo chown -R $builder: '$PWD'"

update=no
[ -f "$PROGRAM" ] && update=yes
if [ "$update" = yes ]; then echo "   An installed version was found. It is updated, and all data is kept."; else echo "   First installation."; fi

# Replacing the program in the middle of a router update would lose track of that router.
queue_runs() { systemctl is-active --quiet mt-web.service && grep -q '"active": true' "$DATA/queue.json" 2> /dev/null; }
busy="Routers are being updated right now. Wait until that is finished, or press Stop on the page \"Updates and backups\", then run this again"
if queue_runs; then stop "$busy"; fi

# ---- build ----

say "Installing what the build needs"
missing=()
for p in "${PACKAGES[@]}"; do
  [ "$(dpkg-query -W -f='${db:Status-Status}' "$p" 2> /dev/null || true)" = installed ] || missing+=("$p")
done
if [ ${#missing[@]} -gt 0 ]; then
  run apt-get update
  run env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${missing[@]}"
else
  echo "   Everything is there already."
fi

say "Building as $builder. The first time takes several minutes"
# On 22.04 and 24.04 the versioned names are used, because the plain cargo there is too old.
run sudo -u "$builder" -H env CARGO=/usr/bin/cargo$rust RUSTC=/usr/bin/rustc$rust \
  /usr/bin/cargo$rust build --release --locked
built=target/release/mt-web
if [ "$dry" = no ]; then
  [ -x "$built" ] || stop "The build made no program. Nothing was installed"
  sudo -u "$builder" "$built" --help > /dev/null || stop "The new program does not start. Nothing was installed"
fi

# ---- install ----

say "Setting up the service user, folders and settings"
if ! id mt-web > /dev/null 2>&1; then
  run useradd --system --user-group --home-dir "$DATA" --no-create-home --shell /usr/sbin/nologin mt-web
fi
run install -d -o mt-web -g mt-web -m 0700 "$DATA"
if [ ! -f "$SETTINGS" ]; then
  if [ "$dry" = yes ]; then
    echo "   would write: $SETTINGS"
  else
    cat > "$SETTINGS" <<EOF
# Settings of MikroTik Web Overseer. After a change: sudo systemctl restart mt-web
# README.md explains every line.
MT_WEB_PORT=8480
MT_WEB_LISTEN=0.0.0.0
MT_WEB_DATA=$DATA

# Names the page may be opened with, besides IP addresses and this computer's own name.
#MT_WEB_HOSTS=routers.example

# Your own certificate. The user mt-web must be able to read both files, and they cannot be under /home.
#MT_WEB_CERT=/etc/mt-web/cert.pem
#MT_WEB_KEY=/etc/mt-web/key.pem

#MT_WEB_IDLE_MINUTES=30
#MT_WEB_MAX_HOURS=2
EOF
    chmod 0644 "$SETTINGS"
  fi
fi

as_service() { run sudo -u mt-web "$PROGRAM" "$@" --config "$SETTINGS"; }
running() {
  # A program that stops at once would still look fine in the first moment.
  for _ in 1 2 3 4 5 6; do
    sleep 1
    systemctl is-active --quiet mt-web.service || return 1
  done
}

say "Installing the program"
if [ "$update" = yes ]; then
  # Asked again, because the build took a while.
  if queue_runs; then stop "$busy"; fi
  run systemctl stop mt-web.service
  run cp -p "$PROGRAM" "$OLD"
  [ ! -f "$UNIT" ] || run cp -p "$UNIT" "$UNIT.old"
fi
run install -o root -g root -m 0755 "$built" "$PROGRAM"
run install -o root -g root -m 0644 mt-web.service "$UNIT"
run systemctl daemon-reload

if [ ! -f "$DATA/auth.json" ]; then
  say "Login of the webpage"
  if [ "$dry" = yes ]; then
    as_service set-login
  else
    until as_service set-login; do
      read -r -p "Try again? [Y/n] " answer || answer=n
      case $answer in
        [nN]*)
          echo "No login yet. Until you set one, only this computer can open the page:"
          echo "  sudo -u mt-web mt-web set-login && sudo systemctl restart mt-web"
          break
          ;;
      esac
    done
  fi
fi

say "Starting the service"
run systemctl enable mt-web.service
run systemctl restart mt-web.service
if [ "$dry" = no ] && ! running; then
  journalctl -u mt-web.service -n 20 --no-pager || true
  if [ "$update" = yes ]; then
    echo "The new version does not start. The old one is put back."
    install -o root -g root -m 0755 "$OLD" "$PROGRAM"
    if [ -f "$UNIT.old" ]; then install -o root -g root -m 0644 "$UNIT.old" "$UNIT"; fi
    systemctl daemon-reload
    systemctl restart mt-web.service
    running || stop "The old version does not start either. See: journalctl -u mt-web"
    stop "The update failed and the old version runs again. The lines above show why"
  fi
  stop "The service does not start. The lines above show why"
fi
run rm -f "$OLD" "$UNIT.old"

# ---- what to do next ----

port=$(sed -n 's/^ *MT_WEB_PORT *= *//p' "$SETTINGS" 2> /dev/null | tail -1 || true)
port=${port:-8480}
route=$(ip -4 -o route get 192.0.2.1 2> /dev/null || true)
device=$(sed -n 's/.* dev \([^ ]*\).*/\1/p' <<< "$route")
address=$(sed -n 's/.* src \([^ ]*\).*/\1/p' <<< "$route")
lan=
if [ -n "$device" ]; then
  lan=$(ip -4 -o route show dev "$device" proto kernel scope link 2> /dev/null | awk -v a="$address" '$0 ~ "src " a "( |$)" { print $1; exit }' || true)
fi

say "Done"
echo "Address:     https://${address:-SERVER-ADDRESS}:$port"
if [ "$dry" = no ]; then
  echo "Fingerprint: $(as_service fingerprint || true)"
  echo "The browser warns once, because the certificate is self-signed. Compare this SHA-256 fingerprint before you continue."
fi
cat <<EOF

The firewall was not changed. If ufw is on, this command allows only your LAN:

  sudo ufw allow from ${lan:-YOUR-LAN/24} to any port $port proto tcp

For a VPN, run it once more with the address range of the VPN.
Do not forward this port from the internet. Use the VPN.

State:   systemctl status mt-web
Log:     journalctl -u mt-web
Backup:  see "Backup" in README.md
EOF
