# Uninstall MikroTik Web Overseer from Ubuntu Server

Written for Ubuntu Server 26.10, and the same on 22.04, 24.04 and 26.04 unless a step says otherwise. Words in CAPITALS are explained in INSTALL-UBUNTU.md (`YOU`, `SERVER`).

There are three levels. Choose the one you need:

| I want to | Section |
|---|---|
| stop using it for now, and keep everything for later | Part 2. Remove, keep everything |
| remove it and its settings file, but keep routers and backups | Part 3. Purge |
| delete everything for good: routers, passwords, login, backups, user | Part 4. Remove everything for good |
| remove a setup made with `install.sh` | Part 5 |
| remove it after I switched from `install.sh` to the package | Part 6 |
| clean up the firewall, files and libraries around it | Part 7 |
| clean up the routers, Cloudflare and DNS | Part 8 |
| check that nothing is left | Part 9 |
| install it again later | Part 10 |

## Part 1. Before you start

### Keep this manual open on your PC

`apt remove` deletes `/usr/share/doc/mt-web`, so this file disappears from the server in the middle. Read it on your PC (from the folder `dist`, or the PDF), or copy it to your home folder first:

```
cp /usr/share/doc/mt-web/UNINSTALL-UBUNTU.md ~/
```

### No router update may be running

Open the page **Updates and backups**. If routers are being updated, wait until it is finished, or press **Stop**. Removing the program in the middle of an update loses track of that router.

### Make a backup

Even when you want to delete everything, a backup lets you change your mind. UPDATE-BACKUP-REMOVE.md, "Backup", makes one file in `/root` and copies it to your PC. Copy it to your PC **before** Part 4: the server copy is deleted there.

### What each level deletes

| What | Where | Remove (2) | Purge (3) | Everything (4) |
|---|---|---|---|---|
| Program, service, manuals, man page | `/usr/bin/mt-web`, `/usr/lib/systemd/system/mt-web*`, `/usr/share/doc/mt-web` | deleted | deleted | deleted |
| Settings file | `/etc/mt-web.conf` | kept | deleted | deleted |
| How the last update from the page went | `/var/lib/mt-web-update` | kept | deleted | deleted |
| Output of the last OS Update command | `/var/lib/mt-web-os` | kept | deleted | deleted |
| Routers, encrypted passwords and their key, login, certificate, router backups, log | `/var/lib/mt-web` | kept | kept | deleted |
| The old `install.sh` program, after a switch | `/var/backups/mt-web-install-sh` | kept | kept | deleted |
| The user and group `mt-web` | `/etc/passwd`, `/etc/group` | kept | kept | deleted |
| Firewall rules, files in your home folder, backups in `/root`, the router users | Part 7 and 8 | kept | kept | kept, see Part 7 and 8 |

The package itself **never** deletes `/var/lib/mt-web` or the user `mt-web`. Only you can, in Part 4.

## Part 2. Remove, keep everything

Stops the service, switches it off and removes the program. Settings and data stay, so installing the package again brings everything back, with the same login, routers and certificate.

```
sudo apt remove mt-web
```

apt lists `mt-web` under the packages it will remove and asks whether to continue; press Enter (the answer `Y` is the default). **You should see**, among apt's lines:

```
mt-web: the program is removed. Your settings (/etc/mt-web.conf) and data (/var/lib/mt-web) are still there.
Install the package again to use them, or delete the settings too with: sudo apt purge mt-web
```

Check it:

```
dpkg -l mt-web | tail -1
systemctl is-active mt-web
```

**You should see** a line that starts with `rc` (removed, settings kept), and then `inactive`.

On 26.10, apt may also say that `libssl3t64` is no longer required. Leave it for now; Part 7 explains it.

## Part 3. Purge

Removes the program **and** the settings file. The data in `/var/lib/mt-web` and the user `mt-web` are **still kept**, on purpose: they hold your routers and backups. This works both on an installed package and after Part 2.

```
sudo apt purge mt-web
```

Confirm with Enter. **You should see**, among apt's lines:

