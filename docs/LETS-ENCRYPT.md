# Let's Encrypt, port 80 and port 8480

With a certificate from Let's Encrypt, browsers open the webpage without a warning. You set it up on the webpage itself, under **Webpage certificate**.

## Which port does what

| Port | Used by | When |
|---|---|---|
| **8480** | You, for the webpage. Always HTTPS | Always |
| **80** | Only Let's Encrypt, for the HTTP check | While a certificate is ordered: the first time, when you press **Get a new certificate now**, and at each automatic renewal |

- **The renewal needs port 80 too.** A certificate is valid for about three months or less, and the program renews it when a third of that time is left. So leave port 80 forwarded in the router.
- **Between the checks nothing answers on port 80.** The program opens it only for the check, usually for less than a minute, and then answers only the one address that Let's Encrypt asks for.
- **With the DNS check via Cloudflare you do not need port 80 at all.**

## Before you start

1. The DNS name, for example `routers.example.com`, must point to your public IP address. For the DNS check it can also point to a LAN address.
2. The webpage must run and have a login.

## HTTP check: forward the ports

On a MikroTik router, with your server's LAN address instead of `192.168.88.10`:

```
/ip firewall nat add chain=dstnat in-interface-list=WAN protocol=tcp dst-port=80 action=dst-nat to-addresses=192.168.88.10 to-ports=80 comment="Let's Encrypt check"
/ip firewall nat add chain=dstnat in-interface-list=WAN protocol=tcp dst-port=8480 action=dst-nat to-addresses=192.168.88.10 to-ports=8480 comment="MikroTik Web Overseer"
```

If `ufw` is on, also on the server:

```
sudo ufw allow 80/tcp
sudo ufw allow 8480/tcp
```

**Port 80 can go to only one server.** If another program behind the same public address already uses port 80, use the DNS check.

## DNS check: make a Cloudflare token

1. Open the Cloudflare dashboard, then **My Profile > API Tokens > Create Token**.
2. Choose the template **Edit zone DNS**.
3. Under **Zone Resources**, choose only your domain.
4. Create the token and copy it into the form. It is saved encrypted and never shown again.

## Get the certificate

1. Open the webpage with the IP address, then **Webpage certificate**.
2. Choose **Let's Encrypt**, and enter the DNS name. Keep HTTPS port 8480.
3. Choose the HTTP check or the DNS check.
4. For the first try, tick **Use the test system**. It has much higher limits, so mistakes cost nothing.
5. Accept the terms and press **Save and get certificate**.
6. If that works, untick the test system and press the button again.

Then open `https://routers.example.com:8480`. No restart is needed.

- **The IP address keeps the server's own certificate**, with the warning in the browser. So you can always get in on the LAN, whatever happens to the DNS name.
- **On the LAN the name may not open**, because many routers do not lead you back in through their public address. Use the IP address, or add the name with the LAN address on your router under IP > DNS > Static.
- **If a renewal fails**, the old certificate stays in use, the program tries again every 12 hours, and a warning appears on every page before the certificate expires.

## Is it safe to open port 8480 to the internet?

A VPN is safer, because strangers cannot even reach the login. This page controls all your routers. If you open the port anyway:

- Use a long password that you use nowhere else.
- Allow only the addresses you come from, if they are fixed. Add `src-address-list=webpage-allowed` to the rule for port 8480, and the addresses under IP > Firewall > Address Lists. Do not do this for port 80, because Let's Encrypt checks from changing addresses.
- Look at the log now and then, and install updates of this program soon.

## Changing the HTTPS port

Enter it in the form and save. The page answers on the new port at once. The old port stays open until the next restart of the service, so you are not locked out. Change the forwarding and firewall, then restart:

```
sudo systemctl restart mt-web
```

If you later change `MT_WEB_PORT` in `/etc/mt-web.conf`, that port counts again.

## When it does not work

The message on the page says what Let's Encrypt saw.

| Message | Usual cause |
|---|---|
| `Timeout during connect`, `Connection refused` | Port 80 is not forwarded, `ufw` blocks it, or the provider blocks port 80 |
| `Something else answered` | Port 80 goes to another server or program |
| `Cannot open port 80`, in use | Another program on this server uses port 80, such as nginx or Apache |
| `no right to use ports below 1024` | The service file is older than 0.4.0. Install the package again |
| `Cloudflare refused the request` | The token is wrong, or lacks DNS > Edit for this domain |
| `too many certificates`, `rateLimited` | Wait until the time in the message. Use the test system for trying |

## Instead: upload your own certificate

If you already have a certificate from your company or another provider, Let's Encrypt is not needed.

1. Open **Webpage certificate** and choose **Upload your own certificate**.
2. Type the **DNS name** the certificate is made for, for example `routers.example.com`.
3. Choose the files, all in PEM format:
   - **Certificate (PEM)**, often `fullchain.pem` or `your-name.crt`.
   - **Private key (PEM)**, not encrypted, often `privkey.pem` or `your-name.key`.
   - **Intermediate certificates (PEM), optional**: only if your provider gave them as a separate file, often `ca-bundle.crt`.
4. Click **Upload and use this certificate**.

The page checks that the key belongs to the certificate, and changes nothing if it does not. The certificate is used for the DNS name; the IP address keeps the server's own certificate. It is not renewed by itself: upload the new one before the old one expires.

From a `.pfx` or `.p12` file, OpenSSL makes the PEM files:

```
openssl pkcs12 -in FILE.pfx -nokeys -out cert.pem
openssl pkcs12 -in FILE.pfx -nocerts -nodes -out key.pem
```

Delete `key.pem` from your PC afterwards.
