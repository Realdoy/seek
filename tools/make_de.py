"""Makes the German website: site/index.html + tools/de.json -> <out>/de/index.html.

Usage: python tools/make_de.py [site folder]   (pages.yml runs it on every deploy)

de.json: "html" maps a piece of index.html to German (exact match, longest first),
"js" maps the texts app.js writes. English text that has no German yet stays English
and is listed as a warning, so a change to the English page never breaks the deploy.
"""
import json, re, sys
from html import unescape
from pathlib import Path

here = Path(__file__).resolve().parent
site = Path(sys.argv[1]) if len(sys.argv) > 1 else here.parent / "site"
data = json.loads((here / "de.json").read_text(encoding="utf-8"))
page = (site / "index.html").read_text(encoding="utf-8")
BASE = "https://realdoy.github.io/seek/"

# Swap each match for a marker first, so German text is never translated again.
done = []
for en in sorted(data["html"], key=len, reverse=True):
    if en not in page:
        print(f"::warning::German page: not found in index.html any more: {en[:90]}")
        continue
    page = page.replace(en, f"\x00{len(done)}\x00")
    done.append(data["html"][en])
page = re.sub(r"\x00(\d+)\x00", lambda m: done[int(m[1])], page)

page = page.replace('<html lang="en">', '<html lang="de">')
page = page.replace(f'<link rel="canonical" href="{BASE}">', f'<link rel="canonical" href="{BASE}de/">')
page = page.replace(f'<meta property="og:url" content="{BASE}">', f'<meta property="og:url" content="{BASE}de/">\n<meta property="og:locale" content="de_DE">')
page = re.sub(r'<a class="lang".*?</a>', '<a class="lang" href="../" hreflang="en" lang="en">English</a>', page)
# files live one folder up
page = re.sub(r'(href|src)="(?!https?:|#|\.\./|data:)(?:\./)?([^"]+)"', r'\1="../\2"', page)

# structured data: the questions Google reads are the ones on the page
faq = [(unescape(q), unescape(a)) for q, a in
       re.findall(r'<details class="q rv"[^>]*><summary>(.*?)<i [^>]*></i></summary><p>(.*?)</p></details>', page)]
ld = {"@context": "https://schema.org", "@type": "FAQPage", "inLanguage": "de", "mainEntity": [
    {"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": a}} for q, a in faq]}
page, n = re.subn(r'<script type="application/ld\+json">\s*\{\s*"@context": "https://schema.org",\s*"@type": "FAQPage".*?</script>',
                  lambda m: '<script type="application/ld+json">\n' + json.dumps(ld, ensure_ascii=False, indent=1) + "\n</script>", page, flags=re.S)
if n != 1 or not faq:
    print("::warning::German page: the FAQ structured data wasn't replaced")

page = page.replace('"../skins.html"', '"../skins.html?de"')

js = json.dumps(data["js"], ensure_ascii=False).replace("</", "<\\/")
page = page.replace('<script src="../app.js', f"<script>window.SEEK_T = {js};</script>\n<script src=\"../app.js")

(site / "de").mkdir(exist_ok=True)
(site / "de" / "index.html").write_text(page, encoding="utf-8", newline="\n")
print(f"de/index.html: {len(done)} of {len(data['html'])} texts, {len(faq)} questions")