```
mt-web: the settings file /etc/mt-web.conf was deleted.
Your data is kept: routers, encrypted passwords and their key, login, certificate and backups in /var/lib/mt-web, and the user mt-web.
To delete them too, for ever:

  sudo rm -r /var/lib/mt-web
  sudo userdel mt-web
```

On Ubuntu 22.04 there may also be the line `dpkg: warning: while removing mt-web, directory '/usr/lib/systemd/system' not empty so not removed`. It is harmless.

Check it:

```
dpkg -l mt-web | tail -1
ls /etc/mt-web.conf
```

**You should see** `dpkg-query: no packages found matching mt-web` (or a line starting with `un` or `pn`), and then `No such file or directory`.

## Part 4. Remove everything for good

**This cannot be undone.** It deletes all saved routers, their encrypted passwords and the key, the login and all page users, the certificate, all router backups made by the page, and the user `mt-web`. Make the backup from Part 1 first if there is any chance you need it again.

Type these lines one after the other. The lines starting with `#` are only notes; you may skip them.

```
# BEGIN remove-everything
# 1. The program, the service and the settings file.
sudo apt purge mt-web
# 2. The data, how the last update went, and the old install.sh program (if you switched).
sudo rm -rf /var/lib/mt-web /var/lib/mt-web-update /var/lib/mt-web-os /var/backups/mt-web-install-sh
sudo rm -f /etc/mt-web.conf
# 3. Any other file that still belongs to the user mt-web. This must show nothing.
sudo find / \( -path /proc -o -path /sys -o -path /run \) -prune -o -user mt-web -print
# 4. The user. Its group goes with it.
sudo userdel mt-web
# END remove-everything
```

What you should see at each step:

1. The same lines as in Part 3. If the package was purged before, apt only says that `mt-web` is not installed and removes nothing. That is fine.
2. No messages. `rm -f` and `rm -rf` are silent, also when a folder was not there.
3. **Nothing.** If it lists files, they are files you or the program put somewhere else, for example your own certificate under `/etc/mt-web`. Look at each one, delete those you do not need with `sudo rm`, and run the `find` line again before step 4. Without the user, such files would later show a number instead of an owner.
4. No messages. If it says `userdel: user 'mt-web' does not exist`, the user was already deleted.

Check that the group went with the user:

```
getent group mt-web
```

**You should see** nothing. If it prints a line starting with `mt-web:`, delete the group: `sudo groupdel mt-web`

Then do Part 7 and Part 8, and check with Part 9.

## Part 5. Installed with install.sh

If you installed with `sudo bash install.sh` and never installed the package, `apt` does not know the program. Remove it with the script, from the same source folder:

```
cd ~/mt-web
sudo bash install.sh --uninstall
```

(Use the folder you installed from, if it is not `~/mt-web`.) **You should see** `== Removing the program`, a `Removed ...` line from systemd, and at the end:

```
The program is removed. Your data and settings are still there.
To delete them too, for ever, with all saved routers and backups:

  sudo rm -r /var/lib/mt-web /etc/mt-web.conf
  sudo userdel mt-web
```

This is the same as "Remove, keep everything". If the source folder is gone, do the same by hand:

```
sudo systemctl disable --now mt-web
sudo rm -f /usr/local/bin/mt-web /usr/local/bin/mt-web.old /etc/systemd/system/mt-web.service /etc/systemd/system/mt-web.service.old
sudo systemctl daemon-reload
```

To delete everything for good, after the above (it cannot be undone, see Part 4):

```
sudo rm -rf /var/lib/mt-web
sudo rm -f /etc/mt-web.conf
sudo find / \( -path /proc -o -path /sys -o -path /run \) -prune -o -user mt-web -print
sudo userdel mt-web
getent group mt-web
```

The `find` line and `getent` must show nothing, as in Part 4.

`install.sh` also installed build tools and left the source folder and Rust's download cache. Part 7, "Only after install.sh", removes them.

## Part 6. Switched from install.sh to the package

