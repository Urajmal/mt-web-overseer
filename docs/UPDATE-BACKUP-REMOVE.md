# Update, go back, back up, restore and remove MikroTik Web Overseer

For servers where mt-web was installed with the package (INSTALL-UBUNTU.md). Words in CAPITALS are explained there (`YOU`, `SERVER`).

| I want to | Section |
|---|---|
| install a newer version | Update |
| go back to the version I had | Go back to an older version |
| keep a copy of everything | Backup |
| move to a new server, or recover | Restore |
| remove the program, or delete everything | Remove (and UNINSTALL-UBUNTU.md) |

## Which version is installed

```
dpkg-query -W mt-web
```

**You should see** `mt-web	0.12.0-1` (name, then version).

## Update

From version 0.5.0 on, the page can do this itself: **About and updates** (USERS-AND-UPDATES.md). By hand it goes like this.

Your settings, data, login and certificate stay. The service is stopped, replaced and started again; the page is away for a few seconds.

1. **Make a backup first** (next sections). Keep the package file of the version you have now, so you can go back.
2. Wait until no routers are being updated (page "Updates and backups"). The package refuses otherwise.
3. On your PC, in PowerShell in the folder with the new file:

   ```
   scp mt-web_NEW-VERSION_amd64.deb SHA256SUMS YOU@SERVER:~/
   ```

4. On the server:

   ```
   sha256sum -c --ignore-missing SHA256SUMS
   sudo apt install ./mt-web_NEW-VERSION_amd64.deb
   ```

**You should see** `Unpacking mt-web (NEW-VERSION) over (0.12.0-1) ...`, and then the same summary as during the installation, with the address and fingerprint and **without** "No login yet".

### If it says "Routers are being updated right now"

```
Stopped: Routers are being updated right now. Wait until that is finished, or press Stop on the page "Updates and backups", then run this again
...
E: Sub-process /usr/bin/dpkg returned an error code (1)
```

Nothing was changed, and the running version keeps running. Wait until the router updates are finished, or press **Stop** on the page "Updates and backups", then run the `apt install` line again.

### If it says "THE SERVICE DOES NOT START"

The new version is installed but does not run. Your settings and data were not changed. The lines above the message show why (the last messages of the service). The message also shows the command to go back, for example:

```
mt-web: THE SERVICE DOES NOT START. The lines above show why.
Your settings and data were not changed. /usr/share/doc/mt-web/TROUBLESHOOTING.md helps with the usual causes.
To go back to the version you had before (0.12.0-1), install its package file again:
  sudo apt install --allow-downgrades ./mt-web_0.12.0-1_amd64.deb
```

Read TROUBLESHOOTING.md, "The service does not start", or go back (next section).

The package cannot put the old version back by itself, as `install.sh` does: a package cannot undo itself while it is being installed.

## Go back to an older version

You need the older package file on the server. Then:

```
sudo apt install --allow-downgrades ./mt-web_OLD-VERSION_amd64.deb
```

**You should see** `Unpacking mt-web (OLD-VERSION) over (NEW-VERSION) ...` and the usual summary.

An older version might not understand data that a newer version has already changed. If the older version does not start either, restore the backup you made before the update (Restore).

## Backup

Everything is in `/var/lib/mt-web` and `/etc/mt-web.conf`. This makes one file, with today's date in its name, that only root can read:

```
sudo sh -c 'umask 077; tar -czf /root/mt-web-backup-$(date +%F).tar.gz -C / var/lib/mt-web etc/mt-web.conf'
sudo sh -c 'ls -l /root/mt-web-backup-*.tar.gz'
```

**You should see** a line like `-rw------- 1 root root 48213 Dec 18 09:12 /root/mt-web-backup-2026-12-18.tar.gz`. The `-rw-------` means only root can read it.

The file holds the encrypted router passwords **and** the key for them, so keep it as safe as the passwords themselves. A backup is best made while no routers are being updated.

### Copy the backup to your PC

On the server, hand a copy to your own user for a moment:

```
sudo install -m 0600 -o $USER /root/mt-web-backup-$(date +%F).tar.gz ~/
```

On your PC, in PowerShell:

```
scp YOU@SERVER:~/mt-web-backup-*.tar.gz .
```

**You should see** a line that ends with `100%`. Then remove the copy in your home folder on the server:

```
rm ~/mt-web-backup-*.tar.gz
```

## Restore

On the same server or on a new one:

1. Install the package (INSTALL-UBUNTU.md, steps 1 to 5). Skip step 6: the login comes from the backup.
2. Copy the backup file to the server, into your home folder (`scp mt-web-backup-DATE.tar.gz YOU@SERVER:~/`).
3. On the server:

   ```
   sudo systemctl stop mt-web
   sudo tar -xzf ~/mt-web-backup-DATE.tar.gz -C /
   sudo chown -R mt-web:mt-web /var/lib/mt-web
   sudo systemctl start mt-web
   rm ~/mt-web-backup-DATE.tar.gz
   ```

**You should see** no messages. Then `systemctl status mt-web` shows `active (running)`, and the page opens with the old login and all routers.

The certificate is part of the backup, so the fingerprint stays the same. A new server usually has a new address: open the page with that address. If you open it with a name, add the name to `MT_WEB_HOSTS` in `/etc/mt-web.conf` and restart.

## Remove

**UNINSTALL-UBUNTU.md** explains removing step by step: what each level deletes, deleting everything for good, setups made with `install.sh`, the firewall, the routers' user `webpage`, and how to check that nothing is left. Read it before you delete data.

In short:

```
sudo apt remove mt-web
sudo apt purge mt-web
```

`remove` removes the program and keeps settings and data, so installing the package again brings everything back. `purge` also deletes the settings file `/etc/mt-web.conf`. Neither deletes the data in `/var/lib/mt-web` or the user `mt-web`.

To start again from nothing: UNINSTALL-UBUNTU.md, Part 4, then INSTALL-UBUNTU.md from step 1.
