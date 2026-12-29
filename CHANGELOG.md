# Changelog

All published and unpublished versions of MikroTik Web Overseer (`mt-web`), newest first.
Made from `packaging/debian/changelog` by `packaging/changelog-md.sh`. Do not edit by hand.

## 0.20.1 (2026-12-29)

- Basic settings: fixed that all states of a router stayed Unknown when it took too long to send its firewall address lists (since 0.19.0). The card Winbox port (8291) is now read by itself, after the other settings.
- Winbox port (8291) and Security check: only the address lists that a rule about WinBox names are read, and the router has 60 seconds for each.
- Basic settings: one setting that a router does not answer no longer hides the others. A line at the top says what could not be read and why, with the button Try again.

## 0.20.0 (2026-12-29)

- Enable API-SSL: once the certificate is made and the page reaches the router over API-SSL, plain API (api) is turned off, as plain HTTP already was after Enable HTTPS. Other programs that use api lose their connection.
- Basic settings, Block DNS from the internet: On as soon as an enabled firewall rule for the router drops UDP port 53, whatever interface or interface list it names: WAN, ether1 or a PPPoe connection.
- Basic settings, Winbox port (8291): the addresses are a table with the same columns for every router. The pencil gives an address a name of your own, which is shown for all routers. Names are kept on this server only.
- DHCP, DNS & Routes, DNS: Edit also shows the static addresses of the router (IP &gt; DNS &gt; Static), below Answer requests from the network.
- New since 0.18.0 as well: who on the internet can reach WinBox, in Security check and Basic settings. See 0.19.0, which was not published by itself.

## 0.19.0 (2026-12-28)

- Security check: says who on the internet can reach WinBox. Open to every IP address is Danger. Open only to certain addresses is Weak, and these addresses are listed, also those of an address list. Not open to the internet is only a Hint now, also on the default port 8291.
- Basic settings: new card Winbox port (8291). It shows for each ticked router from which addresses on the internet the port can be reached, with the entries of the address lists. It changes nothing.
- Both follow IP &gt; Services, the raw and the input rules in their order, chains of their own, and address lists. When a rule has a condition that cannot be judged, they say so.

## 0.18.0 (2026-12-27)

- The first line of the tables has a colour, like the titles in Basic settings, so that tables are easy to tell apart: on all pages with tables about routers, in the list of the Overview, in Updates and backups, Log, Webpage users, and the title of the card SI address list.
- Updates and backups: Saved backups shows the newest 15. An arrow below the list shows 35 older ones with each click.
- Automatic backups: a Log below the timers says for each router whether its backup was made, and if not, why. Forget empties and closes it, together with the last results. No backup is deleted by that.
- Automatic backups: a router that failed is no longer tried again after 10 minutes. The next try is the next time of the plan, or Run now.
- Security check: Forget closes the result of one router, Forget all those of all routers.
- WiFi and LTE: all tables of a tab have the same columns, equally wide and exactly below each other, also Registered devices. The column Last activity is gone.

## 0.17.0 (2026-12-27)

- New page Automatic backups, under This webpage: up to 10 timers, each once or repeating by days, weeks or months, at a time you choose, for all or only some routers. Each timer has its own number of .rsc and .backup copies that the server keeps for each router. A copy that arrived safely replaces the oldest one. Backups made by hand or before an update are never deleted by itself.
- Automatic backups: Run now, on and off, the result of the last run, and a second try after 10 minutes for a router that failed. The files are deleted on the router again, so its memory does not fill up.
- New page Security check, under This webpage. It runs only with a button and changes nothing. It looks at the user admin, IP services and their default ports, DNS and the router itself from the internet, the order of the firewall rules, TCP SynCookies, the RouterOS version, neighbor discovery, MAC access, UPnP, proxies and more, and says what to do.
- Tables about several routers no longer have the column Client. The name of the client stands above each table, and all tables of a page have their columns at exactly the same place.

## 0.16.0 (2026-12-27)

