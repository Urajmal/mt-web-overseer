# Features of mt-overseer

Every feature of mt-overseer 0.4.0, and of its finished local branches, with its place in this webpage. The list was made from its `CLAUDE.md`, its manual and the buttons in its source.

"Done" means built and tested against simulated routers. Nothing was tried on a real router.

## Clients and devices

| Feature | State | Where, or why not |
|---|---|---|
| Clients with their own devices, add, rename, delete | done | Overview; rename and remove a client in its List. A new client is made by typing its name in the device form |
| Number of devices per client | done | Next to the client's name in the List |
| Device with name, address, protocol, port, user, password, connection label | done | Device settings, with a location in addition |
| REST over HTTPS and HTTP, API and API-SSL, RouterOS 6 and 7 | done | Device settings |
| Passwords kept out of the data file | done differently | Encrypted in `devices.json` with a key in `secret.key`, because Ubuntu has no Credential Manager |
| Empty password keeps the saved one | done | Except when the address changes, then it must be typed again |
| Connect: identity, version, board, uptime | done | Card and router page |
| Cloud address and Public IP of the router (IP Cloud) on the card (new in 0.5.3) | done | Overview card and router page, after RouterOS. `off` when DDNS is off, `not yet` while the router waits for its name. Also found by the Overview search |
| Test all, Test selected | done | Overview |
| Connected device next to the client's name | not applicable | Every card shows its own state all the time |
| Button to enable HTTPS or API-SSL, with certificate and address limit | done | Router page of an unencrypted router |
| Plain `www` off after HTTPS works | done | Same button |
| Connect with Winbox, Winbox path | not applicable | A webpage cannot start a program. **Copy address** replaces it, as you asked |

## WiFi and LTE

| Feature | State | Where, or why not |
|---|---|---|
| Both packages, `wifi` and `wireless` | done | WiFi and LTE |
| Band, standard, width, mode, authentication | done | WiFi, read only as in mt-overseer |
| Change SSID, country, enabled | done | Edit and Disable on each row, with a confirmation |
| Country list | done differently | A text field with suggestions, so every country can be typed as RouterOS spells it |
| Virtual interfaces take band and state from their master | done | WiFi |
| Passphrase window: current one, where it is set, who shares it, new one | done | Button Passphrase. Showing it is logged, the passphrase never |
| Devices connected over WiFi, a table for each router | done (0.15.0) | WiFi and LTE, tab **Registered devices**. Only shown, refreshed every 20 seconds |
| Read selected devices only | done differently | The device, client and device type lists at the top choose what is read |
| LTE: band, uptime, RSSI, RSRQ, RI | done | LTE, with RSRP, SINR, operator and technology in addition |

## Basic settings

| Feature | State | Where, or why not |
|---|---|---|
| NTP client, Reset drift | done | Basic settings. Reset drift needs version 7 |
| Cloud on or off, interval, Update time, DNS name | done (Enable and Disable since 0.10.0) | Basic settings. Enable also runs Force Update, Disable removes the interval |
| Turn IP services on and off, never the one in use off | done (on since 0.10.0) | Basic settings, a table with the status On or Off and both buttons, the usable one highlighted (0.12.0). The encrypted ones get a certificate |
| reverse-proxy on and off | done (0.16.0) | Basic settings, IP services. Not while another service has its port |
| Block DNS from the internet, UDP and TCP | done (0.16.0) | Basic settings. At the top of the input rules, never twice |
| TCP SynCookies on and off | done (0.10.0) | Basic settings |
| Logging | done | Basic settings |
| SI address-list script with weekly job, editable | done (editable since 0.10.0) | Basic settings |
| User with group full, own login skipped | moved (0.13.0) | The card User is gone. Users are added in the section **Users**, on several routers at once with **Push admin user** (0.14.0) |
| Identity of a router | done (0.13.0) | Basic settings, one line for each ticked router |
| All LEDs off and on | done (0.13.0) | Basic settings |
| One table for each setting, with its state now and the same columns everywhere | done (0.13.0) | Basic settings. The SI address list stays a card |
| RoMON on and off | done | Basic settings |
| Push, Push all, several ticked devices | done | Basic settings, after a confirmation that lists the routers. Enable and Disable run without one |
| Form is remembered | done | Without a password since 0.13.0 |
| Feedback box, Clear | done differently | A result table below the form. It is gone after leaving the page, the log keeps everything |

