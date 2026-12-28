#!/usr/bin/env python3
"""Builds the site's folder: pack.py "pace sentence" "copies sentence" [https://address/ to share it from]."""

import base64, gzip, json, os, re, shutil, sys, urllib.parse, urllib.request

here = os.path.dirname(os.path.abspath(__file__))
data = f"{here}/../project-data"
site = f"{data}/build/site"
ICONS = (
    "favicon.ico",
    "favicon.svg",
    "apple-touch-icon.png",
    "icon-192.png",
    "icon-512.png",
    "icon-maskable-512.png",
    "logo.png",
)
read = lambda name: open(f"{here}/{name}").read()
page, footer = read("page.html"), read("footer.html")
words = read("words.html").replace("/*PACE*/", sys.argv[1]).replace("/*COPIES*/", sys.argv[2])
address = sys.argv[3] if len(sys.argv) > 3 else ""


def packed(path):
    return base64.b64encode(gzip.compress(open(path, "rb").read(), 9, mtime=0)).decode()


def fonts():
    """Only the letters the page uses, kept between runs."""
    letters = "".join(sorted(set(re.sub(r"<[^>]*>", "", words + footer + page))))
    cache = f"{data}/tools/fonts.css"
    if os.path.exists(cache) and open(cache).readline().strip("/* \n") == str(
        sum(map(ord, letters))
    ):
        return open(cache).read()
    agent = {
        "User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140 Safari/537.36"
    }
    get = lambda url: urllib.request.urlopen(urllib.request.Request(url, headers=agent)).read()
    css = ""
    for family in ("Mochiy Pop One", "M PLUS Rounded 1c:wght@500;800"):
        css += get(
            "https://fonts.googleapis.com/css2?display=swap&family="
            + family.replace(" ", "+")
            + "&text="
            + urllib.parse.quote(letters)
        ).decode()
    css = re.sub(
        r"url\((https:[^)]+)\)",
        lambda m: "url(data:font/woff2;base64," + base64.b64encode(get(m[1])).decode() + ")",
        css,
    )
    css = f"/* {sum(map(ord, letters))} */\n" + css
    open(cache, "w").write(css)
    return css


share = (
    f'''<link rel="canonical" href="{address}">
<meta property="og:title" content="BUNNY BLAST">
<meta property="og:description" content="A first-person NES game. Love the grumpy imps until they smile.">
<meta property="og:type" content="website">
<meta property="og:url" content="{address}">
<meta property="og:image" content="{address}share.png">
<meta property="og:image:alt" content="The BUNNY BLAST title screen, and a smiling purple imp in a pink castle courtyard">
<meta name="twitter:card" content="summary_large_image">'''
    if address
    else ""
)
for mark, text in (
    ("/*FONTS*/", fonts()),
    ("<!--WORDS-->", words),
    ("<!--FOOTER-->", footer),
    ("<!--SHARE-->\n", share and share + "\n"),
    ("/*ROM*/", packed(f"{data}/build/longshot.nes")),
    ("/*NES*/", packed(f"{data}/build/nes.wasm")),
):
    assert page.count(mark) == 1, mark
    page = page.replace(mark, text)

shutil.rmtree(site, ignore_errors=True)
os.makedirs(site)
open(f"{site}/index.html", "w").write(page)
shutil.copy(f"{data}/build/longshot.nes", f"{site}/bunny-blast.nes")
for name in ICONS + ("share.png",):
    if os.path.exists(f"{here}/icons/{name}"):
        shutil.copy(f"{here}/icons/{name}", site)
json.dump(
    {
        "name": "BUNNY BLAST",
        "short_name": "BUNNY BLAST",
        "start_url": ".",
        "display": "standalone",
        "background_color": "#fff3fb",
        "theme_color": "#fff3fb",
        "icons": [
            {"src": "icon-192.png", "sizes": "192x192", "type": "image/png"},
            {"src": "icon-512.png", "sizes": "512x512", "type": "image/png"},
            {
                "src": "icon-maskable-512.png",
                "sizes": "512x512",
                "type": "image/png",
                "purpose": "maskable",
            },
        ],
    },
    open(f"{site}/site.webmanifest", "w"),
    indent=2,
)
print(f"{len(page) / 1e6:.1f} MB page,", ", ".join(sorted(os.listdir(site))))
