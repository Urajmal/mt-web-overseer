# After installing: logins and users, step by step

INSTALL-UBUNTU.md ends with a running service. This manual goes on from there and sets up every login, in this order, because each one needs the one before:

1. The main login of the webpage (on the server, once).
2. More webpage users for other people (in the page).
3. A user on each router that the webpage logs in with (in WinBox), then the router itself.

Text in `grey boxes` is typed exactly as shown. Replace the words in CAPITALS:

| Word | Means | Example |
|---|---|---|
| `YOU` | your user name on the server | `ubuntu` |
| `SERVER` | the server's IP address or name | `192.168.88.20` |
| `SERVER-IP` | the server's IP address, as the router sees it | `192.168.88.20` |
| `ROUTER` | the router's IP address or name | `192.168.88.1` |

Words in **bold** are names of menu entries, buttons and fields, exactly as the page shows them.

## Step 1. What the package already made: nothing to do

The package created the Ubuntu user `mt-web`. The service runs as this user, and it owns the data folder `/var/lib/mt-web`. Do not create it by hand, and do not give it a password: nobody logs in as `mt-web`. You only use it through `sudo -u mt-web`.

Check that it is there:

```
id mt-web
```

**You should see** a line like `uid=998(mt-web) gid=998(mt-web) groups=998(mt-web)` (your numbers differ).

## Step 2. Set the main login of the webpage

Until there is a login, only the server itself can open the page, and it shows no data.

Log in to the server (`ssh YOU@SERVER`) and type:

```
sudo -u mt-web mt-web set-login
```

Choose a username, and a password of at least 12 characters. They are only for this webpage, not for the routers or for Ubuntu.

**You should see** (the password is not shown while you type it):

```
Choose the login of the web page.
Username: admin
Password (at least 12 characters, not shown):
The same password again:
Login saved. Whoever was logged in with it has to log in again.
If this was the first login, restart the web page so that other computers can open it.
```

Then restart the service, so that other computers may open the page:

```
sudo systemctl restart mt-web
```

**You should see** nothing. No message means it worked.

Good to know:

- The password is stored only as a hash (Argon2id), in `/var/lib/mt-web`. Nobody can read it back.
- The main login is always in the group full and cannot be removed in the page, so you can always get in.
- If the passwords were not the same, it says `The passwords are not the same. Nothing was changed`. Run the command again.

## Step 3. Log in from your PC

In Edge or Chrome, open the **Address** the package printed while installing, for example `https://192.168.88.20:8480`. If you no longer have it: it is `https://SERVER:8480`, with the port from `MT_WEB_PORT` in `/etc/mt-web.conf` if you changed it.

The first time, the browser warns "Your connection isn't private", because the certificate was made by the server itself. Compare the fingerprint first, as in INSTALL-UBUNTU.md, step 8. The server shows it with:

```
sudo -u mt-web mt-web fingerprint
```

**You should see** the login page of **MikroTik Web Overseer**. Log in with the username and password from step 2. The top of the menu shows your name, and the block **This webpage** at the end of the menu has, among others, **Automatic backups**, **Security check**, **Webpage users** and **About and updates**.

## Step 4. Add a webpage user for another person

Give every person their own login. Then the log shows who did what, and you can remove one person without changing the password of the others.

1. In the menu, under **This webpage**, click **Webpage users**.
2. Click **Add user**. A window **Add a webpage user** opens.
3. Fill in:
   - **Username**: for example `robert`.
   - **Password**: at least 12 characters. Type it once more in **The same password again**.
   - The group: **Read** or **Full** (see the table below). New users start with **Read**.
   - With the group full only: the switch **Webpage settings**. Leave it off, unless this person may also manage users, the certificate, export and import, OS Update and program updates. With it on, the person gets all routers.
   - Under **Routers this user may use**, tick the routers. The routers are grouped by client and location: a tick at a client or a location ticks all its routers.
