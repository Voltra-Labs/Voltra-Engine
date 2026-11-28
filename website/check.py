#!/usr/bin/env python3
"""Check site pages: shared-link tags, and that internal links resolve.

Usage:
  python3 website/check.py website
  python3 website/check.py _site --require-demos
"""

from __future__ import annotations

import argparse
import sys
from html.parser import HTMLParser
from pathlib import Path

PUBLIC = "https://fanalor-labs.github.io/Fanalor-Engine"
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
        self.refs: list[tuple[str, str]] = []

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


def local_target(page: Path, ref: str, root: Path) -> Path | None:
    if ref.startswith(("http://", "https://", "mailto:", "#", "data:")):
        return None
    path = ref.split("#", 1)[0].split("?", 1)[0]
    if path == "":
        return None
    return (page.parent / path).resolve()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--require-demos", action="store_true")
    args = parser.parse_args()
    root = args.root.resolve()
    errors: list[str] = []
    pages = sorted(root.glob("*.html"))
    if not pages:
        errors.append(f"no html pages in {root}")

    seen: set[str] = set()
    for page in pages:
        if page.name in SKIP_PAGES:
            continue
        seen.add(page.name)
        parsed = Page()
        parsed.feed(page.read_text(encoding="utf-8"))
        where = page.name
        if parsed.lang != "en":
            errors.append(f"{where}: html lang is {parsed.lang!r}, want en")
        if not parsed.title.strip():
            errors.append(f"{where}: missing title")
        for kind, name in REQUIRED_META:
            found = [item for item in parsed.metas if item[0] == kind and item[1] == name]
            if not found or not found[0][2].strip():
                errors.append(f"{where}: missing meta {name}")
        image = next((item[2] for item in parsed.metas if item[1] == "og:image"), "")
        if image != f"{PUBLIC}/assets/og.png":
            errors.append(f"{where}: og:image is {image!r}")
        expected = f"{PUBLIC}/" if page.name == "index.html" else f"{PUBLIC}/{page.name}"
        if parsed.canonical != expected:
            errors.append(f"{where}: canonical is {parsed.canonical!r}, want {expected}")
        og_url = next((item[2] for item in parsed.metas if item[1] == "og:url"), "")
        if og_url != expected:
            errors.append(f"{where}: og:url is {og_url!r}, want {expected}")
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
        for name in seen:
            if name == "404.html":
                continue
            loc = f"{PUBLIC}/" if name == "index.html" else f"{PUBLIC}/{name}"
            if loc not in text:
                errors.append(f"sitemap.xml missing {loc}")
    else:
        errors.append("sitemap.xml missing")

    og = root / "assets" / "og.png"
    if not og.is_file():
        errors.append("assets/og.png missing")

    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"{len(seen)} pages ok in {root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
