# Install MikroTik Web Overseer on Ubuntu Server, step by step

This takes about ten minutes. At the end the page opens from your PC, with your own login.

- After installing, the logins and users step by step: **FIRST-STEPS.md**
- Updating, going back and backup: **UPDATE-BACKUP-REMOVE.md**
- Removing it again, or deleting everything: **UNINSTALL-UBUNTU.md**
- When something does not work: **TROUBLESHOOTING.md**
- Already installed with `install.sh`? Read "Switching from install.sh" at the end first.

Text in `grey boxes` is typed exactly as shown. Replace the words in CAPITALS:

| Word | Means | Example |
|---|---|---|
| `YOU` | your user name on the server | `ubuntu` |
| `SERVER` | the server's IP address or name | `192.168.88.20` |

## What you need

- A server with **Ubuntu Server 22.04, 24.04, 26.04 or 26.10**, on a normal Intel or AMD processor (amd64).
- A user on the server that may use `sudo`, and SSH access to it.
- A PC with Windows 10 or 11. PowerShell and `ssh`/`scp` are built in.
- From the folder `dist`: the file **`mt-web_0.10.0-1_amd64.deb`** and the file **`SHA256SUMS`**.

No Rust and no build is needed on the server for this package, and on 22.04, 24.04 and 26.04 no internet access. On **26.10** apt also downloads the small package `libssl3t64` (OpenSSL 3), because 26.10 itself uses OpenSSL 4. It is in Ubuntu's normal package sources.

## Step 1. Copy the package to the server

On your PC, open the folder `dist` in File Explorer. Click the address bar, type `powershell` and press Enter. A PowerShell window opens in that folder. Type:

```
scp mt-web_0.10.0-1_amd64.deb SHA256SUMS YOU@SERVER:~/
```

The first time, ssh asks `Are you sure you want to continue connecting (yes/no/[fingerprint])?`. Type `yes`. Then type your server password.

**You should see** two lines that end with `100%`:

```
mt-web_0.10.0-1_amd64.deb                      100% 1397KB  ...
SHA256SUMS                                    100%   91    ...
```

## Step 2. Log in to the server

In the same PowerShell window:

```
ssh YOU@SERVER
```

**You should see** the Ubuntu welcome text and a prompt like `YOU@server:~$`. Every following command is typed there, on the server.

Check the Ubuntu version and the processor type:

```
. /etc/os-release; echo $PRETTY_NAME; dpkg --print-architecture
```

**You should see** `Ubuntu 22.04.x LTS`, `Ubuntu 24.04.x LTS`, `Ubuntu 26.04.x LTS` or `Ubuntu 26.10`, then `amd64`.
If the second line says `arm64`, this package does not fit. Use `install.sh` from the source folder instead (README.md, "Install").

## Step 3. Check that the file arrived complete

```
sha256sum -c --ignore-missing SHA256SUMS
```

**You should see:**

```
mt-web_0.10.0-1_amd64.deb: OK
```

If it says `FAILED`, copy the file again (step 1). `--ignore-missing` is there because SHA256SUMS also lists the manual and the license files, which you did not copy. If it says `no file was verified`, the package is not in this folder.

## Step 4. Install the package

```
sudo apt install ./mt-web_0.10.0-1_amd64.deb
```

The `./` in front is needed. Without it, apt looks for the name on the internet and does not find it.
apt shows `The following NEW packages will be installed: mt-web`. If it asks `Do you want to continue? [Y/n]`, press Enter.

**You should see**, near the end (your address, fingerprint and LAN are different):

```
Setting up mt-web (0.10.0-1) ...
mt-web: wrote the settings file /etc/mt-web.conf
Created symlink /etc/systemd/system/multi-user.target.wants/mt-web.service → /usr/lib/systemd/system/mt-web.service.
Created symlink /etc/systemd/system/multi-user.target.wants/mt-web-update.path → /usr/lib/systemd/system/mt-web-update.path.
Created symlink /etc/systemd/system/multi-user.target.wants/mt-web-os.path → /usr/lib/systemd/system/mt-web-os.path.

MikroTik Web Overseer 0.10.0-1
Address:     https://192.168.88.20:8480
Fingerprint: 1d6f9326accc80093215cacb4de247c4d01c17104b8e1f5425fbe71a7b9984de
The browser warns once, because the certificate is self-signed. Compare this SHA-256 fingerprint before you continue.

No login yet. Until you set one, only this server itself can open the page. Set it now:

  sudo -u mt-web mt-web set-login
  sudo systemctl restart mt-web

The firewall was not changed. If ufw is on, this command allows only your LAN:

  sudo ufw allow from 192.168.88.0/24 to any port 8480 proto tcp

State:   systemctl status mt-web
Log:     journalctl -u mt-web
Manual:  /usr/share/doc/mt-web/INSTALL-UBUNTU.md
```

Write down the **Address**, the **Fingerprint** and the **ufw line**. You need them in steps 6 and 7.

Good to know:

- A line `N: Download is performed unsandboxed as root as file ... couldn't be accessed by user '_apt'` is normal when the file is in your home folder. It is not an error.
- The package created the user `mt-web` (the service runs as this user), the folder `/var/lib/mt-web` for the data, and the settings file `/etc/mt-web.conf`. It switched the service on, so it also starts after every reboot.
- The package never asks questions and never changes the firewall.

## Step 5. Check that the service runs

```
systemctl status mt-web
```

**You should see** a green line:

```
     Active: active (running) since ...
```

Press `q` to get the prompt back. If it says `failed` or `activating (auto-restart)`, see TROUBLESHOOTING.md, "The service does not start".