4. Click **Add user**.

**You should see** the message **User added**, and a new row in the table with the name, the group and the routers, for example `2 of 6: Office, Branch`.

A new user gets **no router by itself**. If you tick none, the page says **No router is ticked**: the person can log in, but sees nothing until you give them routers.

| Group | May, for the ticked routers |
|---|---|
| **Full** | See and change: settings, updates, backups and downloads, add routers. A router this person adds is given to them |
| **Read** | See and reload the data, test connections, check whether RouterOS updates exist, read the log of these routers. Change nothing. No downloads of files and backups, no WiFi passphrases |
| **Full** with **Webpage settings** | Everything, the same as the main login: all routers, also new ones, and the sections of This webpage |

Example: Robert may administer two routers of one client. Add him with **Full**, switch **Webpage settings** off and tick only these two routers. Jan may only look at one location: add him with **Read** and tick that location.

A user sees what is on their routers, also the text of scripts. Do not give a login to somebody who may not see a password that is written in a script.

Tell the person the address of the page, the fingerprint (step 3) and their password. They log in on the same login page.

## Step 5. Change or remove a webpage user

All of this is on the page **Webpage users**, in the row of the user:

| To | Click | What happens |
|---|---|---|
| Set a new password | **Password**, type it twice, **Set password** | That user is logged out and needs the new password. **Password changed** |
| Change the group, the webpage settings or the routers | **Rights**, change, **Save** | That user is logged out and can log in again at once. **Rights changed** |
| Remove the user | the bin icon, then **Remove user** | That user is logged out at once and can no longer open the page. Nothing changes on the routers. **User removed** |
| See what the user did | **Log** | The section **Log of the users** below shows only this user, day by day: logins, logouts, changes. More in USERS-AND-UPDATES.md |

- You cannot remove yourself or change your own rights. Those buttons are not shown in your own row (it has the badge **you**).
- The main login has the badge **main login**. It always has everything and cannot be removed in the page. Change its password on the server (step 6).
- Users made with version 0.5.0 keep what they had: all routers, and the group full also the webpage settings, until you change them with **Rights**.

## Step 6. Forgot the main password

On the server, run the same two commands as in step 2:

```
sudo -u mt-web mt-web set-login
sudo systemctl restart mt-web
```

You may keep the username or choose a new one. The webpage users from step 4 stay, and the command lists them:

```
These users were added in the page and can still log in: ana
```

A webpage user who forgot their password asks somebody with the group full to set a new one (step 5).

## Step 7. Create the user on the router

The webpage logs in to each router with a user of that router. Make one user for it on every router, and do not use your own `admin` user: then the router's log shows what the webpage did, and you can switch it off alone.

In WinBox, open New Terminal on the router and type (replace `SERVER-IP` and the password):

```
/user add name=webpage group=full address=SERVER-IP password=CHOOSE-A-PASSWORD
```

- `group=full` is needed: backups, updates, restarts and users need nearly every right.
- `address=SERVER-IP` lets this user log in only from the server.
- The service the webpage uses must be on and allow the server. For a first test over your LAN or a tunnel, plain HTTP (RouterOS 7) or API (RouterOS 6 and 7) is enough. Step 9 makes it encrypted.

**You should see** no message. `/user print` lists the new user `webpage` with the group `full`.

Which service for which RouterOS:

| Protocol in the page | RouterOS | Service on the router | Encrypted |
|---|---|---|---|
| HTTPS (REST) | 7.1 and newer | `www-ssl`, port 443 | yes |
| API-SSL | 6 and 7 | `api-ssl`, port 8729 | yes |
| HTTP (REST) | 7.1 and newer | `www`, port 80 | no |
| API | 6 and 7 | `api`, port 8728 | no |

## Step 8. Add the router to the page

Start with one unimportant router. Everything was tested only against simulated routers.

