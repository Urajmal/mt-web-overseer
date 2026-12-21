#!/bin/bash
# Writes CHANGELOG.md from packaging/debian/changelog, which stays the only source.
# The About page and release.sh read the Debian file; GitHub readers see CHANGELOG.md.
# tests/docs.rs fails when CHANGELOG.md is not what this script makes, so run it after every new entry:
#
#   bash packaging/changelog-md.sh
set -euo pipefail
cd "$(dirname "$0")/.."

awk '
BEGIN {
  split("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", m, " ")
  for (i = 1; i <= 12; i++) month[m[i]] = sprintf("%02d", i)
  print "# Changelog"
  print ""
  print "All published and unpublished versions of MikroTik Web Overseer (`mt-web`), newest first."
  print "Made from `packaging/debian/changelog` by `packaging/changelog-md.sh`. Do not edit by hand."
}
# < and > would be read as HTML on GitHub.
function flush() {
  if (item == "") return
  gsub(/</, "\\&lt;", item); gsub(/>/, "\\&gt;", item)
  items = items "- " item "\n"; item = ""
}
/^mt-web \(/ {
  version = $2; gsub(/[()]/, "", version); sub(/-[0-9]+$/, "", version)
  items = ""; item = ""; next
}
/^  \* / { flush(); item = substr($0, 5); next }
/^    [^ ]/ { item = item " " substr($0, 5); next }
/^ -- / {
  flush()
  # " -- name <mail>  Mon, 21 Dec 2026 07:00:00 +0000"
  n = split($0, w, " ")
  date = w[n - 2] "-" month[w[n - 3]] "-" sprintf("%02d", w[n - 4])
  printf "\n## %s (%s)\n\n%s", version, date, items
}
' packaging/debian/changelog > CHANGELOG.md
echo "Wrote CHANGELOG.md ($(grep -c '^## ' CHANGELOG.md) versions)"