## Step 6. Set the login of the page

Choose a username and a password of at least 12 characters. They are only for this page, not for the routers.

```
sudo -u mt-web mt-web set-login
```

**You should see** questions. The password is not shown while you type it:

```
Choose the login of the web page.
Username: admin
Password (at least 12 characters, not shown):
The same password again:
Login saved. Whoever was logged in with it has to log in again.
If this was the first login, restart the web page so that other computers can open it.
```

Then restart, so that other computers may open the page:

```
sudo systemctl restart mt-web
```

**You should see** nothing (no message means it worked).

The password is stored only as a hash (Argon2id). To change it later, run the same two commands again.

More people, their groups, and the user on each router: **FIRST-STEPS.md** goes on from here, step by step.

## Step 7. Allow your LAN through the firewall (only if ufw is on)

```
sudo ufw status
```

- **You see `Status: inactive`:** nothing to do. Go to step 8.
- **You see `Status: active`:** run the ufw line from step 4, for example:

  ```
  sudo ufw allow from 192.168.88.0/24 to any port 8480 proto tcp
  ```

  **You should see** `Rule added`.

For a VPN, run it once more with the address range of the VPN. **Do not forward port 8480 from the internet.** Use the VPN.

## Step 8. Open the page from your PC

In Edge or Chrome on your PC, open the **Address** from step 4, for example `https://192.168.88.20:8480`.

The browser warns **once**: "Your connection isn't private". This is expected, because the certificate was made by the server itself. Before you continue, check that you really reached your server:

1. Click **Not secure** (left of the address), then **Your connection to this site isn't secure**, then the certificate icon.
2. In the window that opens, find **SHA-256 Fingerprint** (Edge/Chrome: tab "General" or "Details"). It is shown in capitals and in pairs, for example `1D 6F 93 26 ...`. The exact place differs a little between browser versions.
3. Compare it with the **Fingerprint** from step 4. It is the same text, only in small letters and without spaces. If you no longer have it, run on the server:

   ```
   sudo -u mt-web mt-web fingerprint
   ```

4. **Same:** close the window, click **Advanced**, then **Continue to ... (unsafe)**.
   **Different:** stop. You are not talking to your server. See TROUBLESHOOTING.md.

**You should see** the login page of **MikroTik Web Overseer**. Log in with the username and password from step 6.

## Step 9. Add your first router

Start with one unimportant router. Everything was tested only against simulated routers.

1. Prepare the router: a user and, for an encrypted connection, a certificate. FIRST-STEPS.md, steps 7 to 9, shows each click. README.md, section "Which protocol for a router", has the RouterOS commands. On the server the README is at `/usr/share/doc/mt-web/README.md`.
2. On the page, add a client and a device with the router's address, user and password, and press **Test**.
3. The first connection shows the fingerprint of the router's certificate. Compare it with the one under System > Certificates in WinBox before you accept it. The password is sent only after that.

**You should see** the router's card with its name, version and figures.

## First-time checklist

Tick these on the first real server:

- [ ] `systemctl status mt-web` says `active (running)` (step 5).
- [ ] After `set-login` and the restart, the page opens from your PC, and the fingerprint in the browser matches (steps 6 to 8).
- [ ] Run step 4 again with the same file: the login and the settings stay, and no "No login yet" appears.
- [ ] Reboot the server (`sudo reboot`), wait a minute: the page opens again.
- [ ] Make your first backup (UPDATE-BACKUP-REMOVE.md, "Backup").
- [ ] On a server that used `install.sh` before: the router list, login and certificate are still there after the switch (next section).

## Switching from install.sh

If mt-web was installed with `sudo bash install.sh` before, install the package exactly as in steps 1 to 5. Step 6 is not needed: your login stays.

The package notices the old setup and takes it over:

- Your **settings** (`/etc/mt-web.conf`), **data** (`/var/lib/mt-web`: routers, passwords, key, login, certificate, backups) and the **user** `mt-web` stay and are used by the package.
- The old program `/usr/local/bin/mt-web` and the old service file `/etc/systemd/system/mt-web.service` are **moved** to `/var/backups/mt-web-install-sh/`. They are not deleted. They would otherwise hide the package's own files.
- It refuses while routers are being updated, like `install.sh`.

**You should see**, before the unpacking:

```
mt-web: found a setup made by install.sh. Its settings, data and login are kept and used by this package.
mt-web: the old program and service file were moved to /var/backups/mt-web-install-sh
```

and afterwards the same summary as in step 4, without "No login yet". The fingerprint is the same as before, so the browser does not warn again.

After the switch:

- If your terminal says `/usr/local/bin/mt-web: No such file or directory`, the shell still remembers the old place. Type `hash -r` or log in again.
- From now on, update with the package (UPDATE-BACKUP-REMOVE.md), not with `install.sh`. Do not run both.
- When everything works, you may delete the moved files: `sudo rm -r /var/backups/mt-web-install-sh`

## Where everything is

| What | Where |
|---|---|
| Program | `/usr/bin/mt-web` |
| Service | `mt-web` (`/usr/lib/systemd/system/mt-web.service`) |
| Settings | `/etc/mt-web.conf`. After a change: `sudo systemctl restart mt-web` |
| Data | `/var/lib/mt-web`, readable only by the user `mt-web` |
| Messages of the service | `journalctl -u mt-web` |
| Manuals and README | `/usr/share/doc/mt-web/` |
| Help for the program | `mt-web --help` and `man mt-web` |

LETS-ENCRYPT.md explains the trusted certificate and opening the page to the internet.
README.md explains every setting, your own certificate (`use-cert`) and the protocols for routers.
