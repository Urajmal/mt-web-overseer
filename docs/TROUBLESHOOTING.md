# Troubleshooting MikroTik Web Overseer on Ubuntu Server

Each entry: what you see, the command that shows the cause, and the fix.

Two commands show most causes:

```
systemctl status mt-web
journalctl -u mt-web -n 50 --no-pager
```

## While installing

### "Unable to locate package mt-web_0.20.1-1_amd64.deb" or "Unsupported file ... given on commandline"

The `./` is missing, or you are in another folder.

```
ls *.deb
```

Fix: go to the folder that holds the file (`cd ~`) and type `sudo apt install ./mt-web_0.20.1-1_amd64.deb` with `./` in front.

### "package architecture (amd64) does not match system (arm64)"

The server has an ARM processor. Check with `dpkg --print-architecture`.
Fix: this package is only for amd64. Use `install.sh` from the source folder, which builds the program on the server (README.md, "Install").

### "mt-web : Depends: libc6 (>= 2.34) but 2.31-... is to be installed", or a missing libssl3

The server runs an older Ubuntu than 22.04. Check with `. /etc/os-release; echo $PRETTY_NAME`.
Fix: update the server to Ubuntu 22.04 or newer first.

On Ubuntu 26.10, a missing `libssl3t64` means that apt could not download it. Fix: check the internet connection of the server, run `sudo apt update`, then the `apt install` line again.

### "Stopped: Routers are being updated right now"

The page is updating routers, and replacing the program now would lose track of them. Nothing was changed.
Fix: wait until the updates on the page "Updates and backups" are finished, or press **Stop** there, then run `apt install` again.

### "sha256sum: WARNING: 1 computed checksum did NOT match"

The file was damaged or cut off on the way. Fix: copy it again (INSTALL-UBUNTU.md, step 1).

### "dpkg was interrupted, you must manually run 'sudo dpkg --configure -a'"

An earlier installation was cut off (for example, the SSH connection broke).
Fix: run `sudo dpkg --configure -a`, then the `apt install` line again.

### Messages that look worrying but are fine

- `N: Download is performed unsandboxed as root as file '...deb' couldn't be accessed by user '_apt'`: apt's own helper user cannot read your home folder. Normal for a file in your home folder.
- On Ubuntu 22.04 only, when removing: `dpkg: warning: while removing mt-web, directory '/usr/lib/systemd/system' not empty so not removed`. That folder belongs to the system and must stay.

## The service does not start

`systemctl status mt-web` says `failed` or `activating (auto-restart)`, or the installation printed "THE SERVICE DOES NOT START".

```
journalctl -u mt-web -n 50 --no-pager
```

Look at the last lines. The usual causes:

| The log says | Cause | Fix |
|---|---|---|
| `Cannot use port 8480 on 0.0.0.0: Address already in use` | Another program uses the port | `sudo ss -ltnp \| grep :8480` shows which. Stop it, or set another port: `MT_WEB_PORT=8481` in `/etc/mt-web.conf` |
| `/etc/mt-web.conf: "..." is not NAME=VALUE` or `unknown setting ...` or `... must be ...` | A typing error in the settings file | `sudo nano /etc/mt-web.conf` and correct that line. README.md lists the valid settings |
| `MT_WEB_CERT and MT_WEB_KEY must be set together` | Only one of the two lines is set | Set both, or remove both |
| `Cannot use the certificate file ...` | Your own certificate cannot be read, or the key does not fit | Run `sudo mt-web use-cert CERT KEY` again (README.md, "Your own certificate"). Files under `/home` cannot be read by the service |
| `Permission denied` on a file in `/var/lib/mt-web` | Files there belong to another user, for example after a restore without `chown` | `sudo chown -R mt-web:mt-web /var/lib/mt-web` |

After each fix:

```
sudo systemctl restart mt-web
systemctl status mt-web
```

If a new version does not start and you cannot find the cause, go back to the older one (UPDATE-BACKUP-REMOVE.md, "Go back to an older version").

## The page does not open from my PC

Check these in order.

1. **Does the service run?** `systemctl status mt-web` must say `active (running)`. If not, see the section above.
2. **Is a login set?** Without a login the page answers only on the server itself.

   ```
   sudo ss -ltnp | grep mt-web
   ```

   `127.0.0.1:8480` means: no login yet. Fix: `sudo -u mt-web mt-web set-login`, then `sudo systemctl restart mt-web`. Afterwards it shows `0.0.0.0:8480`.