## Updates and backups

| Feature | State | Where, or why not |
|---|---|---|
| Table of all devices with RouterOS and firmware | done | Updates and backups, and as labels on each card |
| Check, Check all, Check shown, 10 at a time | done | "Check all" follows the filters. Also once a day by itself |
| Version from MikroTik's website when the router cannot check | done | The reason is shown |
| Results kept after a restart | done | `state.json` |
| Install, Firmware, with confirmation | done | Updates and backups |
| Same major version only | done | Refused for 6 to 7 in the plan and again before the download |
| RSC and BACKUP, `flash/` folder, copy from 7.13 on, size check | done | Updates and backups |
| Age of the last backup | done | Card and table. Counts BACKUP and RSC, mt-overseer counts only BACKUP |
| Backups folder button | not applicable | The files are on the server. The page shows the folder and has a download and a remove button for each file |
| Automatic backup before an update (branch) | done | Both files. Without "update anyway" |
| Bulk update: test first, hub last, stop at a failure, Stop button (branch) | done | Update selected |
| After a restart of the server during a bulk update | done differently | Not continued, no Resume. Counts of updated, failed, unknown and not started, the current version on failed rows, a notice on the Overview until Dismiss |
| Updates and backups marked and at the top of the menu (new in 0.3.0) | done | Marked block above Overview, amber count of all routers with updates (whatever the filters show since 0.13.0), first chip on a phone, first tile on a router page |

## Log and program

| Feature | State | Where, or why not |
|---|---|---|
| Log of actions and errors, search | done | Log. 1,000 lines like mt-overseer, or 2,000, 3,000, 5,000 or 10,000 chosen on the Log page |
| Open the log file, Copy all | done differently (0.10.0) | **Log**, the download button saves the last 1000 lines as a text file |
| Update of the program itself, check at start | not applicable | `install.sh` updates it. Nothing is loaded from the internet by itself |
| Version circle | not applicable | Belongs to that |
| Settings window: About, data locations | done differently | README.md and the settings file `/etc/mt-web.conf` |
| Exit, window size, column widths | not applicable | The browser does this. **Log out** is there |
| Theme | done | Light and dark |

## Certificates (new in 0.3.0)

