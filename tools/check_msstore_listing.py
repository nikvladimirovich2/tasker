#!/usr/bin/env python3
"""Checks docs/store/msstore/<lang>.md against Partner Center field limits (conservative values).

    python tools/check_msstore_listing.py
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIR = ROOT / "docs" / "store" / "msstore"
LANGS = ["en-US", "ru-RU", "sr-Latn-RS", "sr-Cyrl-RS", "zh-Hans-CN"]
LIMITS = {  # field -> (max chars of the field, max chars of one item, max items)
    "Product name": (256, None, None),
    "Short description": (1000, None, None),
    "Description": (10000, None, None),
    "What's new in this version": (1500, None, None),
    "Product features": (None, 200, 20),
    "Screenshot captions": (None, 200, 10),
    "Search terms": (None, 30, 7),
    "Additional system requirements": (None, 200, 11),
    "Copyright and trademark info": (200, None, None),
    "Additional license terms": (10000, None, None),
    "Developed by": (255, None, None),
}


def fields(text):
    parts = re.split(r"^## (.+)$", text, flags=re.M)
    return {parts[i].strip(): parts[i + 1].strip() for i in range(1, len(parts), 2)}


def items(field, value):
    if field == "Search terms":
        return [t.strip() for t in value.split(";") if t.strip()]
    if field == "Additional system requirements":
        return [line for line in value.splitlines() if line.strip()]
    return [re.sub(r"^\d+\.\s*", "", line) for line in value.splitlines() if line.strip()]


def main():
    errors = []
    names = set()
    for lang in LANGS:
        f = fields((DIR / f"{lang}.md").read_text(encoding="utf-8"))
        for field, (total, one, count) in LIMITS.items():
            v = f.get(field)
            if not v:
                errors.append(f"{lang}: '{field}' is missing")
                continue
            if total and len(v) > total:
                errors.append(f"{lang}: '{field}' {len(v)} > {total} chars")
            if one:
                it = items(field, v)
                if count and len(it) > count:
                    errors.append(f"{lang}: '{field}' {len(it)} items > {count}")
                for x in it:
                    if len(x) > one:
                        errors.append(f"{lang}: '{field}' item {len(x)} > {one} chars: {x[:40]}…")
            if field == "Search terms" and sum(len(t.split()) for t in items(field, v)) > 21:
                errors.append(f"{lang}: search terms have more than 21 words")
        names.add(f.get("Product name"))
        print(f"{lang}: description {len(f.get('Description', ''))} chars, short {len(f.get('Short description', ''))}, "
              f"{len(items('Product features', f.get('Product features', '')))} features")
    if len(names) != 1:
        errors.append(f"product names differ: {names} (each must be reserved in Partner Center)")
    if errors:
        sys.exit("\n".join(errors))
    print("OK")


if __name__ == "__main__":
    main()
