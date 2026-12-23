"""Joins the Markdown manuals into one HTML file for printing to PDF (packaging/make-manual.sh does both).

    python -I packaging/manual.py OUT.html

Only Python's standard library. It understands what the manuals use: headings, paragraphs, lists (nested, numbered,
"- [ ]"), tables, fenced code (also inside a list), inline code, bold, italics and links. A manual's file name in the
text becomes a link to its chapter.
"""
import html
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# Reading order.
CHAPTERS = [
    ("docs/INSTALL-UBUNTU.md", "install"),
    ("docs/FIRST-STEPS.md", "first-steps"),
    ("docs/USERS-AND-UPDATES.md", "users"),
    ("docs/LETS-ENCRYPT.md", "lets-encrypt"),
    ("docs/UPDATE-BACKUP-REMOVE.md", "update"),
    ("docs/UNINSTALL-UBUNTU.md", "uninstall"),
    ("docs/TROUBLESHOOTING.md", "troubleshooting"),
]
ANCHORS = {pathlib.Path(f).name: a for f, a in CHAPTERS}

CSS = """
@page { size: A4; margin: 18mm 16mm 18mm 16mm; }
body { font: 10.5pt/1.45 "Segoe UI", Arial, sans-serif; color: #1d2330; }
h1 { font-size: 20pt; color: #0b4f8a; border-bottom: 2px solid #0b4f8a; padding-bottom: 4px; break-before: page; margin-top: 0; }
h2 { font-size: 14pt; color: #0b4f8a; margin-top: 18px; break-after: avoid; }
h3 { font-size: 12pt; margin-top: 14px; break-after: avoid; }
h4 { font-size: 11pt; break-after: avoid; }
p, li { orphans: 3; widows: 3; }
code { font: 9.5pt Consolas, "Courier New", monospace; background: #eef1f5; padding: 0 3px; border-radius: 3px; }
pre { font: 9pt/1.35 Consolas, "Courier New", monospace; background: #eef1f5; border: 1px solid #d5dbe3; border-radius: 4px;
      padding: 7px 9px; white-space: pre-wrap; word-break: break-all; break-inside: avoid; }
pre code { background: none; padding: 0; }
table { border-collapse: collapse; margin: 8px 0; width: 100%; break-inside: auto; }
th, td { border: 1px solid #c9d1dc; padding: 3px 6px; text-align: left; vertical-align: top; font-size: 9.5pt; }
th { background: #e3eaf3; }
tr { break-inside: avoid; }
a { color: #0b4f8a; text-decoration: none; }
li.task { list-style: none; margin-left: -1.2em; }
.cover { height: 250mm; display: flex; flex-direction: column; justify-content: center; text-align: center; }
.cover .name { font-size: 30pt; font-weight: 700; color: #0b4f8a; }
.cover .sub { font-size: 13pt; margin: 10px 0 30px; }
.cover dl { display: inline-grid; grid-template-columns: auto auto; gap: 4px 14px; text-align: left; margin: 0 auto; }
.cover dt { font-weight: 600; }
.cover dd { margin: 0; }
.toc { break-before: page; }
.toc h1 { break-before: avoid; }
.toc ol { font-size: 12pt; line-height: 1.9; }
.license pre { break-inside: auto; }
"""


def inline(text):
    """Markdown inside a line to HTML."""
    # Code first, kept aside, so that bold and links may wrap it but never look inside it.
    codes = []

    def keep(m):
        codes.append(f"<code>{html.escape(m.group(1), quote=False)}</code>")
        return f"\x00{len(codes) - 1}\x00"

    text = words(re.sub(r"`([^`]+)`", keep, text))
    return re.sub(r"\x00(\d+)\x00", lambda m: codes[int(m.group(1))], text)


def words(text):
    # &lt; and &gt; written in the Markdown stay as they are; everything else is escaped.
    text = html.escape(html.unescape(text), quote=False)
    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: link(m.group(1), m.group(2)), text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    text = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", text)
    # A manual named in the text links to its chapter, unless it is already inside a link.
    names = "|".join(re.escape(n) for n in ANCHORS)
    text = re.sub(rf"(?<![/\w-])({names})(?![^<]*</a>)", lambda m: f'<a href="#{ANCHORS[m.group(1)]}">{m.group(1)}</a>', text)
    return text


def link(label, target):
    name = pathlib.Path(target.split("#")[0]).name
    if name in ANCHORS:
        return f'<a href="#{ANCHORS[name]}">{label}</a>'
    if target.startswith("http"):
        return f'<a href="{html.escape(target)}">{label}</a>'
    # A file of the source folder: only the text.
    return label


