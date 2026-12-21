"""Writes THIRD-PARTY-LICENSES.txt: every Rust crate built into the Linux program, with its license texts.

Their licenses (MIT, Apache-2.0, ISC, BSD, ...) ask that the notice goes with the program, so the package installs this
file to /usr/share/doc/mt-web/ and the GitHub release carries it too. Run it after a change of Cargo.lock:

    CARGO_HOME=.cargo-home python -I packaging/third-party.py

It needs only Python's standard library and cargo (offline, with the crates already downloaded). tests/docs.rs checks
that every crate of Cargo.lock that the Linux build uses is listed with its version.
"""
import json
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "x86_64-unknown-linux-gnu"
NAMES = ("license", "licence", "copying", "notice", "unlicense")


def crates():
    out = subprocess.run(
        ["cargo", "metadata", "--offline", "--locked", "--format-version", "1", "--filter-platform", TARGET],
        cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8",
    ).stdout
    meta = json.loads(out)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    # Only what goes into the program: normal dependencies, not build scripts or tests.
    seen, todo = set(), [root]
    while todo:
        for dep in nodes[todo.pop()]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]) and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    return sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))


def license_files(package):
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(NAMES)]
    if package.get("license_file"):
        extra = folder / package["license_file"]
        if extra.is_file() and extra not in files:
            files.append(extra)
    return sorted(files, key=lambda f: f.name.lower())


def main():
    rule = "=" * 78
    found = crates()
    parts = [
        "Third-party licenses of MikroTik Web Overseer (mt-web)",
        "",
        "The program /usr/bin/mt-web contains the Rust crates below. Each one is used under its own",
        "license, shown with the license texts that come with the crate's source. Made by",
        "packaging/third-party.py from Cargo.lock for the Linux (amd64) build. Do not edit by hand.",
        "",
        "OpenSSL is not built into the program. It uses Ubuntu's own libssl3 package, whose license",
        "is in /usr/share/doc/libssl3/copyright (or libssl3t64) on the server.",
        "",
        "MikroTik Web Overseer itself: MIT License, Copyright (c) 2026 Urajmal (see LICENSE).",
        "",
        f"{len(found)} crates:",
        "",
    ]
    parts += [f"  {p['name']} {p['version']}  ({p.get('license') or 'see license file'})" for p in found]
    missing = []
    for p in found:
        parts += ["", rule, f"{p['name']} {p['version']}", f"License: {p.get('license') or 'see below'}"]
        if p.get("repository"):
            parts.append(f"Source: {p['repository']}")
        if p.get("authors"):
            parts.append(f"Authors: {', '.join(p['authors'])}")
        parts.append(rule)
        files = license_files(p)
        if not files:
            missing.append(p["name"])
            parts += ["", "(The crate ships no license file. Its license expression above applies.)"]
        for f in files:
            text = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip("\n")
            parts += ["", f"--- {f.name} ---", "", text]
    data = "\n".join(line.rstrip() for line in "\n".join(parts).split("\n")) + "\n"
    (ROOT / "THIRD-PARTY-LICENSES.txt").write_bytes(data.encode("utf-8"))
    print(f"Wrote THIRD-PARTY-LICENSES.txt: {len(found)} crates, {len(data) // 1024} KiB")
    if missing:
        print("No license file in: " + ", ".join(missing))


if __name__ == "__main__":
    os.environ.setdefault("CARGO_HOME", str(ROOT / ".cargo-home"))
    sys.exit(main())
