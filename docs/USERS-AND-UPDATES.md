# Webpage users, automatic backups, security check, export and import, OS Update, and updates from the page

All of this is in the menu under **This webpage**, below everything about routers. Only the main login and users with the switch **Webpage settings** see it (Security check: everybody, for their own routers. About and updates: everybody, but only they can install updates).

## Webpage users

These users log in to the webpage. They are not users of your routers. Each user has a group and a list of routers.

| Group | May, for the routers ticked for this user |
|---|---|
| **Full** | See and change: settings, updates, backups, downloads. May add routers; a router they add is given to them |
| **Read** | See and reload the data, test connections, check whether RouterOS updates exist, read the log of these routers. Change nothing |
| **Full** with **Webpage settings** | Everything, like the main login: all routers, also new ones, and all sections of This webpage |

- A **new user gets no router** by itself. Tick the routers when you add the user. The routers are grouped by client and location; a tick at a client or a location ticks all its routers.
- A user without all routers sees only their routers everywhere: Overview, every section, Updates and backups, the router list at the top, and in the Log only their own actions and what concerns their routers. The server refuses every request about another router itself; it is not only hidden in the page.
- Only users with **Webpage settings** may rename or remove clients, choose the WireGuard hub, and change the size of the log, because these concern all routers.
- The group read also cannot download files or router backups and cannot see WiFi passphrases, because they can hold secrets.
- A user sees what is on their routers, also the text of scripts. Do not give a login to somebody who may not see a password that is written in a script.

- **Add user:** name, password (at least 12 characters), group, webpage settings, routers.
- **Password** and **Rights** log that user out at once. The others stay logged in.
- **Remove** logs the user out at once.
- You cannot remove yourself or change your own rights.
- The **main login** is the one set on the server with `sudo -u mt-web mt-web set-login`. It always has everything and cannot be removed in the page. If you forget its password, run the command again; the other users stay. The command lists them.
- Users made with version 0.5.0 keep what they had: all routers, and the group full also the webpage settings.
- The section **Log** of this webpage has a column **User** that shows who did what, together with everything else that happened.

### Log of the users

Below the list of users, **Log of the users** shows what every user of this webpage did, newest first. Each day has its own line with the date, and every entry has the time. Only users with **Webpage settings** see it.

| Kind (**Show**) | What is in it |
|---|---|
| **Logins and logouts** | Who logged in, from which address, and who logged out. Also refused logins (the typed name is not saved, because people sometimes type their password there), and automatic logouts with the reason: not used for too long, the longest time of a login was over, password or rights changed, user removed |
| **Users and rights** | Who added, changed or removed which user. For rights: group, webpage settings and routers before → after. Also a new main login set on the server |
| **Changes on routers** | What a user changed on a router, with the old and the new value: rules, interfaces, WiFi, Basic settings, backups, RouterOS updates, restarts. Also added, changed, renamed and removed devices and clients |
| **Settings of this webpage** | Certificate and port, size of the log, OS Update, updates of this program |

- The button **Log** in the row of a user shows only this user: what they did, and what others did to them. A user that was removed stays in the choice **User** as long as the log has lines about them.
- **From** and **To** choose the days. Both days are included. **Show all** clears every choice.
- It shows the newest 300 entries that fit. Choose days to see older ones.
- The list renews itself every 10 seconds. Times are in the time zone of your computer.
- Passwords, keys and WiFi passphrases are never written into the log.
- Only changes and logins are recorded, not which pages a user looks at. The exception is a WiFi passphrase that was shown.
- When a browser is closed without **Log out**, the logout is written when the login runs out (30 minutes without use, if you did not change it). A restart of the program logs everybody out and writes no line for it.
- The lines are part of the **Log** of this webpage, which keeps the newest 1000 lines. When you have several users, choose more there (up to 10000): **Log**, **Lines kept in this page's log**. Entries from before version 0.13.0 are shown too, with the details they had then.

## Automatic backups

The server saves the settings of your routers by itself. There can be 10 automatic backups.

1. Click **Add automatic backup** and give it a **Name**.
2. **Repeat:** daily, weekly, monthly or only once. **Repeat every** 2 weeks means every second week. For weekly tick the days, for monthly type the day of the month (31 means the last day in shorter months).
3. **Time of the day:** the time of the server. The page shows what time it is there.
4. **Files and copies for each router:** tick **.rsc** (readable export), **.backup** (full copy for the same router) or both, and type how many of each the server keeps for each router.
5. **Routers:** all, also new ones, or only the ticked ones. Then **Save**.