When the package took over an `install.sh` setup, it moved the old program and service file to `/var/backups/mt-web-install-sh`. Everything else is a normal package installation, so use Part 2, 3 or 4. Part 4 already deletes `/var/backups/mt-web-install-sh`.

After Part 2 or 3, the old copy is still there. It is only the old program, without data. Delete it when you no longer want it:

```
sudo rm -r /var/backups/mt-web-install-sh
```

Then do Part 7, including "Only after install.sh" if the source folder and build tools are still on the server.

## Part 7. Clean up around it

None of these is needed for the removal. Do the ones that apply.

### Firewall (ufw)

The package never changed the firewall, but you may have allowed ports for it (INSTALL-UBUNTU.md step 7, LETS-ENCRYPT.md). Show the rules with numbers:

```
sudo ufw status numbered
```

If it says `Status: inactive`, there is nothing to do. Otherwise look for rules with port **8480** (or the port you chose) and **80**. Delete them one at a time, by number, the highest number first, because the numbers move up after each deletion:

```
sudo ufw delete NUMBER
```

ufw asks `Proceed with operation (y|n)?`; type `y`. Delete a port **80** rule only if nothing else on this server uses port 80 (another website, for example).

### Files in your home folder

The package file, `SHA256SUMS`, a copied manual and backup copies may be left in your home folder on the server:

```
ls ~/mt-web_*.deb ~/SHA256SUMS ~/UNINSTALL-UBUNTU.md ~/mt-web-backup-*.tar.gz
```

Delete the ones listed that you do not need, for example `rm ~/mt-web_*.deb ~/SHA256SUMS`. `No such file or directory` for a name means it is not there.

### Backups on the server and on your PC

```
sudo sh -c 'ls -l /root/mt-web-backup-*.tar.gz'
```

These files hold the encrypted router passwords **and** the key for them. Keep at least one copy somewhere safe if you may want the routers back; delete the rest with `sudo sh -c 'rm /root/mt-web-backup-*.tar.gz'`. Do the same with the copies on your PC (and in its recycle bin). A backup you delete is the last copy of those passwords.

### Your own certificate files

If you used your own certificate (`MT_WEB_CERT` and `MT_WEB_KEY`, or `mt-web use-cert`), the files you gave it are still where you put them, for example in `/etc/mt-web/`. The copies inside `/var/lib/mt-web/tls` were deleted with the data. Delete your files only if the certificate is not used by anything else:

```
sudo rm -r /etc/mt-web
```

### Libraries that are no longer needed

```
sudo apt autoremove
```

apt lists the packages that only mt-web needed and asks first; read the list before you confirm. On **26.10** this is usually `libssl3t64` (OpenSSL 3, from the package `openssl3`; 26.10 itself uses OpenSSL 4). On 22.04, 24.04 and 26.04 OpenSSL 3 is used by the whole system, so nothing for mt-web is listed.

### The service's messages (journal)

`journalctl -u mt-web` still shows the old messages. They are deleted by themselves as the journal grows, after some weeks. There is no way to delete only the messages of one service. Leave them.

### Only after install.sh: build tools, source folder, download cache

`install.sh` installed `rustc-1.85 cargo-1.85 gcc libc6-dev libssl-dev pkg-config`. On 26.04 and 26.10 the first two are called `rustc cargo`; write these names in the command there. Remove them only if nothing else on the server needs a compiler:

```
sudo apt remove rustc-1.85 cargo-1.85 gcc libc6-dev libssl-dev pkg-config
sudo apt autoremove
```

Read apt's list before you confirm. If it wants to remove more than these tools and their libraries, answer `n` and leave them.

The source folder (with the build in `target`) and cargo's download cache are in your home folder:

```
rm -r ~/mt-web
rm -r ~/.cargo/registry
```