def convert(md, prefix):
    lines = md.replace("\r\n", "\n").split("\n")
    out, para, stack = [], [], []  # stack: (indent, tag)
    ids = set()
    i = 0

    def close_para():
        if para:
            out.append(f"<p>{inline(' '.join(para))}</p>")
            para.clear()

    def close_lists(indent=-1):
        while stack and stack[-1][0] > indent:
            out.append(f"</li></{stack.pop()[1]}>")

    while i < len(lines):
        line = lines[i]
        stripped = line.lstrip()
        indent = len(line) - len(stripped)
        if stripped.startswith("```"):
            close_para()
            body = []
            i += 1
            while i < len(lines) and not lines[i].lstrip().startswith("```"):
                body.append(lines[i][indent:] if lines[i][:indent].strip() == "" else lines[i].lstrip())
                i += 1
            if not stack or indent == 0:
                close_lists()
            out.append(f"<pre><code>{html.escape(chr(10).join(body), quote=False)}</code></pre>")
            i += 1
            continue
        if not stripped:
            close_para()
            # A blank line ends a list only when the next text is not indented or another item.
            nxt = next((l for l in lines[i + 1:] if l.strip()), "")
            if stack and not (nxt.startswith(" ") or re.match(r"(\d+\.|[-*]) ", nxt)):
                close_lists()
            i += 1
            continue
        heading = re.match(r"(#{1,4}) (.*)", line)
        if heading:
            close_para()
            close_lists()
            level, text = len(heading.group(1)), heading.group(2).strip()
            slug = prefix if level == 1 else f"{prefix}-" + re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")
            while slug in ids:
                slug += "-x"
            ids.add(slug)
            out.append(f'<h{level} id="{slug}">{inline(text)}</h{level}>')
            i += 1
            continue
        if stripped.startswith("|") and i + 1 < len(lines) and re.match(r"\s*\|[-:| ]+\|\s*$", lines[i + 1]):
            close_para()
            close_lists(indent - 1) if stack else None
            cells = lambda l: [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", l.strip().strip("|"))]
            out.append("<table><thead><tr>" + "".join(f"<th>{inline(c)}</th>" for c in cells(line)) + "</tr></thead><tbody>")
            i += 2
            while i < len(lines) and lines[i].lstrip().startswith("|"):
                out.append("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in cells(lines[i])) + "</tr>")
                i += 1
            out.append("</tbody></table>")
            continue
        item = re.match(r"(\d+\.|[-*]) (.*)", stripped)
        if item:
            close_para()
            tag = "ol" if item.group(1)[0].isdigit() else "ul"
            close_lists(indent)
            if stack and stack[-1][0] == indent and stack[-1][1] != tag:
                close_lists(indent - 1)
            if stack and stack[-1][0] == indent:
                out.append("</li>")
            else:
                start = item.group(1)[:-1] if tag == "ol" and item.group(1) != "1." else None
                out.append(f'<{tag}{f" start={start}" if start else ""}>')
                stack.append((indent, tag))
            text = item.group(2)
            task = re.match(r"\[( |x)\] (.*)", text)
            if task:
                box = "&#9745;" if task.group(1) == "x" else "&#9744;"
                out.append(f'<li class="task">{box} {inline(task.group(2))}')
            else:
                out.append(f"<li>{inline(text)}")
            i += 1
            continue
        if stack and indent == 0 and not para:
            close_lists()
        para.append(stripped)
        i += 1
    close_para()
    close_lists()
    return "\n".join(out)


def version():
    toml = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'^version = "(.+)"', toml, re.M).group(1)


def main(target):
    v = version()
    parts = [
        f"""<section class="cover">
<div class="name">MikroTik Web Overseer</div>
<div class="sub">One webpage for all your MikroTik routers<br>User manual, version {v}</div>
<dl>
<dt>Author</dt><dd>Urajmal (github.com/Urajmal)</dd>
<dt>Program</dt><dd>mt-web {v}, Ubuntu Server 22.04 / 24.04 / 26.04 / 26.10, amd64</dd>
<dt>License</dt><dd>MIT License, (c) 2026 Urajmal</dd>
<dt>Source</dt><dd><a href="https://github.com/Urajmal/mt-web-overseer">github.com/Urajmal/mt-web-overseer</a></dd>
</dl>
</section>""",
        '<section class="toc"><h1 id="contents">Contents</h1><ol>',
    ]
    titles = []
    for file, anchor in CHAPTERS:
        md = (ROOT / file).read_text(encoding="utf-8")
        title = re.search(r"^# (.*)$", md, re.M).group(1)
        titles.append((file, anchor, title, md))
        parts.append(f'<li><a href="#{anchor}">{html.escape(title)}</a></li>')
    parts.append('<li><a href="#license">License and author</a></li></ol>')
    parts.append("<p>The same manuals are in the source on GitHub (folder <code>docs</code>) and, on a server with the package, "
                 "in <code>/usr/share/doc/mt-web/</code>. Text in grey boxes is typed exactly as shown.</p></section>")
    for file, anchor, title, md in titles:
        parts.append(f'<section class="chapter">{convert(md, anchor)}</section>')
    license_text = (ROOT / "LICENSE").read_text(encoding="utf-8")
    parts.append(f"""<section class="license">
<h1 id="license">License and author</h1>
<p>MikroTik Web Overseer is made by <strong>Urajmal</strong> (<a href="https://github.com/Urajmal">github.com/Urajmal</a>).
Source, releases and this manual: <a href="https://github.com/Urajmal/mt-web-overseer">github.com/Urajmal/mt-web-overseer</a>.</p>
<p>It is open-source under the MIT License below. You may use, copy, change and pass it on, also commercially, as long as the
copyright notice and the license text go with it. It comes without any warranty.</p>
<pre>{html.escape(license_text, quote=False)}</pre>
<h2 id="license-third-party">Third-party licenses</h2>
<p>The program contains open-source Rust crates, each under its own permissive license (MIT, Apache-2.0, ISC, BSD-3-Clause,
Zlib, Unicode-3.0, Unlicense). <code>THIRD-PARTY-LICENSES.txt</code>, attached to each release and installed in
<code>/usr/share/doc/mt-web/</code>, lists every crate with its version and license text. OpenSSL is not built in: the program
uses Ubuntu's own <code>libssl3</code> package.</p>
<p>Not made or supported by MikroTik. MikroTik and RouterOS are trademarks of SIA Mikrotikls.</p>
</section>""")
    page = f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>MikroTik Web Overseer {v} - Manual</title>
<style>{CSS}</style></head><body>
{chr(10).join(parts)}
</body></html>
"""
    pathlib.Path(target).parent.mkdir(parents=True, exist_ok=True)
    pathlib.Path(target).write_text(page, encoding="utf-8", newline="\n")
    print(f"Wrote {target}: {len(CHAPTERS)} manuals, version {v}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