1. In the menu, click **Overview**, then **Add device**.
2. Fill in:
   - **Device name**: any name, for example `Office`. Empty uses the address.
   - **Client**: the customer or place the router belongs to. A new name adds a new client.
   - **Device type**: **Router**, **Access point** or **Switch**. You can filter by it at the top of the page.
   - **Connection label** (optional): how the server reaches it, for example `LAN`, `WireGuard` or `Public IP or Cloud address`. With `WireGuard` in it, the card gets the mark **WG**, and the page warns before changes that could end the tunnel.
   - **Protocol** and **Port**: from the table in step 7. The port changes with the protocol.
   - **IP address or host name**: `ROUTER`.
   - **Router username** and **Password**: the user from step 7.
3. Click **Test connection**.
   - Over an encrypted protocol, the first connection shows **Is this your router?** and a SHA-256 fingerprint. Compare it with the certificate under System > Certificates in WinBox. The password has not been sent yet. Only when it is the same, click **It matches, accept it**.
   - Over HTTP or API, a yellow box says **This connection is not encrypted.** Use that only on a network you trust or inside a tunnel.
4. **You should see** `Connected to NAME, RouterOS VERSION`. Click **Save**.

**You should see** the message **Device saved**, and the router's card on the **Overview** with its name, RouterOS version and figures.

If **Test connection** fails, TROUBLESHOOTING.md and the error text say why. The most common causes: the service is off or limited to another address, the router's firewall blocks the server, or a wrong password.

## Step 9. Make the connection encrypted

If you added the router with HTTP or API, open its card and press **Enable HTTPS** (or **Enable API-SSL** for API). The page makes the certificates on the router, limits the service to the same addresses, checks the new connection and switches to it. Then it turns off the service without encryption (HTTP or API) on the router. Other programs that use it lose their connection.

To do it by hand in WinBox instead, README.md, section "Which protocol for a router", has the commands.

**You should see** the card without the badge **not encrypted**.

## Step 10. Change settings, and see the WireGuard connections

Every change shows the old and new values first and is sent only after a second click. There is no automatic undo: for risky work use WinBox with Safe Mode.

- **Routes**: menu **DHCP, DNS & Routes**, tab **Routes**, blue button "Add route". Fill in **Destination** and **Gateway**. Routes marked **dynamic** belong to the router and have no buttons.
- **NAT rules**: menu **Firewall**, tab **NAT**, blue button **New NAT Rule**. The arrows move a rule up or down, because the router checks rules from top to bottom.
- **WireGuard interfaces**: menu **WireGuard**, tab **WireGuard**. It shows the port, MTU, tunnel address and public key on each router. The router makes the keys of a new interface itself. Then give the interface an IP address under **Addresses**.
- **Peers** of WireGuard: menu **WireGuard**, tab **Peers**. A green line is connected: its last handshake is at most 3 minutes old. A white line is not. A peer without a **Keepalive** turns white when it has nothing to send, so set `25s` on the side that should stay connected.
- **Registered devices**, who is connected over WiFi now: menu **WiFi and LTE**, tab **Registered devices**. Every router has a table of its own, with its name above it: interface, SSID, MAC address, signal, band, uptime, rates and traffic. The columns are at the same place in all of them. A signal closer to 0 is better: -50 dBm is strong, -80 dBm is weak. **Sent** and **Received** are seen from the router. The list is refreshed every 20 seconds. Routers without WiFi are left out.
- **IP services**: menu **Basic settings**, tick a router. The table shows each service with its status, a green **On** or a red **Off**. Of the two square buttons, the tick enables and the cross disables, and the coloured one can be clicked. The service that this page uses stays on.
- **Identity**, **LEDs**, **NTP client**, **Logging**, **Cloud** and **RoMON**: the other tables of **Basic settings**. Each shows what the ticked routers have now. For a new name, type it into the line of the router and click the arrow at its right.
- **Users** of a router: menu **Users**. The tab **Create & Edit Users** has the users, **Create & Edit Groups** their rights, and **Active Users** who is logged in now. The buttons are at the left of each line. The user that this page logs in with cannot be disabled or removed. For logins of this webpage, see step 4: that is **Webpage users**.
- **Push admin user**, the same new user on several routers: menu **Users**, tab **Push admin user**. Tick the routers, enter the **Username**, set the **Password length** with the slider, and click the blue button. The user gets the group full, and a different password on every router. Click **Copy list** right away and keep the list in your password manager: the passwords are shown only once. A router that already has this user is skipped.
- **Replace admin user**, a new login for this page in place of `admin`: menu **Users**, the red tab **Replace admin user**. **This can lock you out**, so read the red card, keep WinBox open on the router, and begin with one router.
  1. Tick the router, enter a new **Username** (not `admin`), set the **Password length**, and click **Replace login**. Tick the box in the question and confirm.
  2. **You should see** the mark **login works**, and the new password. The page made the user, tested its login and only then changed its own **Device settings**.
  3. Copy the password into your password manager right away. It is shown only once.
  4. Log in with it in WinBox. Only when that works, disable the old user: tab **Create & Edit Users**.

  If the mark is **failed**, the page still uses the old login. If it is **unknown**, save the password that is shown and look under **Create & Edit Users** whether the new user is there.
