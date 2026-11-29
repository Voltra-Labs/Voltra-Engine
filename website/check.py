#!/usr/bin/env python3
"""Check site pages: shared-link tags, languages, and that internal links resolve.

Usage:
  python3 website/check.py website
  python3 website/check.py _site --require-demos

English pages live at the site root. Spanish (Spain) pages mirror them under es/.
"""

from __future__ import annotations

import argparse
import sys
from html.parser import HTMLParser
from pathlib import Path

PUBLIC = "https://fanalor.dev/Fanalor-Engine"
SKIP_PAGES = {"og.html"}
REQUIRED_META = (
    ("name", "description"),
    ("property", "og:title"),
    ("property", "og:description"),
    ("property", "og:image"),
    ("property", "og:url"),
    ("name", "twitter:card"),
)


class Page(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.lang = ""
        self.title = ""
        self._in_title = False
        self.metas: list[tuple[str, str, str]] = []
        self.canonical = ""
        self.alternates: dict[str, str] = {}
        self.refs: list[tuple[str, str]] = []
        self.lang_nav = False
        self._in_lang = False

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr = {key: value or "" for key, value in attrs}
        if tag == "html":
            self.lang = attr.get("lang", "")
        elif tag == "title":
            self._in_title = True
        elif tag == "meta":
            kind = "property" if "property" in attr else "name"
            self.metas.append((kind, attr.get(kind, ""), attr.get("content", "")))
        elif tag == "link" and attr.get("rel") == "canonical":
            self.canonical = attr.get("href", "")
        elif tag == "link" and attr.get("rel") == "alternate":
            self.alternates[attr.get("hreflang", "")] = attr.get("href", "")
        elif tag == "nav" and attr.get("class") == "lang":
            self.lang_nav = True
            self._in_lang = True
        elif tag in {"a", "iframe", "img", "script", "link"}:
            ref = attr.get("href") or attr.get("src") or attr.get("data-src") or ""
            if ref:
                self.refs.append((tag, ref))

    def handle_data(self, data: str) -> None:
        if self._in_title:
            self.title += data

    def handle_endtag(self, tag: str) -> None:
        if tag == "title":
            self._in_title = False
        elif tag == "nav" and self._in_lang:
            self._in_lang = False


def local_target(page: Path, ref: str, root: Path) -> Path | None:
    if ref.startswith(("http://", "https://", "mailto:", "#", "data:")):
        return None
    path = ref.split("#", 1)[0].split("?", 1)[0]
    if path == "":
        return None
    return (page.parent / path).resolve()


def public_urls(name: str) -> tuple[str, str]:
    """English and Spanish absolute URLs for one page file name."""
    if name == "index.html":
        return f"{PUBLIC}/", f"{PUBLIC}/es/"
    return f"{PUBLIC}/{name}", f"{PUBLIC}/es/{name}"


def html_pages(directory: Path) -> list[Path]:
    if not directory.is_dir():
        return []
    return sorted(page for page in directory.glob("*.html") if page.name not in SKIP_PAGES)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--require-demos", action="store_true")
    args = parser.parse_args()
    root = args.root.resolve()
    errors: list[str] = []
    english = html_pages(root)
    spanish_dir = root / "es"
    spanish = html_pages(spanish_dir)
    if not english:
        errors.append(f"no html pages in {root}")
    if not spanish:
        errors.append(f"no html pages in {spanish_dir}")

    english_names = {page.name for page in english}
    spanish_names = {page.name for page in spanish}
    for name in sorted(english_names - spanish_names):
        errors.append(f"missing Spanish page es/{name}")
    for name in sorted(spanish_names - english_names):
        errors.append(f"es/{name} has no English page")

    pages = [(page, "en") for page in english] + [(page, "es") for page in spanish]
    for page, language in pages:
        parsed = Page()
        parsed.feed(page.read_text(encoding="utf-8"))
        where = str(page.relative_to(root))
        en_url, es_url = public_urls(page.name)
        expected = es_url if language == "es" else en_url
        if parsed.lang != language:
            errors.append(f"{where}: html lang is {parsed.lang!r}, want {language}")
        if not parsed.title.strip():
            errors.append(f"{where}: missing title")
        for kind, name in REQUIRED_META:
            found = [item for item in parsed.metas if item[0] == kind and item[1] == name]
            if not found or not found[0][2].strip():
                errors.append(f"{where}: missing meta {name}")
        image = next((item[2] for item in parsed.metas if item[1] == "og:image"), "")
        if image != f"{PUBLIC}/assets/og.png":
            errors.append(f"{where}: og:image is {image!r}")
        if parsed.canonical != expected:
            errors.append(f"{where}: canonical is {parsed.canonical!r}, want {expected}")
        og_url = next((item[2] for item in parsed.metas if item[1] == "og:url"), "")
        if og_url != expected:
            errors.append(f"{where}: og:url is {og_url!r}, want {expected}")
        locale = next((item[2] for item in parsed.metas if item[1] == "og:locale"), "")
        want_locale = "es_ES" if language == "es" else "en_US"
        if locale != want_locale:
            errors.append(f"{where}: og:locale is {locale!r}, want {want_locale}")
        for code, href in (("en", en_url), ("es", es_url), ("x-default", en_url)):
            found = parsed.alternates.get(code, "")
            if found != href:
                errors.append(f"{where}: hreflang {code} is {found!r}, want {href}")
        if not parsed.lang_nav:
            errors.append(f"{where}: missing language switcher")
        if page.name == "index.html":
            other = "../index.html" if language == "es" else "es/index.html"
        else:
            other = f"../{page.name}" if language == "es" else f"es/{page.name}"
        if not any(ref == other for _, ref in parsed.refs):
            errors.append(f"{where}: language switcher does not link to {other}")
        for tag, ref in parsed.refs:
            target = local_target(page, ref, root)
            if target is None:
                continue
            try:
                target.relative_to(root)
            except ValueError:
                errors.append(f"{where}: {tag} {ref} leaves the site")
                continue
            demo = "demos/" in ref
            if target.exists():
                continue
            if demo and not args.require_demos:
                continue
            errors.append(f"{where}: {tag} {ref} -> missing {target.relative_to(root)}")

    if args.require_demos:
        for name in ("platformer", "breakout", "dodge"):
            demo = root / "demos" / name
            for filename in ("index.html", "game.js", "game_bg.wasm", "game.pak"):
                if not (demo / filename).is_file():
                    errors.append(f"demos/{name}/{filename} missing from assembled site")

    sitemap = root / "sitemap.xml"
    if sitemap.is_file():
        text = sitemap.read_text(encoding="utf-8")
        for name in sorted(english_names):
            if name == "404.html":
                continue
            en_url, es_url = public_urls(name)
            if en_url not in text:
                errors.append(f"sitemap.xml missing {en_url}")
            if es_url not in text:
                errors.append(f"sitemap.xml missing {es_url}")
    else:
        errors.append("sitemap.xml missing")

    og = root / "assets" / "og.png"
    if not og.is_file():
        errors.append("assets/og.png missing")

    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"{len(pages)} pages ok in {root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