| Feature | State | Where, or why not |
|---|---|---|
| Your own certificate for this webpage | done (0.2.0) | `mt-web use-cert` |
| Webpage users with the groups full and read | done (0.5.0) | **Webpage users** |
| Webpage users only for chosen routers, and the switch Webpage settings | done (0.7.0) | **Webpage users**, **Rights**. A new user gets no router by itself |
| Log of what each webpage user did, by day: logins, logouts, users and rights, changes on routers | done (0.12.1) | **Webpage users**, **Log of the users**, and the button **Log** at each user |
| Export and import of all routers with passwords, encrypted | done (0.7.0) | **Export and import**. Key made at the export, asked at the import |
| OS Update: apt, new Ubuntu release, restart and shutdown of the server | done (0.7.0) | **OS Update**. Only with the Ubuntu package (helper mt-web-os.path) |
| Small, medium and large cards, and a list of routers | done (0.7.0) | **Overview**, the buttons beside the search |
| Cards that fill the window, Rename and Remove on every card, red number for routers that cannot be reached | done (0.8.0) | **Overview**, and the menu entry Overview |
| Restart and Shutdown of a router | done (0.9.0) | **Overview** cards, List and router page, after a question |
| Cards of equal size, menu that folds to icons, closer lines | done (0.9.0) | Everywhere |
| Menu slides when it folds and opens, one text size and closer lines on three more pages | done (0.9.1) | **Basic settings**, **Webpage certificate**, **Export and import** |
| Device type (Router, Access point, Switch) with its own filter, equal names as one entry in the device filter | done (0.9.0) | **Device settings**, and the filters at the top |
| Warnings before changes on routers reached through WireGuard | done (0.9.0) | Every confirmation. By the connection label |
| Delete files on a router, remove saved backups from the server | done (0.9.0) | **Files**, and **Updates and backups** |
| Upload a file to a router | done (0.13.0) | **Files**, tab **Upload**. Compared afterwards, never replaces a file |
| Users, groups and logins of the routers | done (0.13.0) | **Users**. RouterOS cannot disable groups; logins can only be ended |
| New user of the group full on several routers, with a generated password for each | done (0.14.0) | **Users**, tab **Push admin user**. Existing users are skipped |
| Show only routers that need an update | done (0.14.0) | **Updates and backups**, the button **Needs update** |
| New login of this page on a router, tested before it is used | done (0.16.0) | **Users**, tab **Replace admin user**. The old user stays |
| Thin line between the locations of a client | done (0.16.0) | On the pages about interfaces, addresses, routes, WireGuard, scripts, users and files |
| Arnes DNS servers with one button | done (0.16.0) | **DHCP, DNS & Routes**, tab **DNS**, Edit |
| Column Location | done (0.14.0) | All tables about several routers |
| A table of its own for each client | done (0.14.1) | All tables about several routers. The name of the client is above the table, and all tables of a page have the same columns (0.17.0) |
| Automatic backups by day, week or month, with a number of copies for each router | done (0.17.0) | **Automatic backups**. At most 10. Only their own oldest copies are deleted |
| Log of the automatic backups, made or not made for each router | done (0.18.0) | **Automatic backups**, below the timers. **Forget** empties and closes it. A failed backup is not repeated by itself |
| Security check of a router | done (0.17.0) | **Security check**. Only with a button, changes nothing. **Forget** closes a result (0.18.0) |
| Who on the internet reaches WinBox, with the entries of address lists | done (0.19.0) | **Security check**, and **Basic settings**, card **Winbox port (8291)**. IPv4, only shown |
| Names for the addresses that reach WinBox, in a table | done (0.20.0) | **Basic settings**, card **Winbox port (8291)**. Kept on the server only |
| Static DNS entries | done (0.20.0) | **DHCP, DNS & Routes**, tab **DNS**, **Edit**. Only shown |
| Coloured first line in tables | done (0.18.0) | All tables about routers, Updates and backups, Log, Webpage users |
| Newest 15 saved backups, older ones behind an arrow | done (0.18.0) | **Updates and backups**, 35 more with each click |
| Firewall address lists | done (0.9.0) | **Firewall**, tab **Address lists** |
| NAT rules: add, edit, move, disable, remove | done (0.11.0, only shown in 0.10.0) | **Firewall**, tab **NAT** |
| Routes: add, edit, disable, remove | done (0.11.0, only shown in 0.10.0) | **DHCP, DNS & Routes**, tab **Routes** |
| DHCP client, only shown | done (0.10.0) | **DHCP, DNS & Routes** |
| WireGuard interfaces and peers, connected peers in green | done (0.11.0) | **WireGuard**. Keys are never shown |
| Show only online or only offline routers | done (0.12.0) | **Overview**, the buttons **Online** and **Offline** beside the search |
| Mark WG on routers reached through WireGuard | done (0.11.0) | **Overview**. By the connection label |
| Resources of every router | done (0.10.0) | **Resources** |
| Scripts and scheduled jobs in one section | done (0.10.0) | **Scripts & Scheduler** |
| Hourly look for a new version, with a red dot in the menu | done (0.16.0) | **About and updates** |
| About, and updates from GitHub | done (0.5.0) | **About and updates**. Installs only packages signed by the owner |
| Let's Encrypt, uploaded certificate and HTTPS port, set in the page | done (0.4.0) | **Webpage certificate**. HTTP check on port 80 or DNS check via Cloudflare, renewed automatically |
| Your own certificate on a router's HTTPS service (www-ssl), replacing the current one | done | Router page, **Replace HTTPS certificate**. RouterOS 7, encrypted connections only, proven by a fresh handshake, rolled back on failure, pin moved |
| The same on RouterOS 6 | not done | The button explains the WinBox way |
| Other services (api-ssl, SSTP, OpenVPN, hotspot), several routers at once, PKCS#12 | not done | Out of scope for this version |
