//! The release files around the program: manuals, changelog, author and licenses. They must not fall behind the code.
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n")
}

/// What packaging/changelog-md.sh makes from the Debian changelog, written again here.
fn changelog_md(debian: &str) -> String {
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut out = String::from(
        "# Changelog\n\nAll published and unpublished versions of MikroTik Web Overseer (`mt-web`), newest first.\n\
         Made from `packaging/debian/changelog` by `packaging/changelog-md.sh`. Do not edit by hand.\n",
    );
    let (mut version, mut items, mut item) = (String::new(), Vec::<String>::new(), None::<String>);
    let flush = |items: &mut Vec<String>, item: &mut Option<String>| {
        if let Some(i) = item.take() {
            items.push(i.replace('<', "&lt;").replace('>', "&gt;"));
        }
    };
    for line in debian.lines() {
        if let Some(rest) = line.strip_prefix("mt-web (") {
            version = rest.split(')').next().unwrap().rsplit_once('-').unwrap().0.to_string();
            items.clear();
        } else if let Some(text) = line.strip_prefix("  * ") {
            flush(&mut items, &mut item);
            item = Some(text.to_string());
        } else if let (Some(text), Some(i)) = (line.strip_prefix("    "), item.as_mut()) {
            *i += &format!(" {}", text.trim_start());
        } else if line.starts_with(" -- ") {
            flush(&mut items, &mut item);
            let w: Vec<&str> = line.split_whitespace().collect();
            let n = w.len();
            let month = months.iter().position(|m| *m == w[n - 4]).expect("month") + 1;
            let day: u32 = w[n - 5].parse().unwrap();
            out += &format!("\n## {version} ({}-{month:02}-{day:02})\n\n", w[n - 3]);
            for i in &items {
                out += &format!("- {i}\n");
            }
        }
    }
    out
}

#[test]
fn changelog_md_is_made_from_the_debian_changelog() {
    let debian = read("packaging/debian/changelog");
    assert!(debian.starts_with(&format!("mt-web ({VERSION}-1)")), "the newest Debian changelog entry is {VERSION}-1");
    assert!(read("CHANGELOG.md") == changelog_md(&debian), "CHANGELOG.md is out of date: run bash packaging/changelog-md.sh");
    assert!(read("CHANGELOG.md").contains(&format!("\n## {VERSION} (")));
}

#[test]
fn every_file_carries_the_version_of_cargo_toml() {
    assert!(read("docs/MikroTik-Web-Overseer.nfo").contains(&format!("  -  v{VERSION}\n")), "version line of the NFO");
    assert!(read("packaging/mt-web.8").starts_with(&format!(".TH MT-WEB 8 \"December 2026\" \"mt-web {VERSION}\"")), "man page");
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join("docs")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    files.extend(["README.md", "packaging/README.md"].map(|f| root().join(f)));
    let mut seen = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices("mt-web_") {
            let name: String = text[at + 7..].chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
            if name.starts_with(|c: char| c.is_ascii_digit()) && text[at..].contains("_amd64.deb") {
                assert_eq!(name, format!("{VERSION}-1"), "{}: package name with an old version", file.display());
                seen += 1;
            }
        }
    }
    assert!(seen >= 10, "only {seen} package names found");
}

#[test]
fn author_and_license_are_the_same_everywhere() {
    let license = read("LICENSE");
    assert!(license.starts_with("MIT License\n\nCopyright (c) 2026 Urajmal\n"));
    assert_eq!(env!("CARGO_PKG_LICENSE"), "MIT");
    assert_eq!(env!("CARGO_PKG_AUTHORS"), "Urajmal");
    assert_eq!(env!("CARGO_PKG_REPOSITORY"), "https://github.com/Urajmal/mt-web-overseer");
    let copyright = read("packaging/debian/copyright");
    assert!(copyright.contains("Copyright: 2026 Urajmal\nLicense: Expat\n") && copyright.contains("THIRD-PARTY-LICENSES.txt"));
    // The whole MIT text, in the Debian layout.
    for line in license.lines().skip(2).filter(|l| !l.is_empty()) {
        assert!(copyright.contains(&format!("\n {line}\n")), "debian/copyright lacks: {line}");
    }
    for file in ["README.md", "docs/MikroTik-Web-Overseer.nfo", "packaging/mt-web.8"] {
        let text = read(file);
        assert!(text.contains("Urajmal") && text.contains("MIT") && text.contains("github.com/Urajmal/mt-web-overseer"), "{file}");
    }
    assert!(!read("packaging/debian/copyright").contains("Private software"));
}