- Users: new tab Replace admin user. It makes a new administrator on a router, tests the new login, and only then changes the username and password in the device settings of this page. The new password is shown once. The old user stays on the router until you disable it.
- Users, Push admin user: the card has the full width, and a slider sets the password length.
- Basic settings: IP services has reverse-proxy. A service is not turned on while another one that is on uses the same port.
- Basic settings: new table Block DNS from the internet. Push adds firewall rules at the top that drop port 53, UDP and TCP, from the interface list WAN. Pushing again adds nothing twice.
- DHCP, DNS & Routes, DNS: the Edit window has the button Apply Arnes DNS Servers (193.2.1.66 and 193.2.1.72). Own servers can still be added.
- Updates and backups: the list of routers has the column Location.
- A thin line separates the locations of a client on Interfaces, WiFi and LTE, Addresses, Bridge, VLANs, Routes, Address lists, WireGuard, Scripts & Scheduler, Users and Files.
- The server looks for a new version of this program every hour. A red dot next to About and updates shows that there is one.

## 0.15.0 (2026-12-26)

- WiFi and LTE: new tab Registered devices. It shows the devices that are connected over WiFi now, as /interface/wifi/registration-table print does. Every router has a table of its own, with its name above it.
- Registered devices also works with the older wireless package and with RouterOS 6.
- Registered devices is refreshed every 20 seconds, and its search finds a device by MAC address, SSID or router.
- Registered devices leaves out routers without WiFi.

## 0.14.1 (2026-12-26)

- Every client has a table of its own, with its own heading line, on the pages Interfaces, WiFi and LTE, Addresses, Bridge, VLANs, DHCP, DNS & Routes, Firewall, Port forwarding, WireGuard, Netwatch, Scripts & Scheduler, Users and Files, and on their tabs. This replaces the border between the clients.
- A search shows only the tables of the clients with a match.
- Users, Push admin user: the new passwords are also in one table for each client.

## 0.14.0 (2026-12-26)

- Updates and backups: the button Needs update shows only the routers with a RouterOS or firmware update. A second click shows all again.
- Users: new tab Push admin user. It creates one user of the group full on all ticked routers, with a generated password of 12 to 30 characters for each router. A user that exists already is not changed.
- New column Location in all tables about several routers, and a border between the routers of two clients.
- The filter for the location at the top right is gone.
- Basic settings and Resources: the routers are written as name, location and client, for example "Office - Town - Example Bakery".
- Overview: the list no longer has the columns Model and Last backup.
- Export and import: a button Choose file, like the one of Files, Upload.
- About and updates: What is new shows the last 10 versions.

## 0.13.0 (2026-12-25)

- New section Users, about the users of the routers themselves, with the tabs Create & Edit Users, Create & Edit Groups and Active Users. The buttons are at the left of each line. The user that this page logs in with, and its group, are protected.
- Files: new tab Upload. It sends a file of this computer to one router, and compares it afterwards. A file on the router is never replaced.
- Basic settings: everything except the SI address list is a table now, all with the same columns and square buttons. New: Identity, and LEDs on and off. The tables show what each ticked router has now. The card User is gone, and its saved name and password are deleted from the server.
- The number at Updates and backups counts all routers with an update, also those that the filters hide.
- A client is removed together with its last router, so it no longer stays in the filter All clients.

## 0.12.1 (2026-12-24)

- Webpage users: new section "Log of the users". It shows day by day, with the time, who logged in and out, who added, changed or removed a user, and what each user changed on the routers and on this webpage.
- Webpage users: the button Log at a user shows only what this user did and what was done to this user. The log can be limited to days and to a kind.
- The log also has: automatic logouts and their reason, rights before and after a change, what was changed in the settings of a device, renamed clients, the chosen WireGuard hub, a new main login set on the server, and who started a RouterOS update.

## 0.12.0 (2026-12-24)

- Basic settings: IP services is a table with the columns Service and Status, a green On or a red Off.
- Basic settings: every line of IP services has both buttons, Enable and Disable, and the one that can be clicked is highlighted.
- Overview: the buttons Online and Offline show only those routers, within the filters at the top right. A second click shows all again.

## 0.11.0 (2026-12-24)

- New section WireGuard with the tabs WireGuard and Peers. Both can be changed. Connected peers have a green line: their last handshake is at most 3 minutes old. Private and preshared keys are never shown.
- Overview: the mark WG on routers that are reached through WireGuard, by their connection label.
- DHCP, DNS & Routes: routes can be added, changed, disabled and removed.
- Firewall: NAT rules can be added, changed, moved, disabled and removed, like the filter rules.
- Basic settings: IP services shows which services are on, and only the button that changes something. www and www-ssl are next to each other.
- Basic settings: IP services is on the left, and the cards in the three columns have matching heights.
- Updates and backups: the client in bold, with the device below it.