(Use your source folder's name if it is not `~/mt-web`. Leave `~/.cargo` alone if you use Rust for anything else.)

## Part 8. On the routers and outside the server

The server is clean now, but the routers still trust it.

### The router user `webpage` (most important)

Every router has a user that the page logged in with (FIRST-STEPS.md step 7), usually `webpage` with the group `full`. Its password was saved on the server; remove the user on **every** router, in WinBox under System > Users, or in the terminal:

```
/user remove [find name=webpage]
```

**You should see** no message. `/user print` no longer lists `webpage`.

If you used another name for it, use that name. Do not remove your own `admin` user.

### Port forwarding on the router

If you opened the page to the internet (LETS-ENCRYPT.md), remove the forwarding rules on the router that has the public address. They have the comments from that manual:

```
/ip firewall nat remove [find comment="MikroTik Web Overseer"]
/ip firewall nat remove [find comment="Let's Encrypt check"]
```

**You should see** no message. `/ip firewall nat print` no longer lists them. If you made the address list `webpage-allowed`, remove it too: `/ip firewall address-list remove [find list=webpage-allowed]`

### Cloudflare token

If you used the DNS check, the token still works until you delete it. In the Cloudflare dashboard: **My Profile > API Tokens**, then **Delete** at the token you made for this.

### DNS name

If you made a DNS name only for this page, delete its record at your DNS provider. Otherwise it points to an address where the page no longer answers.

### Let's Encrypt

Nothing to do. The certificate simply ends after 90 days. Revoke it only if you think its key may have been stolen.

### Leave these alone

- **The certificates on the routers** (for HTTPS or API-SSL): the routers' own services use them.
- **Backup files on the routers** (`.backup`, `.rsc`): they belong to the routers and are useful without this program.

## Part 9. Check that nothing is left

These commands only read. Run them after Part 4 (and Part 5 or 6 if they applied):

```
dpkg -l mt-web | tail -1
systemctl status mt-web --no-pager | head -3
ls -d /usr/bin/mt-web /usr/local/bin/mt-web /etc/mt-web.conf /var/lib/mt-web /var/lib/mt-web-update /var/lib/mt-web-os /var/backups/mt-web-install-sh /usr/share/doc/mt-web
ls /etc/systemd/system/multi-user.target.wants/ | grep mt-web
id mt-web
getent group mt-web
sudo ss -tlnp | grep -E ':(8480|80) '
```

**You should see**, line by line:

| Command | Expected answer |
|---|---|
| `dpkg -l` | `dpkg-query: no packages found matching mt-web`, or a line starting with `un` or `pn` |
| `systemctl status` | `Unit mt-web.service could not be found.` |
| `ls -d` | `No such file or directory` for **every** name |
| `ls ... \| grep` | nothing |
| `id mt-web` | `id: 'mt-web': no such user` |
| `getent group` | nothing |
| `ss` | nothing, or only another program of yours on port 80 |

Anything else means a step was skipped. Find its part in the table at the top.

## Part 10. Install it again later

- **Data kept** (after Part 2 or 3): install the package as in INSTALL-UBUNTU.md, steps 1 to 5. The login, routers and certificate are still there, so step 6 is not needed and the browser does not warn again. After a purge (Part 3), a new settings file with the default port 8480 is written.
- **Everything deleted** (Part 4): INSTALL-UBUNTU.md from step 1, as on a new server. Then FIRST-STEPS.md, including a new user on every router.
- **From a backup**: UPDATE-BACKUP-REMOVE.md, "Restore". The routers need their user `webpage` again, with the same password as before, if you removed it in Part 8.

## First real removal: checklist

When you remove it for good for the first time, go slowly:

- [ ] No router update is running (Part 1).
- [ ] A backup is on your PC, and opens (Part 1).
- [ ] `sudo apt remove mt-web`, then `dpkg -l mt-web` shows `rc` (Part 2).
- [ ] Optional: install the package again and log in with the old login, to see that Part 2 really keeps everything. Then remove it again.
- [ ] `sudo apt purge mt-web` shows the lines of Part 3.
- [ ] The block of Part 4; the `find` line shows nothing.
- [ ] ufw rules, home folder files, `/root` backups and `apt autoremove` (Part 7).
- [ ] The user `webpage` is removed on every router, and the NAT rules (Part 8).
- [ ] Part 9 shows nothing left.
