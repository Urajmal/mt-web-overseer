# MikroTik Web Overseer

One webpage that shows and manages all your MikroTik routers, on RouterOS 6 and 7. It runs on your own server or PC, over HTTPS and behind a login.

FEATURES.md lists every feature of mt-overseer and where it is here. Everything was tested only against simulated routers, so start with one unimportant router: [docs/INSTALL-UBUNTU.md](docs/INSTALL-UBUNTU.md) ends with a checklist.

Made by [Urajmal](https://github.com/Urajmal). MIT License. Source and releases: https://github.com/Urajmal/mt-web-overseer

## Pictures

All pictures are from the demo, with simulated routers.

| | |
|---|---|
| ![Overview with large cards](docs/images/overview.png) | ![Overview as a list](docs/images/overview-list.png) |
| **Overview:** every router of every client, with its state, version, Cloud address and Public IP. Small, medium or large cards | **List:** the same routers as one table per client |
| ![Updates of several routers](docs/images/updates.png) | ![One router](docs/images/router-light.png) |
| **Updates and backups:** several routers at once, a test router first, a backup before each update | **One router**, here in the light theme |
| ![Webpage user with chosen routers](docs/images/users-rights.png) | ![Import of routers](docs/images/import.png) |
| **Webpage users:** each user only for the routers ticked for them | **Export and import:** all routers in one encrypted file |
| ![Basic settings](docs/images/basic-settings.png) | ![Resources](docs/images/resources.png) |
| **Basic settings:** services, Cloud, NTP and more on several routers at once | **Resources:** load, memory and disk of every router |
| ![OS Update](docs/images/os-update.png) | ![On a phone](docs/images/phone.png) |
| **OS Update:** apt, a new Ubuntu release, restart and shutdown of the server | **On a phone** |
| ![WireGuard peers](docs/images/wireguard.png) | ![Log of the webpage users](docs/images/users-log.png) |
| **WireGuard:** interfaces and peers of every router, connected peers in green | **Log of the users:** who logged in and out, and what each user changed, day by day |
| ![Users of the routers](docs/images/router-users.png) | ![Upload of a file](docs/images/upload.png) |
| **Users:** the users, groups and logins of the routers themselves | **Files, Upload:** a file of your computer goes to a router and is compared |
| ![New admin user on several routers](docs/images/push-admin.png) | ![Interfaces of all routers](docs/images/interfaces.png) |
| **Push admin user:** one new user on several routers, with its own password on each | **Interfaces:** a table for each client, with a line between its locations |
| ![New login of this page on a router](docs/images/replace-admin.png) | |
| **Replace admin user:** a new login on a router, tested before the page uses it | |
| ![Devices registered over WiFi](docs/images/registered.png) | ![Automatic backups](docs/images/automatic-backups.png) |
| **WiFi and LTE, Registered devices:** who is connected over WiFi, a table for each router | **Automatic backups:** up to 10 timers, each with its own number of copies |
| ![Security check](docs/images/security-check.png) | |
| **Security check:** what is weak on a router, and what to do about it | |

## Download and manual

Each [release on GitHub](https://github.com/Urajmal/mt-web-overseer/releases/latest) has:

| File | What it is |
|---|---|
| `mt-web_0.20.0-1_amd64.deb` | The Ubuntu package (amd64) |
| `mt-web_0.20.0-1_amd64.deb.sig` | Its signature. Updates from the page install only signed packages |
| `SHA256SUMS` | Checksums of all files: `sha256sum -c --ignore-missing SHA256SUMS` checks the ones you downloaded |
| `MikroTik-Web-Overseer-Manual.pdf` | All manuals below in one PDF |
| `MikroTik-Web-Overseer.nfo` | One page: what it does, install, first steps |
| `LICENSE`, `THIRD-PARTY-LICENSES.txt` | The license of this program and of the Rust crates built into it |

What changed in each version: [CHANGELOG.md](CHANGELOG.md).

## Install on Ubuntu Server 22.04, 24.04, 26.04 or 26.10

### With the package (easiest)

`dist/` holds the package `mt-web_0.20.0-1_amd64.deb` and seven manuals. Copy the package to the server and run:

```
sudo apt install ./mt-web_0.20.0-1_amd64.deb
sudo -u mt-web mt-web set-login
sudo systemctl restart mt-web
```

No Rust and no build on the server. It sets up the same service, user, settings file and data folder as `install.sh`, and takes over a setup made by `install.sh`. The manuals go step by step:

| Manual | What is in it |
|---|---|
| [docs/INSTALL-UBUNTU.md](docs/INSTALL-UBUNTU.md) | From your Windows PC to the first router, plus switching from `install.sh` |
| [docs/FIRST-STEPS.md](docs/FIRST-STEPS.md) | After installing: the main login, more webpage users, the user on each router, the first router |
| [docs/LETS-ENCRYPT.md](docs/LETS-ENCRYPT.md) | A trusted certificate, port forwarding, and what port 80 is for |
| [docs/USERS-AND-UPDATES.md](docs/USERS-AND-UPDATES.md) | More users, each for chosen routers; the log of what each user did; export and import of all routers; OS Update of the server; updates from the page |
| [docs/UPDATE-BACKUP-REMOVE.md](docs/UPDATE-BACKUP-REMOVE.md) | Update, go back, backup, restore |
| [docs/UNINSTALL-UBUNTU.md](docs/UNINSTALL-UBUNTU.md) | Remove, purge, delete everything for good, clean up the firewall and routers, check nothing is left |
| [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) | What you see, the command that shows the cause, the fix |

The package is for amd64 only. [packaging/README.md](packaging/README.md) says how to build it again.

### From the source folder, with install.sh

For other processors (arm64), or to build on the server yourself.

Copy this folder to your home folder on the server, log in as your normal user and run:

```
cd mt-web
sudo bash install.sh
```

It installs Ubuntu's own Rust and OpenSSL packages, builds the program as your user, creates the service user `mt-web` and asks for the login of the webpage. At the end it prints the address, the fingerprint of the certificate and the `ufw` command for your LAN. It never changes the firewall itself.

| What | Command |
|---|---|
| See the steps without doing them | `bash install.sh --dry-run` |
| Update | Copy the new folder over the old one, then `sudo bash install.sh` again. Data, login and settings stay. It refuses while routers are being updated. If the new version does not start, the old one is put back |
| Change the login | `sudo -u mt-web mt-web set-login` |
| Change settings | `sudo nano /etc/mt-web.conf`, then `sudo systemctl restart mt-web` |
| State and messages | `systemctl status mt-web` and `journalctl -u mt-web` |
| Remove the program | `sudo bash install.sh --uninstall`. It keeps the data and prints how to delete it. All steps: [docs/UNINSTALL-UBUNTU.md](docs/UNINSTALL-UBUNTU.md), Part 5 |

#### Backup (the same for the package)

Everything is in `/var/lib/mt-web` and `/etc/mt-web.conf`. This makes one file that only root can read:

```
sudo sh -c 'umask 077; tar -czf /root/mt-web-backup.tar.gz /var/lib/mt-web /etc/mt-web.conf'
```

It holds the encrypted router passwords **and** the key for them, so keep it as safe as the passwords themselves. To restore, install the program first, then:

```
sudo systemctl stop mt-web
sudo tar -xzf /root/mt-web-backup.tar.gz -C /
sudo chown -R mt-web:mt-web /var/lib/mt-web
sudo systemctl start mt-web
```

## Try it, or run it by hand

```
cargo run --release -- --demo        simulated routers, nothing real is touched
cargo run --release -- set-login     set the login for your own routers, once
cargo run --release                  your own routers
```

The program prints its address, normally `https://` and port 8480. The browser warns once, because the certificate is self-signed. Compare the SHA-256 fingerprint in the warning with the one the program prints.

- **Without a login** only the computer itself can open the page, and it shows no data.
- **With a login** other computers can open it too.
- **The demo** has five invented routers. It prints a new password at each start, and only this computer can open it.

## Settings

They are read from `/etc/mt-web.conf`, or from another file with `--config FILE`. All lines are optional.

| Setting | Meaning | Default |
|---|---|---|
| `MT_WEB_PORT` | Port | 8480 |
| `MT_WEB_LISTEN` | Address to listen on | 0.0.0.0 (all) |
| `MT_WEB_HOSTS` | Names for the page, separated by commas. IP addresses and the computer's own name always work | none |
| `MT_WEB_CERT`, `MT_WEB_KEY` | Your own certificate and key, as PEM files. `mt-web use-cert` sets them, see below | self-signed |
| `MT_WEB_DATA` | Folder for the saved data | `data` |
| `MT_WEB_IDLE_MINUTES` | Log out after this time without a click or key | 30 |
| `MT_WEB_MAX_HOURS` | Log out after this time in any case | 2 |

`mt-web new-cert` makes a new self-signed certificate, and `mt-web fingerprint` shows the current one.

### Your own certificate

The page uses a self-signed certificate unless you give it your own. With a certificate and its key as PEM files, for example from your own CA or from Let's Encrypt (the certificate file may hold the whole chain):

```
sudo mt-web use-cert /path/to/cert.pem /path/to/key.pem
sudo systemctl restart mt-web
```

`use-cert` first checks that the certificate and the key belong together, with the same code the web page uses. If they do not, it changes nothing. Otherwise it:

- copies both files to `/var/lib/mt-web/tls/own-cert.pem` and `own-key.pem`, readable only by the user `mt-web`
- sets `MT_WEB_CERT` and `MT_WEB_KEY` in `/etc/mt-web.conf` and keeps every other line
- prints the SHA-256 fingerprint and the restart command. It does not restart by itself

Because the copies are in the data folder, updates with `install.sh` keep them, the backup above includes them, and your original files may be moved or deleted.

- **Renew:** run `use-cert` again with the new files, then restart.
- **Back to self-signed:** delete the two lines `MT_WEB_CERT=` and `MT_WEB_KEY=` from `/etc/mt-web.conf`, then restart. The self-signed certificate in `tls/` is still there.
- **Another settings file:** add `--config FILE`.

The same is possible in the page, without the terminal: **Webpage certificate** > **Upload your own certificate**. Type the DNS name, choose the certificate and its key as PEM files, and the intermediate certificates if your provider gave them as a separate file. The key must not be encrypted, and `.pfx` files have to be converted to PEM first. The files are checked before anything changes.

### Your own certificate on a router

The same kind of certificate can also go onto a router, so that browsers opening the router itself see it. Open the router's own page (click its card) and press **Replace HTTPS certificate**:

1. Choose **The certificate this webpage uses** (only shown after `use-cert`), or **Upload PEM files**: the certificate (with its chain), the key, and the key's passphrase if it is encrypted. PKCS#12 (`.p12`, `.pfx`) is not accepted; convert it to PEM first.
2. **Check files** checks them here first: a certificate and a key are there, they belong together, the size fits RouterOS (under 60 KiB). It shows the new SHA-256 fingerprint and any warning. Nothing has been sent yet.
3. **Replace on ROUTER** then, step by step, with a log in the window:
   - reads which certificate the HTTPS service (www-ssl) uses now, and its port
   - imports the certificate, its key (with key export blocked) and the chain, named `custom-YYYYMMDD-HHMMSS`
   - checks that the router lists it with its key (K) and the same fingerprint
   - points www-ssl at it. The old certificate is never removed
   - connects again and checks that the router really serves the new certificate
   - over HTTPS, this page trusts the new fingerprint from now on, so the card stays online

If the router does not serve the new certificate within 15 seconds, or this page cannot connect with it, www-ssl is set back to the old certificate, that is checked too, and the imported rows are removed. If even that fails, the window shows the WinBox command to run.

Rules: RouterOS 7 only (on RouterOS 6 the button explains the WinBox way), only over an encrypted connection (otherwise the button says "Enable HTTPS first"), only www-ssl, one router at a time, never while an update queue includes that router. Uploaded files are used once and never stored. The log gets the row "HTTPS certificate replaced" with the steps and the fingerprint, never the key or the passphrase.

Browsers that trusted the old certificate will ask again, and mt-overseer reports a changed certificate until you accept the new fingerprint there.


## Which protocol for a router

| Protocol | RouterOS | Encrypted |
|---|---|---|
| HTTPS (REST) | 7.1 and newer | yes |
| API-SSL | 6 and 7 | yes |
| HTTP (REST) | 7.1 and newer | no |
| API | 6 and 7 | no |

The two encrypted ones need a certificate on the router. There are two ways:

- **With the button:** add the router with HTTP or API over your LAN or a tunnel, open its page and press **Enable HTTPS** or **Enable API-SSL**. It makes the certificates, limits the service to the same addresses, checks the new connection and switches to it. Only after that it turns off the service without encryption, `www` or `api`. Other programs that use it lose their connection.
- **By hand:** with the commands below. They were not tried on a router, so check them as you go. Replace `SERVER-IP` and the password with your own. Newer RouterOS 7 versions say `available-from` instead of `address` in the two service commands.

```
/certificate add name=webpage-ca common-name=webpage-ca key-usage=key-cert-sign,crl-sign
/certificate sign webpage-ca
/certificate add name=webpage common-name=router key-usage=digital-signature,key-encipherment,tls-server
/certificate sign webpage ca=webpage-ca
/ip service set www-ssl certificate=webpage address=SERVER-IP disabled=no     (HTTPS, version 7.1 and newer)
/ip service set api-ssl certificate=webpage address=SERVER-IP disabled=no     (API-SSL, version 6 and 7)

/user add name=webpage group=full address=SERVER-IP password=CHOOSE-A-PASSWORD
```

The user needs the group `full`, because backups, updates, restarts and users need nearly every right. `address` lets it log in only from the server. The firewall of the router must also allow the port from the server.

The first connection shows the fingerprint of the router's certificate. Compare it with the one under System > Certificates in WinBox before you accept it. The password is sent only after that.

## Backups and updates

**Updates and backups** is the first entry of the menu, above Overview, in its own marked block, and the first chip on a phone. Its amber number counts all routers with a RouterOS or firmware update waiting, also those that the filters hide; a dot shows while an update runs, and "!" after an update that was interrupted. On a router's own page its tile comes first, and looks like the others.

On the page **Updates and backups**:

- **RSC** is a readable export, **BACKUP** a full copy for the same router. Both are saved in the router's Files. From RouterOS 7.13 on they are also copied to `backups/` on the server, one folder per client, and their size is checked. Older versions keep them on the router, except for a small RSC. The files are named after the router and the date as ddmmyy (UTC), for example `hAP-FW-Trcko-211226.backup`; a second one on the same day gets `-2`, `-3`.
- **Check** asks the router for a newer RouterOS and RouterBOARD firmware. The server does the same once a day. If a router cannot check itself, the server reads the version from `upgrade.mikrotik.com`. Nothing but the name of a version file is sent there.
- **Install** and **Firmware** first save BACKUP and RSC, then update and restart the router. If a backup fails, nothing is updated, and there is no way around that. From version 6 to 7 is never done here.
- **Update selected** updates several routers, one after another: the test router first, the WireGuard hub last. The next one starts as soon as the one before answers on the new version. The first failure stops the rest, and so does 10 minutes without an answer.
- **Stop after this router** lets the current one finish and cancels the others.
- If the server restarts in the middle, the queue is not continued, and there is no Resume. The page shows clearly what happened: the heading counts the routers updated, failed, with unknown result and not started, and says "Stopped at TIME because this program stopped. Not continued." Failed and unknown rows show the version the router has now, from the normal background check. The Overview shows a notice until you press **Dismiss**.

Backups hold passwords and keys. Only **Automatic backups** delete their own oldest copies. All others stay until you remove them, so look at the space they use now and then. The bin next to **Download** in the list **Saved backups** removes one from this server (the list shows the newest 15, and each click on the arrow below it 35 older ones); the copy on the router stays until you delete it under **Files**.

### Automatic backups

The page **Automatic backups** under **This webpage** is for users with **Webpage settings**. There can be 10 automatic backups. Each has:

- **a time:** once on a date, or repeated every 1 to 30 days, every 1 to 12 weeks on the ticked weekdays, or every 1 to 12 months on a day of the month (in a shorter month: on its last day). The time is that of the server, which the page shows;
- **the number of copies** of .rsc and of .backup that the server keeps for each router, 1 to 50. When a new copy has arrived and its size is right, the oldest one of the same automatic backup is deleted. If a backup fails, nothing is deleted. Backups made by hand or before an update are never touched;
- **the routers:** all, also new ones, or only the ticked ones.

**Run now** starts it at once, and the switch turns it off and on. The routers are done one after another. One that fails is not tried again by itself: the next try is the next time of the plan, or **Run now**. The **Log** below the timers has a line for each router and says whether its backup was made, and if not, why. **Forget** empties and closes it, together with the last results; the backups, the timers and the **Log** of the webpage stay, and the next backup opens it again. It keeps the last 300 lines. A backup that was missed because the server was off is made once, as soon as it runs again. The files are deleted on the router after they have been copied. RouterOS 7.13 or newer is needed; older versions can only hand over a small .rsc. Removing an automatic backup keeps its copies. They are in the list **Saved backups**, with the mark **automatic**. The export of routers does not include the timers.

### Security check

The page **Security check** reads the settings of one router (**Check**) or of all (**Check all**), only when you click. It changes nothing on the router and the result is not saved. **Danger** comes first, then **Weak** and **Hint**, each with the reason and what to do. What is in order is folded at the end. **Forget** closes the result of one router, **Forget all** those of all. It looks at:

- the user `admin`, administrators that may log in from everywhere, and the connection of this page;
- IP services: which ones are on, not encrypted, on their default port, or reachable from the internet;
- WinBox: open to every IP address of the internet is **Danger**, open to certain addresses is **Weak** and lists them, with the entries of address lists;
- the firewall: whether unknown connections from the internet reach the router or the network behind it, DNS over UDP and TCP from the internet, invalid connections, rules that never work because a rule above them takes everything (wrong order), and IPv6;
- TCP SynCookies, the RouterOS version, neighbor discovery, MAC Telnet and MAC WinBox, SOCKS, proxy, UPnP, bandwidth server, RoMON and SNMP.

It is a help and not a guarantee. It reads the rules and does not attack the router, and it cannot follow every condition, such as limits. Address lists are followed only for WinBox.

## Good to know

- **Cards** are refreshed from the server, which asks the routers in the background: every 10 seconds while a page is open, otherwise every 5 minutes. At most 16 are asked at the same moment. **Connect** and **Test** ask at once.
- **A router that does not answer at all** is asked again every minute, page open or not. A router that answers but refuses the login (password, certificate, rights) is asked only every 5 minutes, so that its log is not filled with failed logins.
- **API connections** (RouterOS 6, and 7 over API or API-SSL) are kept open for 6 minutes between checks, so the router logs one login instead of one per check. REST (HTTPS) has no such connection; RouterOS keeps a REST login for some minutes by itself.
- **Last seen** is kept when the program restarts.
- **Changes** go to one router at a time, after a window that shows the old and new values. There is no automatic undo and no Safe Mode. Use WinBox with Safe Mode for risky work.
- **Changed elsewhere:** if a row was changed in WinBox after the page loaded it, nothing is saved and you see the new values.
- **Clearing a firewall field**, such as a port, takes several steps on the router. The rule is switched off for that moment, and the old rule is put back if a step fails.
- **Files** are checked against the size the router reports. RouterOS 6 can only hand over small files.
- **Log size:** at the top of the Log page, "Lines kept in this page's log" offers 1,000 (the default), 2,000, 3,000, 5,000 or 10,000. A smaller number asks first, then deletes the oldest lines at once. The search looks only at the kept lines. After an update from a version that kept 5,000 lines, the log is cut to 1,000 at the first start unless you choose more. This is not the router setting "Lines kept in memory" under Basic settings.
- **Routers that cannot be reached:** a red number next to **Overview** in the menu counts them, on every page. Point at it to read why. Pages that show several routers no longer put a red bar for each of them.
- **Cards:** all cards have the same size and fill the window; Small, Medium and Large choose how much is on them. The client and the location are the small line under the name. Each card has **Connect**, then **Restart**, **Shutdown**, **Device settings**, **Copy address**, **Rename** (the router's name, System > Identity) and **Remove** (from this page only; nothing changes on the router). **List** shows one table per client, and there a client can be renamed or removed. A client also goes with its last router.
- **Online and Offline:** the two buttons beside the search of the Overview show only the routers that are online, or only those that are not. They work together with the search and the filters at the top right, and each shows how many routers it has. Click the same button again to see all. Offline also shows routers marked **problem**, which answer with an error; a router that is still being checked is in neither.
- **Restart and Shutdown** ask first and are written to the log. They are off while a router does not answer. A router that was shut down cannot be switched on from here: somebody has to unplug its power and plug it in again.
- **Filters:** client, device type (Router, Access point, Switch) and device, on every page about routers. Devices with the same name are one entry, for example `L009UiGS-2HaxD (2)`, and it shows all of them. The type is set in **Device settings**.
- **Location and clients:** in the tables that show several routers, every client has a table of its own, with its name above it and the columns **Location** and **Device**. All tables of a page have their columns at the same place. The search also finds a client or a location. Where routers are ticked or chosen, they are written as name - location - client.
- **Registered devices:** this tab of **WiFi and LTE** shows the devices that are connected over WiFi now, like `/interface/wifi/registration-table print`: interface, SSID, MAC address, signal, band, authentication, uptime, rates and traffic. Every router has a table of its own, with its name above it, also when nobody is connected. All of them have the same columns, equally wide. Routers without WiFi are left out. The older `wireless` package and RouterOS 6 work too, and show the last IP address in addition. Sent and Received are seen from the router. The list is refreshed every 20 seconds and only shown: nothing can be changed there.
- **Locations of a client:** a thin line separates the routers of different locations in the tables of **Interfaces**, **WiFi and LTE**, **Addresses**, **Bridge**, **VLANs**, **Routes**, **Address lists**, **WireGuard**, **Scripts & Scheduler**, **Users** and **Files**.
- **DNS of Arnes:** the Edit window of a card on the tab **DNS** has the button **Apply Arnes DNS Servers**. It fills in 193.2.1.66 and 193.2.1.72 in place of the servers in the boxes. More can be added with **Add another**, and nothing is sent before **Review change**.
- **New version of this program:** the server asks GitHub every hour. A red dot next to **About and updates** shows that there is one, to users with **Webpage settings**.
- **Needs update:** this button on **Updates and backups** shows only the routers with a RouterOS or firmware update. Click it again to see all. Routers that it hides are not checked or updated, also when they are ticked.
- **The chosen router** stands next to the name of every section, with its client and location.
- **Menu:** **Fold the menu** at its bottom leaves only the icons, and **Unfold the menu** opens it again. It slides, unless the computer is set to show less motion. The browser remembers the choice.
- **Routers behind WireGuard:** if the connection label contains "WireGuard", the confirmation of every change says that the router is reached through the tunnel, and what this change could do to it. A change of a WireGuard interface warns on every router. It is only a warning: the page cannot know which change really ends the tunnel. The blue mark **WG** on a card and in the list of the Overview shows these routers. It follows the same label, so after moving a router to WireGuard change the address and the **Connection label** in **Device settings**.
- **WireGuard:** the tab **WireGuard** shows the WireGuard interface of every router with its port, MTU, tunnel address and public key; the tab **Peers** shows its peers. Both can be changed. A peer with a handshake in the last 3 minutes is connected, and its line is green. The others stay white, also a peer that is merely silent because it has nothing to send and no keepalive. The list is refreshed every 20 seconds. Private and preshared keys are never sent to the page or written to the log; a preshared key can only be replaced. RouterOS 6 has no WireGuard.
- **Deleting files:** the bin on the page **Files**, tab **Files on device**, deletes a file on the router, after a question and without undo. Folders cannot be deleted here.
- **Uploading files:** the tab **Upload** of **Files** sends a file of your computer, at most 64 MiB, to one router. Afterwards it is read back and compared byte by byte (RouterOS 7.13 and newer) or its size is checked. A file with the same name is never replaced. Text files up to 60 KB are sent directly on RouterOS 7. Every other file is fetched by the router from this server with `/tool fetch`, so the router must reach the HTTPS port of this page: open it in the server's firewall for the routers. The address for that is random and works only while the upload runs. The router user needs the rights `ftp` and `test`; the group full has them. Over REST, RouterOS ends a transfer after 60 seconds: for large files on a slow line, reach the router over API-SSL.
- **Users of the routers:** the section **Users** shows and changes the users and groups of the routers (System > Users), and who is logged in. This is not **Webpage users**, which are the logins of this page.
  - Passwords are never shown and never written to the log. A user can be added, changed, disabled and removed. Who is logged in already stays logged in: end the login under **Active Users**.
  - The user that this page logs in with cannot be disabled, removed or given another name, password, group or address, and its group keeps its name and rights. Otherwise this page would lock itself out. Change them in WinBox, then in **Device settings**.
  - **Push admin user** makes one new user of the group full on all ticked routers. Every router gets its own password, made in your browser: 12 to 30 characters, set with a slider, of a-z, A-Z, 0-9 and `$%#!?_-`, with at least one of each kind. The list with the passwords is shown once, after the push: copy it before you leave the page, because the passwords are not saved anywhere. A router that already has a user with this name is skipped.
  - **Replace admin user** gives this page a new login on a router, in place of `admin` or any other user. **This can lock you out, so have another way in, such as WinBox, and begin with one router.** For each ticked router, one after the other:
    1. The new user is made with the group full and its own password. It gets the address limit of the old one. The username must be new on the router, and not `admin`.
    2. The page logs in with it, reads the router and changes something: the comment of the new user. If that fails, the new user is removed again and the page keeps its old login.
    3. Only then the username and password in **Device settings** are changed, and the page logs in once more. If this fails, the old settings are put back.
    4. The password is shown once. Save it at once. After the first problem, the routers that are left are not touched.

    The old user is never changed. Log in with the new one in WinBox first, then disable the old one under **Create & Edit Users**.
  - RouterOS cannot disable a group, and it keeps its own groups full, write and read.
- **Basic settings:** tick the routers first. The tables then show what these routers have now. The square buttons say what they do when you point at them: the tick is **Enable**, the cross **Disable**, the arrow up **Push**, and the round arrow **Reset drift**. **Enable** and **Disable** (IP services, Cloud, RoMON, TCP SynCookies, LEDs) run at once and without a question; the table at the bottom shows the result for each router. **Push** and **Push all** (NTP client, Logging, Block DNS, SI address list) ask first, and so does Identity.
  - **Identity** has one line for each ticked router, with its name now and a box for a new one (System > Identity). The name of the router in this page's own list is separate: change that in **Device settings**.
  - **LEDs:** Disable sets `all-leds-off=immediate`, Enable sets `all-leds-off=never`. A router without this setting shows "Not available". Some models keep a few LEDs on.
  - The service that this page uses on a router is never turned off. `api-ssl` and `www-ssl` get a certificate when they have none. For the ticked routers the page reads which services are on and shows a green **On**, a red **Off**, or for example `On: 1 of 2` when the routers differ. Every line has both buttons, and only one that changes something is highlighted and can be clicked; both, when the routers differ or one does not answer. A service that is turned on keeps its address limit, and the result says so when there is none: then limit it in the firewall or under IP > Services.
  - **reverse-proxy** exists only on newer versions of RouterOS 7; elsewhere the page shows "Not available". It uses port 443, the same as `www-ssl`. A service is not turned on while another one that is on has the same port, because only one of them would answer.
  - **Winbox port (8291)** only shows. For each ticked router it says from which addresses on the internet WinBox can be reached: everybody, certain addresses (with the entries of the address list that the rule uses), or nobody. The page works this out from IP > Services, the raw and input rules in their order, and the address lists; it does not try the port. It covers IPv4, not IPv6 and not port forwards to other devices. **Not certain** means that a rule has a condition that cannot be judged; its number is shown. If WinBox uses another port, that one is checked. The addresses are a table: the address, its name or the comment of the address list, and a pencil. With the pencil you give an address a name of your own, for example of your office. It is then shown beside this address for every router. Names are kept on this server (`devices.json`), and nothing is written to the routers.
  - **Block DNS from the internet** adds two firewall rules, for UDP and for TCP: `/ip/firewall/filter add chain=input action=drop protocol=udp in-interface-list=WAN dst-port=53`, and the same with `protocol=tcp`. They go above all other input rules, because an accept rule before them would win. Rules that are there already are not added again, and a disabled one is turned on. If the interface list `WAN` is empty or missing, nothing is changed. The state is **On** when an enabled rule drops, rejects or tarpits UDP port 53 on its way to the router, in the filter or raw rules. Where it blocks does not count: the interface list WAN, ether1 or a PPPoe connection are all fine. The order of the rules is not judged here; **Security check** does that. TCP port 53 is not part of the state. It is not part of **Push all**.
  - **Cloud, Enable** sets `ddns-enabled=yes`, the update interval from the box (5m) and `update-time=yes`, then runs Force Update. **Disable** sets `ddns-enabled=auto` (`no` on versions before 7.17) and removes the interval. It is refused for a router that this page reaches by its Cloud address.
  - **SI address list:** the script can be edited before it is pushed. The text is kept for the next time only when a user with **Webpage settings** pushed it. **Original** puts the original one back.
- **Resources** shows System > Resources of every router. **DHCP client** (a tab of **DHCP, DNS & Routes**) only shows data; change it in WinBox.
- **Routes** (a tab of **DHCP, DNS & Routes**) can be added, changed, disabled and removed. Routes marked dynamic belong to the router and cannot be changed. A wrong default route cuts the router off.
- **NAT** (a tab of **Firewall**) has the same functions as **Filter rules**, also moving rules up and down. Port forwards are NAT rules too, so they are in both **NAT** and **Port forwarding**.
- **Log as a file:** the download button at the top of the Log page saves the last 1000 lines as a text file, oldest first, with the time of your computer. The search does not change what is saved. A user without all routers gets only the lines they may see.
- **Address lists:** a tab of **Firewall**. Entries with a timeout are made by the router as dynamic and cannot be edited, as in WinBox.
- **Users and routers:** each webpage user sees only the routers ticked for them, except the main login and users with **Webpage settings**. See [docs/USERS-AND-UPDATES.md](docs/USERS-AND-UPDATES.md).
- **OS Update** and **updates from the page** need the Ubuntu package, which installs their small root helpers (`mt-web-os.path`, `mt-web-update.path`). With install.sh or on Windows the page says they are not available.
- **Ubuntu versions:** the package is made for 22.04, 24.04, 26.04 and 26.10. Before each release it is installed and started on a throwaway 22.04, 26.04 and 26.10; the systemd service itself is not part of that test. It needs OpenSSL 3. Ubuntu 26.10 itself uses OpenSSL 4, and apt installs `libssl3t64` next to it. `install.sh` builds with OpenSSL 4 there.
- **Wrong passwords:** eight within 5 minutes lock that address for 5 minutes. Other addresses can still log in. When there are many wrong passwords from all addresses together, every try waits 2 seconds, but nobody is locked out by that.

## Saved data

| File | Content |
|---|---|
| `devices.json` | Clients and devices, with encrypted passwords |
| `secret.key` | The key for those passwords. A backup needs both files |
| `auth.json` | Usernames, groups, webpage settings, routers of each user and password hashes of the page |
| `tls/` | The self-signed certificate, and your own as `own-cert.pem` and `own-key.pem` after `use-cert` |
| `state.json` | When each router was last seen, its last figures and the last update check |
| `queue.json` | The running or last update queue |
| `timers.json` | The automatic backups: times, numbers of copies, routers and the last result |
| `timer-log.json` | The log on the page Automatic backups, at most 300 lines |
| `backups/` | Copies of BACKUP and RSC files, one folder per client |
| `log.jsonl` | The newest logins, changes and errors, without passwords or script sources. 1,000 lines unless you choose 2,000, 3,000, 5,000 or 10,000 on the Log page |
| `settings.json` | Settings chosen in the page: the size of the log |
| `/var/lib/mt-web-os/` | Not in the data folder: output and result of the last OS Update command, written by the root helper |

On Linux only the user running the program can read them. On Windows they have the permissions of the folder they are in.

The program is meant to run on Ubuntu. Windows is only for development and the demo. The key for the router passwords stays on the server in either case.

## Check it

```
cargo test
powershell -ExecutionPolicy Bypass -File tests\ui-check.ps1
powershell -ExecutionPolicy Bypass -File tests\ui-check.ps1 -Steps ui-new -Port 8501
bash tests/install-check.sh target/release/mt-web     (Linux only)
```

The last one runs `install.sh` in a throwaway view in memory and changes nothing on the computer. The second command needs `cargo build --release` first. It clicks through the demo in a hidden Edge window and saves screenshots in `target\ui`. The third does the same for the tables, **Automatic backups** and **Security check** (`target\ui-new`), and can run at the same time.

## Author and license

MikroTik Web Overseer is made by **Urajmal** ([github.com/Urajmal](https://github.com/Urajmal)).

It is open-source under the **MIT License**: see [LICENSE](LICENSE). Copyright (c) 2026 Urajmal. You may use, copy, change and pass it on, also commercially, as long as the copyright notice and the license text go with it. It comes without any warranty.

The program contains open-source Rust crates under their own permissive licenses (MIT, Apache-2.0, ISC, BSD-3-Clause, Zlib, Unicode-3.0, Unlicense). [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) lists each one with its version and license text. On a server they are in `/usr/share/doc/mt-web/`.

Not made or supported by MikroTik. MikroTik and RouterOS are trademarks of SIA Mikrotikls.
