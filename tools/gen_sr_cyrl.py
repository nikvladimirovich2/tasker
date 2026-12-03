#!/usr/bin/env python3
"""Generate locales/sr-Cyrl.ftl from locales/sr-Latn.ftl (Serbian Latin -> Cyrillic).

Only message text is transliterated: keys, variant keys ([one]) and placeables ({ $n }) stay as-is.
Run after every change of sr-Latn.ftl; CI fails if the committed file is out of date.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "locales" / "sr-Latn.ftl"
DST = ROOT / "locales" / "sr-Cyrl.ftl"

DIGRAPHS = {"lj": "љ", "Lj": "Љ", "LJ": "Љ", "nj": "њ", "Nj": "Њ", "NJ": "Њ", "dž": "џ", "Dž": "Џ", "DŽ": "Џ"}
SINGLE = dict(zip(
    "abvgdđežzijklmnoprstćufhcčšABVGDĐEŽZIJKLMNOPRSTĆUFHCČŠ",
    "абвгдђежзијклмнопрстћуфхцчшАБВГДЂЕЖЗИЈКЛМНОПРСТЋУФХЦЧШ",
))
# Words that must stay Latin (product names, command names, technical tokens).
KEEP = {"Tasker", "tasker", "Tasks", "schedule", "Windows", "JSON", "Wayland", "OpenGL", "D", "ctrl", "alt", "KeyN", "add", "h", "m", "min", "d"}


def translit_word(w: str) -> str:
    if w in KEEP:
        return w
    out, i = [], 0
    while i < len(w):
        two = w[i:i + 2]
        if two in DIGRAPHS:
            out.append(DIGRAPHS[two]); i += 2
        else:
            out.append(SINGLE.get(w[i], w[i])); i += 1
    return "".join(out)


def translit_text(text: str) -> str:
    # keep placeables and "--add" style tokens untouched
    parts = re.split(r"(\{[^}]*\}|--\w+|\$\w+)", text)
    res = []
    for p in parts:
        if p.startswith("{") or p.startswith("--") or p.startswith("$"):
            res.append(p)
        else:
            res.append(re.sub(r"[A-Za-zĐđŽžĆćČčŠš]+", lambda m: translit_word(m.group(0)), p))
    return "".join(res)


def convert(src: str) -> str:
    lines = []
    for line in src.splitlines():
        if line.startswith("#") or not line.strip() or line.strip() == "}":
            if line.startswith("# Tasker"):
                line = "# Tasker — српски (ћирилица). GENERATED from sr-Latn.ftl by tools/gen_sr_cyrl.py, do not edit."
            lines.append(line)
            continue
        m = re.match(r"^([a-z][a-z0-9_-]*)( = )(.*)$", line)
        if m:
            key, eq, value = m.groups()
            if key.startswith("kw-"):
                # keywords: Cyrillic forms first, the Latin ones stay usable too
                latin = [x.strip() for x in value.split(",")]
                cyr = [translit_word(x) if x not in ("-",) else x for x in latin]
                merged = []
                for x in cyr + latin:
                    if x not in merged:
                        merged.append(x)
                if merged != ["-"]:
                    merged = [x for x in merged if x != "-"] or ["-"]
                lines.append(f"{key}{eq}{', '.join(merged)}")
            else:
                lines.append(f"{key}{eq}{translit_text(value)}")
            continue
        m = re.match(r"^(\s*\*?\[[a-z]+\] ?)(.*)$", line)
        if m:
            lines.append(m.group(1) + translit_text(m.group(2)))
            continue
        lines.append(translit_text(line))
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    out = convert(SRC.read_text(encoding="utf-8"))
    if "--check" in sys.argv:
        if DST.read_text(encoding="utf-8") != out:
            sys.exit("locales/sr-Cyrl.ftl is out of date: run python tools/gen_sr_cyrl.py")
        print("sr-Cyrl.ftl is up to date")
    else:
        DST.write_text(out, encoding="utf-8", newline="\n")
        print(f"wrote {DST}")