**You should see** a card with the plan in words, the next time, and later the result of the last run. Click **Run now** once to test it.

- When a new copy is safely here, the oldest one of the same automatic backup is deleted. If a backup fails, nothing is deleted.
- Backups made by hand or before an update are never deleted by itself. Neither are the copies of an automatic backup that you removed.
- The **Log** below the cards has a line for each router: **made** or **not made**, with the reason. A router that fails is not tried again by itself. Its next try is the next time of the plan, or **Run now**.
- **Forget** empties and closes this log, and clears the last results on the cards. The backups and the timers stay, and so does the page **Log**. The next backup opens it again. The arrow at the left only closes and opens it.
- If the server was off at that time, the backup is made once as soon as it runs again.
- The files are deleted on the router after copying. RouterOS 7.13 or newer is needed for that; older versions can only hand over a small .rsc.
- The copies are under **Updates and backups**, **Saved backups**, with the mark **automatic**. The list shows the newest 15. The arrow below it shows 35 older ones with each click. They are on this server only: copy the server's data to another place too (UPDATE-BACKUP-REMOVE.md, Backup).

If the time of the server is wrong, set its time zone, for example:

```
sudo timedatectl set-timezone Europe/Ljubljana
sudo systemctl restart mt-web
```

## Security check

Click **Check** at a router, or **Check all**. The page reads the settings and shows what is weak. It never runs by itself, changes nothing and saves no result. **Forget** closes the result of one router and **Forget all** those of all routers, so that you can check again.

| Mark | Meaning |
|---|---|
| **Danger** | Open to attacks from the internet, or close to it. Fix it first |
| **Weak** | Makes an attack easier |
| **Hint** | Worth a look; it can be right in your network |
| **Good**, **Not checked** | Folded at the end. Not checked: the router does not have this setting, or the user of this page may not read it |

Every entry says why it matters and what to do, often with a link to the right section. Checked are the user admin, IP services and their default ports, what the firewall lets in from the internet, DNS over UDP and TCP from there, firewall rules in the wrong order, IPv6, TCP SynCookies, the RouterOS version, neighbor discovery, MAC access, UPnP, proxies, RoMON and SNMP.

**WinBox** has its own rule: open to every IP address of the internet is **Danger**. Open only to certain addresses is **Weak**, and the addresses are listed below it, also those of an address list. The same is shown under **Basic settings**, card **Winbox port (8291)**, for all ticked routers. Both cover IPv4 only.

It is a help and not a guarantee: conditions such as address lists (except for WinBox) and limits are not all followed. Before you change firewall rules, have a second way into the router, such as WinBox in Safe Mode.

## Export and import

**Export** makes one file with all routers: names, clients, locations, connection labels, addresses, ports, protocols, usernames, **passwords**, accepted certificate fingerprints, the WireGuard hub and the Basic settings. Not in the file: webpage users, the log and router backups.

1. Click **Export all routers**.
2. The page shows the **export key**, for example `92ZT9-NDECD-9YWZG-ST7YG-2XUFU`. It is made now and saved nowhere. Write it down or put it into your password manager, apart from the file.
3. Type the key again in **Type the export key again** and click **Export and download**. The browser saves `mt-web-overseer-routers-DATE.mtwo`.

The file is encrypted with ChaCha20-Poly1305; the key for that is made from the export key with Argon2id. Without the export key nobody can read it, also not you. A changed file is refused.

**Import** reads such a file, here or on another server:

1. Choose the file, type its export key.
2. Choose **Add and update** (routers of the file are added; one that is here already with the same address and port gets the settings and password of the file; other routers stay) or **Replace all** (all routers and clients here are replaced by the file).
3. Click **Check the file**. The page shows each router and whether it is **new** or **replaces** one. Nothing is changed yet.
4. Click **Import N routers**. Every router is asked again with the imported settings.

Routers keep their ids, so webpage users keep their ticked routers when you import on the same server. Import is refused while routers are being updated.

## OS Update

Runs commands of the server's Ubuntu from the page, and shows what they print:

