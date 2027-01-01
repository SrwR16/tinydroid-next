#!/usr/bin/env python3
"""Generate the stable animated release banner used by release notes.

Writes assets/releases/<tag>/release-note.svg. Only the version tag changes
between releases; the layout, mascot, palette, and wording stay the same.
"""
import argparse
from html import escape
from pathlib import Path


TEMPLATE = """<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="400" viewBox="0 0 1200 400" role="img" aria-labelledby="title desc">
  <title id="title">TinyDroid-Next {tag} release</title>
  <desc id="desc">The Tinydroid mascot next to TinyDroid-Next {tag}. Android 11 apps without the phone.</desc>
  <defs>
    <clipPath id="frame">
      <rect width="1200" height="400" rx="22"/>
    </clipPath>
    <style>
      .sans {{ font-family: ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif; }}
      .mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }}
      .eye {{ animation: blink 4.5s infinite; }}
      .pupil {{ animation: look 7s ease-in-out infinite; }}
      .bob {{ animation: bob 3.2s ease-in-out infinite; }}
      .orbit {{ transform-origin: 245px 205px; animation: spin 34s linear infinite; }}
      .beat {{ transform-origin: 245px 205px; animation: beat 3.2s ease-in-out infinite; }}
      .drift {{ animation: drift 9s ease-in-out infinite; }}
      @keyframes blink {{ 0%, 92%, 100% {{ transform: scaleY(1); }} 95% {{ transform: scaleY(0.08); }} }}
      @keyframes look {{ 0%, 30%, 100% {{ transform: translate(0, 0); }} 40%, 55% {{ transform: translate(-9px, 4px); }} 65%, 80% {{ transform: translate(-3px, -6px); }} }}
      @keyframes bob {{ 50% {{ transform: translateY(-8px); }} }}
      @keyframes spin {{ from {{ transform: rotate(0deg); }} to {{ transform: rotate(360deg); }} }}
      @keyframes beat {{ 0%, 100% {{ transform: scale(1); opacity: 0.35; }} 50% {{ transform: scale(1.07); opacity: 0.6; }} }}
      @keyframes drift {{ 0%, 100% {{ transform: translateY(0); }} 50% {{ transform: translateY(-6px); }} }}
      @media (prefers-reduced-motion: reduce) {{ * {{ animation: none !important; }} }}
    </style>
  </defs>

  <g clip-path="url(#frame)">
    <rect width="1200" height="400" fill="#FFF7EA"/>

    <!-- blue ring motif from the README banner -->
    <g transform="rotate(-10 1120 330)" opacity="0.9">
      <rect x="1048" y="258" width="220" height="220" rx="68" fill="#2747FF"/>
      <rect x="1034" y="244" width="248" height="248" rx="78" fill="none" stroke="#2747FF" stroke-width="2.4" stroke-opacity="0.55"/>
      <rect x="1018" y="228" width="280" height="280" rx="90" fill="none" stroke="#2747FF" stroke-width="2.4" stroke-opacity="0.38"/>
      <rect x="1000" y="210" width="316" height="316" rx="103" fill="none" stroke="#2747FF" stroke-width="2.4" stroke-opacity="0.24"/>
      <rect x="980" y="190" width="356" height="356" rx="118" fill="none" stroke="#2747FF" stroke-width="2.4" stroke-opacity="0.14"/>
    </g>

    <!-- mascot ring and soft blue field -->
    <circle cx="245" cy="205" r="142" fill="#2747FF" fill-opacity="0.05"/>
    <circle cx="245" cy="205" r="164" fill="none" stroke="#2747FF" stroke-width="2" stroke-opacity="0.26" stroke-dasharray="4 13" class="orbit"/>
    <circle cx="245" cy="205" r="190" fill="none" stroke="#2747FF" stroke-width="2" stroke-opacity="0.12" class="beat"/>
    <circle cx="144" cy="116" r="7" fill="#2747FF" class="drift"/>

    <!-- Tinydroid mascot -->
    <g transform="translate(100 60) scale(1.45)">
      <g transform="translate(-16.05 -21.27) scale(1.1605)" class="bob">
        <rect x="54" y="140" width="29" height="42" rx="11" fill="#2747FF" transform="rotate(10 68 160)"/>
        <rect x="113" y="138" width="29" height="42" rx="11" fill="#2747FF" transform="rotate(-17 127 158)"/>
        <rect x="26" y="34" width="148" height="126" rx="43" fill="#2747FF" transform="rotate(-6 100 97)"/>
        <g class="eye" style="transform-origin:76px 96px">
          <circle cx="76" cy="96" r="18" fill="#FFF7EA"/>
          <circle class="pupil" cx="82.8" cy="96" r="8.5" fill="#15120E"/>
        </g>
        <g class="eye" style="transform-origin:128px 86px">
          <circle cx="128" cy="86" r="28" fill="#FFF7EA"/>
          <circle class="pupil" cx="138.5" cy="86" r="13.5" fill="#15120E"/>
        </g>
      </g>
    </g>

    <!-- release identity -->
    <text x="432" y="102" class="mono" font-size="14" font-weight="700" letter-spacing="2.6" fill="#2747FF">RELEASE NOTES</text>
    <text x="430" y="178" class="sans" font-size="60" font-weight="800" letter-spacing="-1.6" fill="#15120E">TinyDroid<tspan fill="#2747FF">-Next</tspan></text>
    <text x="430" y="266" class="sans" font-size="76" font-weight="800" letter-spacing="-2" fill="#2747FF">{tag}</text>
    <text x="432" y="305" class="sans" font-size="21" font-weight="500" fill="#6E6456">Android 11 apps without the phone.</text>

    <g class="mono" font-size="13" font-weight="600" fill="#15120E">
      <rect x="432" y="326" width="206" height="34" rx="17" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <text x="535" y="348" text-anchor="middle">Windows · Linux · Browser</text>
      <rect x="650" y="326" width="188" height="34" rx="17" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <text x="744" y="348" text-anchor="middle">Ed25519 signed updates</text>
      <rect x="850" y="326" width="158" height="34" rx="17" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <text x="929" y="348" text-anchor="middle">Android 11 / API 30</text>
    </g>

    <text x="1136" y="66" class="mono" font-size="13" fill="#6E6456" text-anchor="end">github.com/SrwR16/tinydroid-next</text>
  </g>
  <rect x="1" y="1" width="1198" height="398" rx="21" fill="none" stroke="#15120E" stroke-opacity="0.08"/>
</svg>
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--tag", default="")
    ap.add_argument("--out", type=Path, default=None)
    args = ap.parse_args()
    tag = args.tag or f"v{args.version}"
    out = args.out or Path("assets/releases") / tag / "release-note.svg"
    svg = TEMPLATE.format(version=escape(args.version), tag=escape(tag))
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(svg, encoding="utf-8")
    print(out)


if __name__ == "__main__":
    main()