- **Arnes DNS**: menu **DHCP, DNS & Routes**, tab **DNS**, button **Edit** of a router, then **Apply Arnes DNS Servers**. Use **Add another** for your own servers. Then **Review change**.
- **Static addresses** of the DNS server: the same **Edit** window shows them, below **Answer requests from the network**. They are only shown; change them in WinBox under IP > DNS > Static.
- **Block DNS from the internet**: menu **Basic settings**. Tick the routers and click the arrow. It needs the interface list WAN on the router, with the internet interface in it. The status is a green **On** as soon as a firewall rule of the router drops UDP port 53, also when your own rule names ether1 or a PPPoe connection instead of WAN.
- **Winbox port (8291)**: menu **Basic settings**. Tick the routers to see from which addresses on the internet WinBox can be reached. If it says **Open to all**, limit it to your own addresses, or use WinBox only through WireGuard. To see whose address it is, click the pencil beside it, enter a **Name** and click **Save name**. The name is then shown for every router. It is kept on this server, not on the routers.
- **Upload** a file: menu **Files**, tab **Upload**. Choose the router, click **Choose file**, then the blue button. A file that is already on the router is never replaced.
- **Online** and **Offline**: menu **Overview**, beside the search. They show only the routers that answer, or only those that do not. Both follow the filters at the top right. Click the same button again to see all routers.
- **Needs update**: menu **Updates and backups**. It shows only the routers with a new RouterOS or firmware. Click it again to see all routers.
- **Saved backups**: at the end of the same page. It shows the newest 15. The arrow below the list shows 35 older ones.

When a router has moved to WireGuard, open its **Device settings**, enter its tunnel address and put `WireGuard` into **Connection label**. Until you do, the page keeps using the old address, and the card has no mark **WG**.

## Checklist

- [ ] `id mt-web` shows the user (step 1). You did not create it.
- [ ] `set-login` said `Login saved`, and the service was restarted (step 2).
- [ ] The page opens from your PC, and the fingerprint matched (step 3).
- [ ] Every person has their own webpage user, with **Read** unless they must change things (step 4).
- [ ] You know how to set a new main password (step 6).
- [ ] Each router has its own user `webpage`, limited to the server's address (step 7).
- [ ] The first router shows its card on the **Overview** (step 8), over an encrypted connection (step 9).
- [ ] Routers reached through WireGuard have the mark **WG** (step 10).
- [ ] Make your first backup of the server (UPDATE-BACKUP-REMOVE.md, "Backup").

More about webpage users and updates from the page: USERS-AND-UPDATES.md.