| Button | Runs |
|---|---|
| Look for new packages | `sudo apt update` |
| List packages that can be updated | `apt list --upgradable` |
| Install updates | `sudo apt upgrade` (answers yes, keeps your settings files) |
| Install all updates, also ones that add or remove packages | `sudo apt full-upgrade` |
| Remove packages that are no longer needed | `sudo apt autoremove` |
| Delete downloaded package files | `sudo apt clean` |
| Look for a new Ubuntu release | `do-release-upgrade -c` |
| Upgrade to the new Ubuntu release | `sudo do-release-upgrade`, without questions |
| Restart the server | `sudo reboot` |
| Shut down the server | `sudo shutdown now` |

- The box **This server** shows the Ubuntu version, the kernel, how long it runs, the free disk space and whether a restart is needed (and for which packages).
- **Output** shows the text of the last command as it comes, and at the end whether it worked (exit code).
- Restart, shut down and a new release ask you to type the name of the server first. These and the commands that install or remove packages are refused while routers are being updated.
- After a restart, the page is back in about a minute. After a shutdown only somebody at the server can switch it on.
- **A new Ubuntu release** takes 20 to 60 minutes and restarts the server. Make a backup of the server first. If it stops halfway, the server may not start, and only SSH or a screen at the server helps. When you can, run `sudo do-release-upgrade` over SSH instead.

How it is protected: the webpage runs without special rights. It only writes the name of the command into `/var/lib/mt-web/os.request`. systemd sees that (`mt-web-os.path`) and starts `mt-web os-command` as root, which runs only the fixed command of the list above for that name, and writes the output into `/var/lib/mt-web-os`. To switch the whole feature off: `sudo systemctl disable --now mt-web-os.path`.

## About and updates

Shows the version, the owner, the license, what is new, and for users with webpage settings also updates.

1. **Check for updates** asks GitHub (`Urajmal/mt-web-overseer`) for the newest version. The server also does it by itself every hour. Only the question for the newest version is sent, nothing about you or your routers. A red dot next to **About and updates** in the menu shows that there is a newer version. Nothing is installed by itself.
2. If there is a newer version, the button **Update** appears.
3. The server downloads the package and checks its signature. Then it installs it and restarts the webpage. Log in again after about a minute.

Your routers, users, certificate and settings stay. An update is refused while routers are being updated. Make a backup before (UPDATE-BACKUP-REMOVE.md).

Until the first version is published on GitHub, the page says "none published yet".

### How it is protected

- The webpage runs without special rights and cannot install anything itself. It saves the package and asks a small helper, the systemd units `mt-web-update.path` and `mt-web-update.service`, which run as root.
- The helper installs a package only when it is signed with the owner's private release key, is `mt-web`, and is newer than the installed version. Somebody who gets into the GitHub account, but does not have the key, cannot send your server a program.
- The server needs to reach `api.github.com`, `github.com` and `release-assets.githubusercontent.com` on port 443.

To switch updates from the page off: `sudo systemctl disable --now mt-web-update.path`

### When it does not work

| You see | Do |
|---|---|
| "The installation did not start" | `systemctl status mt-web-update.path`, then `sudo systemctl enable --now mt-web-update.path` |
| "The installation failed" | `journalctl -u mt-web-update` shows the whole text of apt |
| "was installed, but it does not start" | TROUBLESHOOTING.md, "The service does not start" |
| "is not signed with the key" | Do not install this package by hand either. Ask the owner |
| "GitHub refuses more questions" | Wait an hour |

### Moving the repository on GitHub

From 0.5.1 on, the page asks `Urajmal/mt-web-overseer`. Version 0.5.0 asked `Urajmal/mt-web`. Only the owner or an admin of the repository can do this.

- If `Urajmal/mt-web` exists: rename it with `gh repo rename mt-web-overseer -R Urajmal/mt-web`. GitHub then sends git and web visitors of the old name on to the new one. Never create a new repository called `mt-web` afterwards, or that stops.
- If it does not exist: create `Urajmal/mt-web-overseer`, push the source, then publish with `bash packaging/release.sh --publish`.
- A server that still runs 0.5.0 may not find the new name by itself. Install the current version by hand once, for example `sudo apt install ./mt-web_0.20.0-1_amd64.deb`. After that, **Check for updates** works.
