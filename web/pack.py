#!/usr/bin/env python3
"""Packs the ROM, the emulator, and the page into one file: pack.py "pace sentence" "copies sentence"."""
import base64, gzip, os, re, sys, urllib.parse, urllib.request
here = os.path.dirname(os.path.abspath(__file__))
data = f"{here}/../project-data"
page, words = open(f"{here}/page.html").read(), open(f"{here}/words.html").read()
words = words.replace("/*PACE*/", sys.argv[1]).replace("/*COPIES*/", sys.argv[2])

def packed(path):
    return base64.b64encode(gzip.compress(open(path, "rb").read(), 9, mtime=0)).decode()

def fonts():
    """Only the letters the page uses, kept between runs."""
    letters = "".join(sorted(set(re.sub(r"<[^>]*>", "", words + page)) | set("BLOOMPlayUnmute")))
    cache = f"{data}/tools/fonts.css"
    if os.path.exists(cache) and open(cache).readline().strip("/* \n") == str(sum(map(ord, letters))): return open(cache).read()
    agent = {"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140 Safari/537.36"}
    get = lambda url: urllib.request.urlopen(urllib.request.Request(url, headers=agent)).read()
    css = ""
    for family in ("Mochiy Pop One", "M PLUS Rounded 1c:wght@500;800"):
        css += get("https://fonts.googleapis.com/css2?display=swap&family=" + family.replace(" ", "+") + "&text=" + urllib.parse.quote(letters)).decode()
    css = re.sub(r"url\((https:[^)]+)\)", lambda m: "url(data:font/woff2;base64," + base64.b64encode(get(m[1])).decode() + ")", css)
    css = f"/* {sum(map(ord, letters))} */\n" + css
    open(cache, "w").write(css)
    return css

for mark, text in (("/*FONTS*/", fonts()), ("<!--WORDS-->", words), ("/*ROM*/", packed(f"{data}/build/longshot.nes")),
                   ("/*NES*/", packed(f"{data}/target/wasm32-unknown-unknown/release/bloom_web.wasm"))):
    assert page.count(mark) == 1, mark
    page = page.replace(mark, text)
open(f"{data}/build/bloom.html", "w").write(page)
print(f"{len(page) / 1e6:.1f} MB")
