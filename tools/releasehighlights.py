#!/usr/bin/env python3
"""Generate the three-card release highlights strip from the generated notes."""
import argparse
import json
import re
from html import escape
from pathlib import Path

SANS = "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"


def clean(text):
    text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
    text = text.replace("**", "").replace("__", "").replace("`", "")
    text = text.replace("\u2014", "-").replace("\u2013", "-")
    text = re.sub(r"\s+", " ", text).strip()
    return text


def shorten(text, limit=142):
    text = clean(text)
    if len(text) <= limit:
        return text
    cut = text[:limit].rsplit(" ", 1)[0].rstrip(" ,;:.")
    return cut + "..."


def wrap(text, width=37, max_lines=4):
    words = text.split()
    lines = []
    current = ""
    for word in words:
        trial = f"{current} {word}".strip()
        if len(trial) <= width:
            current = trial
        else:
            if current:
                lines.append(current)
            current = word
        if len(lines) == max_lines:
            break
    if current and len(lines) < max_lines:
        lines.append(current)
    if len(lines) == max_lines:
        joined = " ".join(lines)
        if len(joined) < len(text) and not joined.endswith("..."):
            last = lines[-1]
            lines[-1] = (last[: max(0, width - 3)].rstrip() + "...") if len(last) >= width - 3 else last
    return lines[:max_lines]


def card(x, index, text):
    lines = wrap(shorten(text))
    tspans = []
    for i, line in enumerate(lines):
        y = 130 + i * 22
        tspans.append(
            f'<text x="{x + 20}" y="{y}" font-family="{SANS}" font-size="16" font-weight="600" fill="#15120E">{escape(line)}</text>'
        )
    body = "\n      ".join(tspans) if tspans else ""
    return f"""    <g>
      <rect x="{x}" y="62" width="352" height="170" rx="18" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <circle cx="{x + 34}" cy="94" r="14" fill="#2747FF"/>
      <text x="{x + 34}" y="99" font-family="{MONO}" font-size="12" font-weight="700" fill="#FFF7EA" text-anchor="middle">0{index}</text>
      <line x1="{x + 58}" y1="94" x2="{x + 112}" y2="94" stroke="#2747FF" stroke-opacity="0.35" stroke-width="2"/>
      {body}
    </g>"""


def render(highlights, tag):
    cards = "\n".join(card(44 + i * 380, i + 1, text) for i, text in enumerate(highlights[:3]))
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="256" viewBox="0 0 1200 256" role="img" aria-label="Release highlights for TinyDroid-Next {escape(tag)}">
  <title>Release highlights for TinyDroid-Next {escape(tag)}</title>
  <style>
    .dot {{ animation: pulse 2.4s ease-in-out infinite; }}
    @keyframes pulse {{ 0%, 100% {{ opacity: 0.45; }} 50% {{ opacity: 1; }} }}
    @media (prefers-reduced-motion: reduce) {{ * {{ animation: none !important; }} }}
  </style>
  <rect width="1200" height="256" rx="22" fill="#FFF7EA"/>
  <circle cx="49" cy="35" r="6" fill="#2747FF" class="dot"/>
  <text x="64" y="40" font-family="{MONO}" font-size="14" font-weight="700" letter-spacing="2.4" fill="#2747FF">WHAT CHANGED</text>
  <text x="1156" y="40" font-family="{MONO}" font-size="13" fill="#6E6456" text-anchor="end">{escape(tag)}</text>
{cards}
  <rect x="1" y="1" width="1198" height="254" rx="21" fill="none" stroke="#15120E" stroke-opacity="0.08"/>
</svg>
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--data", type=Path, default=None)
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()
    out = args.out or Path("assets/releases") / args.tag / "release-highlights.svg"
    highlights = []
    if args.data and args.data.is_file():
        raw = args.data.read_text(encoding="utf-8").strip()
        if raw:
            loaded = json.loads(raw)
            if isinstance(loaded, list):
                highlights = [str(item) for item in loaded if str(item).strip()]
    if not highlights:
        highlights = [
            "Hardware support updated for Linux, Windows, and the browser.",
            "Signed update flow verified before publishing.",
            "Release automation and documentation refreshed.",
        ]
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(render(highlights, args.tag), encoding="utf-8")
    print(out)


if __name__ == "__main__":
    main()