3. **Does the firewall let it through?** `sudo ufw status`. If it is `active` and there is no rule for port 8480, add one for your LAN (INSTALL-UBUNTU.md, step 7).
4. **Is the address right?** `ip -4 addr` on the server shows its addresses. Use `https://`, not `http://`, and the port (`:8480`, or the `MT_WEB_PORT` from `/etc/mt-web.conf`).
5. **"This name is not allowed for this page"**: you used a name instead of the IP address. Add the name to `MT_WEB_HOSTS` in `/etc/mt-web.conf` (several names separated by commas), then `sudo systemctl restart mt-web`.

## The fingerprint in the browser is different

Do **not** continue to the page. Check that you typed the right address, and compare again with:

```
sudo -u mt-web mt-web fingerprint
```

- Same now: you had a wrong address before.
- Still different, on your own LAN: something between your PC and the server answers instead of it. Do not log in, and look for the cause first.
- You ran `new-cert` or `use-cert`, or restored a backup from another server: then a new fingerprint is expected. Compare with the one printed by that command.

## Login problems

| You see | Fix |
|---|---|
| "No login has been set yet" | `sudo -u mt-web mt-web set-login`, then `sudo systemctl restart mt-web` |
| "Wrong username or password" and you forgot it | Set a new login with the same command. Everybody has to log in again |
| "Too many wrong passwords. Try again in ... minutes" | Five wrong passwords within 15 minutes lock that address for 15 minutes. Wait, or log in from another computer |
| You are logged out after a while | `MT_WEB_IDLE_MINUTES` and `MT_WEB_MAX_HOURS` in `/etc/mt-web.conf`. README.md, "Settings" |

## A router does not connect

| You see | Fix |
|---|---|
| "Cannot connect to ...:8729: Connection refused" | The service `api-ssl` is off on the router, or uses another port. If the router is reached over HTTPS now, open **Basic settings**, tick the router and press **Enable** at `api-ssl`. Otherwise turn it on in WinBox under IP > Services; it needs a certificate |
| "Connection refused" on another port | The same for `www-ssl` (443), `www` (80) or `api` (8728) |
| "The router did not answer in time" or "timed out" | A firewall drops the connection, or the address is wrong |
| **Basic settings** shows "Unknown", and a line at the top says "Could not be read" | The router was too busy or too slow for that setting. The line names it and the reason. Press **Try again** |
| "The router could not get the file from this server" at an upload | The router fetches the file from this page, so it must reach the server. Allow the HTTPS port of the page for the address of the router, for example `sudo ufw allow from ROUTER-IP to any port 8480 proto tcp`, and check the way back from the router. Text files up to 60 KB do not need this on RouterOS 7 |
| "This page itself logs in as ..." | The user of this page on the router is protected. Change it in WinBox, then enter the new one in **Device settings** |
| "This router has no REST API" | RouterOS 6 and 7.0: choose API-SSL or API in **Device settings** |

RouterOS 7.1 and newer: HTTPS is recommended. API-SSL can do the same, but is not needed.

## After switching from install.sh

| You see | Fix |
|---|---|
| `bash: /usr/local/bin/mt-web: No such file or directory` | The shell remembers the old place. Type `hash -r`, or log in again |
| The router list or login is missing | The data folder was not touched by the switch. Check `sudo ls /var/lib/mt-web` and `grep MT_WEB_DATA /etc/mt-web.conf`. The old program and service file are in `/var/backups/mt-web-install-sh/` |

## OS Update or the routers of a user

| You see | What to do |
|---|---|
| "Not available here" on OS Update | It needs the Ubuntu package. Check the helper: `systemctl status mt-web-os.path`, then `sudo systemctl enable --now mt-web-os.path` |
| A command stays on "starting…" | The helper did not start: `journalctl -u mt-web-os -n 50` |
| A command "failed" | The output box shows the text of apt. The whole text is also in `journalctl -u mt-web-os` |
| "Another command is running on the server" | Wait until it ends. A command that says "running" for more than 12 hours counts as ended |
| A user sees no router | A new user gets no router by itself. Open **Webpage users**, **Rights**, tick the routers |
| "This router is not one of the routers of your user" | Ask somebody with the webpage settings to tick that router for you |

## Still stuck

Collect this and keep it with your question. It contains no passwords:

```
dpkg-query -W mt-web
systemctl status mt-web --no-pager
journalctl -u mt-web -n 100 --no-pager
sudo ss -ltnp | grep mt-web
sudo ufw status
```