## 0.10.0 (2026-12-23)

- Ubuntu 26.04 and 26.10: the package is tested there, and install.sh accepts both and builds with Ubuntu's own Rust and OpenSSL 4 on 26.10.
- Basic settings: IP services, Cloud, RoMON and the new TCP SynCookies have the buttons Enable and Disable. They run at once on the ticked routers, without a question.
- api-ssl and www-ssl get a certificate when they are enabled without one. The service that this page uses on a router cannot be disabled.
- Cloud: Enable sets DDNS, the update interval and Update time, then runs Force Update and shows its error. Disable sets DDNS to auto (off) and removes the interval. It is refused on routers that this page reaches by their Cloud address.
- SI address list: the script can be edited. Original brings the old one back.
- Push all is for NTP client, Logging, User and SI address list only.
- New section Resources: load, memory, disk, CPU, version and more of every router.
- New section DHCP, DNS & Routes in place of DHCP and DNS, with the new tabs DHCP client and Routes.
- New section Scripts & Scheduler in place of the two.
- Firewall: new tab NAT.
- Log: a button downloads the last 1000 lines as a text file.

## 0.9.1 (2026-12-23)

- Basic settings: smaller cards, three next to each other on a wide window, with closer lines and the text size of the DNS page.
- Webpage certificate: one text size on the card Certificate and port, also for the help texts.
- Export and import: closer lines, and the same text size as the other pages.
- The menu slides when it folds to its icons and when it opens again. Without the animation if the computer is set to show less motion.

## 0.9.0 (2026-12-23)

- Overview: Restart and Shutdown for every router, on the cards, in the list and on the router page. Both ask first. After a shutdown somebody has to switch the router on again at its place.
- Overview: all cards have the same size, whatever the names, also in the last row. The client is a small line on the card. The cards no longer have client headings; Rename client and Remove client are in the List.
- New field Device type: Router, Access point or Switch, and a filter for it at the top. Devices from before are routers until you change them.
- Devices with the same name are one entry in the device filter, for example "L009UiGS-2HaxD (2)", which shows all of them.
- The chosen router is shown next to the name of every section.
- The menu folds to its icons, with the button at its bottom.
- Closer lines everywhere: menu, tables, log, forms and filters. The tiles on the router page are smaller, and none is marked.
- Files: delete a file on the router. Folders cannot be deleted.
- Updates and backups: remove a saved RSC or BACKUP from this server. The copy on the router stays.
- Firewall: new tab Address lists.
- Warnings before changes on routers that are reached through WireGuard (by their connection label), and before changes of a WireGuard interface, with what can go wrong for DHCP, addresses, firewall and the others.
- Webpage certificate: "Upload your own certificate" is easier to find, and takes the intermediate certificates as a separate file.

## 0.8.0 (2026-12-21)

- Fixed: RSC and Backup ended with "could not be copied here: Bad row id" on RouterOS versions that give files ids of another kind. The file is now found by its name.
- Shorter names of RSC and BACKUP files: the router name and the date as ddmmyy, for example hAP-FW-Trcko-211226.backup. A second file on the same day gets -2, -3.
- Overview: the cards of all clients fill the window, so more cards stand in one row when there is room.
- Overview: Rename and Remove are next to Connect, Device settings and Copy address, in one row on every card and in the list.
- Overview: no connection label and no "up to date" state on the cards and in the list. The router page and Updates and backups still show them.
- Overview list: the columns have the same widths for every client.
- A router that cannot be reached no longer puts a red bar on every page. A red number next to Overview in the menu counts these routers; point at it to read why.

## 0.7.0 (2026-12-21)

