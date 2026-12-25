# Building the Ubuntu package

`build-deb.sh` builds `dist/mt-web_<version>-1_amd64.deb` from this folder. The version comes from `Cargo.toml`, so a new version needs no edit here, only a new entry at the top of `debian/changelog`.

| File | What it is |
|---|---|
| `build-deb.sh` | Builds and tests the program with Rust 1.85 (or takes `--binary FILE`), checks that it needs at most glibc 2.35 (Ubuntu 22.04), lays out the files, writes `control` and `md5sums` and runs `dpkg-deb`. Copies the manuals and a `SHA256SUMS` to `dist/` |
| `debian/control.in` | Package description. `@VERSION@`, `@DEPENDS@`, `@SIZE@` are filled in by the build |
| `debian/preinst`, `postinst`, `prerm`, `postrm` | What happens on install, update, remove and purge. Comments in each file |
| `debian/copyright`, `debian/changelog` | Go to `/usr/share/doc/mt-web/` |
| `mt-web.8` | The man page (`man mt-web`) |
| `test-deb.sh` | Installs, updates, removes and purges the package with the real dpkg, in a throwaway view in memory |
| `release.sh` | Signs the package with the release key and, with `--publish`, makes the release on GitHub |
| `check-ubuntu.sh` | Installs the package on a throwaway Ubuntu 22.04, 26.04 or 26.10 with its own apt, and runs the program there. With `--build` it builds the source there instead, as `install.sh` does |

## What the package does

| When | What |
|---|---|
| Install | Creates the user `mt-web` and `/var/lib/mt-web` (0700) if missing, writes `/etc/mt-web.conf` if missing, enables and starts the service, prints the address, fingerprint, the login step and the `ufw` line. Never asks a question, never touches the firewall |
| Install over `install.sh` | Moves `/etc/systemd/system/mt-web.service` and `/usr/local/bin/mt-web` (only if that service file starts `/usr/local/bin/mt-web`) to `/var/backups/mt-web-install-sh/`. Settings, data and user are reused |
| Update | Refuses while routers are being updated. Otherwise stops, replaces, restarts. If the new version does not start: shows the journal and the downgrade command; the update itself still counts as done |
| Remove | Stops and disables the service, removes the program. Keeps settings and data |
| Purge | Also deletes `/etc/mt-web.conf`. Keeps `/var/lib/mt-web` and the user, and prints how to delete them |

`/etc/mt-web.conf` is on purpose not a dpkg conffile: `mt-web use-cert` changes it, and a conffile would make every update ask about it.

## Build on Ubuntu 24.04

```
sudo apt install rustc-1.85 cargo-1.85 gcc libc6-dev libssl-dev pkg-config
bash packaging/build-deb.sh --online
```

`--online` lets cargo download the crates. Without it, the build uses only crates that are already in `CARGO_HOME`.
Build on 22.04 or 24.04 only: a newer Ubuntu has a newer glibc, and the build stops if the program would need more than 2.35.

## Build on this Windows PC, in WSL

Nothing in WSL is installed or changed. `.linux/` holds unpacked Ubuntu 24.04 packages (Rust 1.85, gcc, libssl-dev), and `.linux/ns.sh` makes them look installed in a throwaway view. `.cargo-home/` holds the crates, so no download is needed.

```
wsl -d Ubuntu -e bash .linux/ns.sh bash packaging/build-deb.sh
wsl -d Ubuntu -e bash packaging/test-deb.sh dist/mt-web_0.13.0-1_amd64.deb ../mt-web-release-key/release-key.pem
wsl -d Ubuntu -e bash packaging/check-ubuntu.sh 22.04 dist/mt-web_0.13.0-1_amd64.deb
wsl -d Ubuntu -e bash packaging/check-ubuntu.sh 26.04 dist/mt-web_0.13.0-1_amd64.deb
wsl -d Ubuntu -e bash packaging/check-ubuntu.sh 26.10 dist/mt-web_0.13.0-1_amd64.deb
wsl -d Ubuntu -e bash packaging/check-ubuntu.sh 26.10 --build
```

The first takes about two minutes and runs all Rust tests. `check-ubuntu.sh` downloads the Ubuntu base image once (about 30 MB, checked against a fixed SHA-256) into `.cache/`. The checks can run at the same time.

## Publish a new version

1. Raise the version in `Cargo.toml` and add an entry at the top of `debian/changelog`. Then:
   - `bash packaging/changelog-md.sh` writes `CHANGELOG.md` from it;
   - `python -I packaging/third-party.py` writes `THIRD-PARTY-LICENSES.txt` when `Cargo.lock` changed;
   - change the version line of `docs/MikroTik-Web-Overseer.nfo` and the package names in the manuals.
   `cargo test` (`tests/docs.rs`) fails until all of these match.
2. Build the package (above), then the PDF manual on Windows: `bash packaging/make-manual.sh` (headless Edge). It renews the PDF's line in `dist/SHA256SUMS`.
3. `bash packaging/release.sh --notes` prints the release text and the files, and sends nothing.
4. Commit, then `bash packaging/public-tree.sh`: the branch `public` gets the source without the files in `packaging/not-public.txt`. Push it: `git push https://github.com/Urajmal/mt-web-overseer.git public:main`.
5. `git switch public`, then `bash packaging/release.sh --publish` on the PC that has the release key. The release `vX.Y.Z` gets the package, its signature, `SHA256SUMS`, the PDF manual, the NFO, `LICENSE` and `THIRD-PARTY-LICENSES.txt`.

Servers then offer it on "About and updates". The private release key is in `../mt-web-release-key/`, outside this folder, and must never be committed. Keep a copy in a safe place: without it, servers accept no more updates from the page, and a package with a new key has to be installed by hand once on each of them.

## Not done

- No lintian check (not installed). Its usual demands are met by hand: nothing in `/usr/local`, a copyright file, a compressed changelog, md5sums, all files owned by root.
- No APT repository. The package is installed from the file, or by the page "About and updates".
- amd64 only.