/// The crates that go into the Linux program, as `name version`.
fn linux_crates() -> BTreeSet<String> {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--offline", "--locked", "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu"])
        .current_dir(root())
        .output()
        .unwrap();
    assert!(out.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&out.stderr));
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
    let nodes = meta["resolve"]["nodes"].as_array().unwrap();
    let node = |id: &Value| nodes.iter().find(|n| n["id"] == *id).unwrap();
    let mut seen = BTreeSet::new();
    let mut todo = vec![meta["resolve"]["root"].clone()];
    while let Some(id) = todo.pop() {
        for dep in node(&id)["deps"].as_array().unwrap() {
            let normal = dep["dep_kinds"].as_array().unwrap().iter().any(|k| k["kind"].is_null());
            if normal && seen.insert(dep["pkg"].as_str().unwrap().to_string()) {
                todo.push(dep["pkg"].clone());
            }
        }
    }
    let packages = meta["packages"].as_array().unwrap();
    seen.iter()
        .map(|id| packages.iter().find(|p| p["id"] == id.as_str()).unwrap())
        .map(|p| format!("{} {}", p["name"].as_str().unwrap(), p["version"].as_str().unwrap()))
        .collect()
}

#[test]
fn third_party_licenses_list_every_crate_of_the_linux_build() {
    let text = read("THIRD-PARTY-LICENSES.txt");
    // The list at the top: "  name version  (license)".
    let listed: BTreeSet<String> = text.lines().filter(|l| l.starts_with("  ") && l.ends_with(')')).filter_map(|l| l.trim().split_once("  (")).map(|(c, _)| c.to_string()).collect();
    let used = linux_crates();
    assert!(used.len() > 40, "{used:?}");
    let missing: Vec<_> = used.difference(&listed).collect();
    let extra: Vec<_> = listed.difference(&used).collect();
    assert!(missing.is_empty() && extra.is_empty(), "run python -I packaging/third-party.py. Missing: {missing:?}, not used any more: {extra:?}");
    for c in &used {
        assert!(text.contains(&format!("\n{c}\nLicense: ")), "no license block for {c}");
    }
    for needed in ["Apache License", "Permission is hereby granted", "ISC", "libssl3"] {
        assert!(text.contains(needed), "{needed}");
    }
}

#[test]
fn first_steps_names_only_what_the_page_shows() {
    let manual = read("docs/FIRST-STEPS.md");
    let sources: String = ["web/app.js", "web/schema.json", "web/index.html", "src/main.rs", "packaging/debian/postinst"].map(read).concat();
    let mut names = BTreeSet::new();
    for part in manual.split("**").skip(1).step_by(2) {
        names.insert(part);
    }
    assert!(names.len() > 25, "{names:?}");
    // Words that are only emphasis in the manual itself.
    let own = ["You should see", "bold"];
    let unknown: Vec<_> = names.iter().filter(|n| !own.contains(n) && !sources.contains(*n)).collect();
    assert!(unknown.is_empty(), "FIRST-STEPS.md names things the page does not show: {unknown:?}");
    // The commands it quotes exist.
    for text in ["set-login", "fingerprint", "Login saved. Whoever was logged in with it has to log in again.", "These users were added in the page and can still log in:"] {
        assert!(manual.contains(text) && sources.contains(text), "{text}");
    }
}

#[test]
fn every_manual_is_linked_installed_and_in_the_pdf() {
    let manuals = ["INSTALL-UBUNTU.md", "FIRST-STEPS.md", "USERS-AND-UPDATES.md", "LETS-ENCRYPT.md", "UPDATE-BACKUP-REMOVE.md", "UNINSTALL-UBUNTU.md", "TROUBLESHOOTING.md"];
    let (readme, build, pdf) = (read("README.md"), read("packaging/build-deb.sh"), read("packaging/make-manual.sh"));
    for m in manuals {
        assert!(Path::new(&root().join("docs").join(m)).is_file(), "{m}");
        assert!(readme.contains(&format!("(docs/{m})")), "README links {m}");
        assert!(build.contains(&format!("docs/{m}")), "build-deb.sh installs {m}");
        assert!(pdf.contains(&format!("docs/{m}")), "make-manual.sh puts {m} into the PDF");
    }
    assert!(read("docs/INSTALL-UBUNTU.md").contains("FIRST-STEPS.md"));
    assert!(read("docs/INSTALL-UBUNTU.md").contains("| `YOU` | your user name on the server | `ubuntu` |"), "the example user is ubuntu");
    for f in ["LICENSE", "THIRD-PARTY-LICENSES.txt", "MikroTik-Web-Overseer.nfo"] {
        assert!(build.contains(f), "build-deb.sh copies {f}");
        assert!(read("packaging/release.sh").contains(f), "release.sh attaches {f}");
    }
}