- The first public release on GitHub (Urajmal/mt-web-overseer), under the MIT license. Made by Urajmal. Contains everything of 0.5.1 to 0.6.0, which were never published.
- Webpage users get chosen routers: when you add a user, you tick the routers (by client and location) that this user may see, and with the group full also change. A new user gets no router by itself.
- New tick "Webpage settings" for users of the group full: all routers, and the sections of This webpage. Users from 0.5.0 keep what they had.
- New section "Export and import": all routers with usernames and passwords in one encrypted file. The key is made at the export and asked again at the import. Import adds and updates, or replaces all.
- New section "OS Update": apt update, upgrade, full-upgrade, autoremove and clean, a new Ubuntu release, restart and shutdown of the server, with the output of each command. Runs through a small helper (mt-web-os.path) that runs only these fixed commands.
- Overview: small, medium and large cards, each with more data, and a list with one line per router. The page remembers the choice.

## 0.6.0 (2026-12-21)

- Prepared as the first public release, never published: its changes came out with 0.7.0.
- About and updates shows the license, the source and a link to the manual of this version.
- New manual FIRST-STEPS.md: after installing, the main login, more webpage users and the user on each router, step by step.
- New manual UNINSTALL-UBUNTU.md: remove, purge or delete everything for good, clean up the firewall and routers, check nothing is left.
- All manuals in one PDF, plus a short NFO, attached to the release.
- The package installs the licenses of all bundled Rust crates in /usr/share/doc/mt-web/THIRD-PARTY-LICENSES.txt.
- Also contains 0.5.1 to 0.5.3, which were never published: the new name, the label "Public IP or Cloud address", and the Cloud address and Public IP on the router cards.
- Updates and backups opens again on a server that never ran an update. It stopped with "Cannot read properties of null (reading 'filter')".
- Updates and backups also opens when queue.json or state.json holds something this version does not know, and says "No routers" when the table is empty.

## 0.5.3 (2026-12-21)

- Every router card on the Overview, and the card on a router's own page, shows the Cloud address (IP Cloud DNS name, such as &lt;serial&gt;.sn.mynetname.net) and the Public IP the router reports.
- "off" means DDNS is off on the router, "not yet" that it is on but the router has no answer yet. The lines are left out when IP Cloud cannot be read; the router still counts as online.
- The Overview search also finds routers by these two values.

## 0.5.2 (2026-12-20)

- The connection label "Public IP" is now "Public IP or Cloud address" in the list of suggestions of a device (Cloud address: the MikroTik IP Cloud name, such as &lt;serial&gt;.sn.mynetname.net).
- Devices saved with the label "Public IP" get the new text once, at the first start of this version. The program prints how many were changed.
- A label typed as "Public IP" later is kept as typed.

## 0.5.1 (2026-12-20)

- The program is now called MikroTik Web Overseer. Nothing else changes: the package, command, service and folders are still called mt-web.
- Updates come from GitHub Urajmal/mt-web-overseer. A server with 0.5.0 gets this version by hand once (sudo apt install ./mt-web_0.5.1-1_amd64.deb).
- A newly made certificate carries the new name. A certificate that already exists stays as it is, so its fingerprint does not change.

## 0.5.0 (2026-12-20)

- The settings of the webpage itself are in their own block at the end of the menu, below everything about routers.
- New section "Webpage users": more people can log in, with the group full (everything) or read (look and reload, change nothing).
- New section "About and updates": version, owner and changes, and a button that installs new versions from GitHub. Only packages signed by the owner are installed.
- The log shows which user did something.

## 0.4.0 (2026-12-20)

- New section "Webpage certificate": Let's Encrypt with automatic renewal (HTTP check on port 80, or DNS check via Cloudflare), or an uploaded certificate, for one DNS name. The IP address keeps its certificate.
- The HTTPS port can be changed in the web page.
- The service may open ports below 1024. Port 80 is open only while Let's Encrypt checks.
- New manual LETS-ENCRYPT.md and command "mt-web port".

## 0.3.1 (2026-12-20)

- Failed and refused logins can no longer push the other entries out of the log.
- use-cert, new-cert and set-login work with the rights of the service user inside the data folder, so a link planted there cannot lead root to another folder.

## 0.3.0 (2026-12-18)

- First Ubuntu package of MikroTik Web Manager 0.3.0, for Ubuntu Server 22.04 and 24.04 on amd64.
- Program in /usr/bin, service mt-web, settings in /etc/mt-web.conf, data in /var/lib/mt-web: the same settings and data as install.sh.
- Takes over a setup made by install.sh and keeps its data and login.
