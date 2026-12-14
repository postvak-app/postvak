#!/usr/bin/env bash
# Assemble postvak.pataar.nl: the landing page from postvak-app/website at the root, this book under /docs/.
#
# Usage: docs/site.sh WEBSITE OUT
#   WEBSITE is a checkout of postvak-app/website, OUT the directory to write (emptied first). The pages the book used to
#   serve at the root get a redirect into /docs/, since released binaries and old links still point there.
set -euo pipefail

website=$(realpath "${1:?usage: site.sh WEBSITE OUT}")
out=${2:?usage: site.sh WEBSITE OUT}
book=$(dirname "$(realpath "$0")")

rm -rf "$out"
mkdir -p "$out"
out=$(realpath "$out")

cp -r "$website"/. "$out"/
rm -rf "$out"/.git "$out"/.github "$out"/README.md

mdbook build "$book" --dest-dir "$out/docs"

# mdBook gives every page the book's description and no canonical URL, so each page gets its own from descriptions.tsv.
for page in "$out"/docs/*.html; do
    name=$(basename "$page")
    # The menu bar's title is an <h1> on every page, next to the page's own heading; one <h1> per page reads better to search engines.
    perl -0pi -e 's{<h1 class="menu-title">(.*?)</h1>}{<p class="menu-title">$1</p>}s' "$page"
    case $name in 404.html | print.html | toc.html) continue ;; esac
    description=$(awk -F'\t' -v name="$name" '$1 == name { print $2 }' "$book/descriptions.tsv")
    [ -n "$description" ] || { echo "docs/descriptions.tsv has no description for $name" >&2; exit 1; }
    url="https://postvak.pataar.nl/docs/$name"
    [ "$name" = index.html ] && url=https://postvak.pataar.nl/docs/
    DESCRIPTION=$description URL=$url perl -pi -e '
        s{<meta (name="description"|property="og:description") content="[^"]*">}{<meta $1 content="$ENV{DESCRIPTION}">};
        s{(<meta name="description"[^>]*>)}{$1\n        <link rel="canonical" href="$ENV{URL}">\n        <meta property="og:url" content="$ENV{URL}">};
    ' "$page"
done

for page in "$out"/docs/*.html; do
    name=$(basename "$page")
    [ -e "$out/$name" ] && continue
    # The book is built with site-url /docs/, so its 404 page loads its styles from any path.
    [ "$name" = 404.html ] && cp "$page" "$out/404.html" && continue
    target="/docs/$name"
    cat >"$out/$name" <<EOF
<!doctype html>
<meta charset="utf-8">
<meta name="robots" content="noindex">
<title>Moved to $target</title>
<link rel="canonical" href="$target">
<meta http-equiv="refresh" content="0; url=$target">
<script>location.replace("$target" + location.hash)</script>
<a href="$target">$target</a>
EOF
done

{
    echo '<?xml version="1.0" encoding="UTF-8"?>'
    echo '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
    echo '<url><loc>https://postvak.pataar.nl/</loc></url>'
    for page in "$website"/*.html; do
        name=$(basename "$page")
        case $name in 404.html | index.html) continue ;; esac
        echo "<url><loc>https://postvak.pataar.nl/$name</loc></url>"
    done
    echo '<url><loc>https://postvak.pataar.nl/docs/</loc></url>'
    for page in "$out"/docs/*.html; do
        name=$(basename "$page")
        case $name in 404.html | index.html | print.html | toc.html) continue ;; esac
        echo "<url><loc>https://postvak.pataar.nl/docs/$name</loc></url>"
    done
    echo '</urlset>'
} >"$out/sitemap.xml"
