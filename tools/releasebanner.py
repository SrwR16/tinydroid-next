#!/usr/bin/env python3
"""Generate a compact animated SVG banner for a TinyDroid-Next release."""
import argparse
from html import escape
from pathlib import Path


TEMPLATE = """<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="460" viewBox="0 0 1200 460" role="img" aria-labelledby="title desc">
  <title id="title">TinyDroid-Next {tag}</title>
  <desc id="desc">Animated release card for TinyDroid-Next version {version}</desc>
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#060913"/>
      <stop offset="0.55" stop-color="#0B1226"/>
      <stop offset="1" stop-color="#140B25"/>
    </linearGradient>
    <linearGradient id="brand" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#7C9CFF"/>
      <stop offset="0.55" stop-color="#22D3EE"/>
      <stop offset="1" stop-color="#F472B6"/>
    </linearGradient>
    <linearGradient id="version" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#FFFFFF"/>
      <stop offset="0.6" stop-color="#DCE6FF"/>
      <stop offset="1" stop-color="#7C9CFF"/>
    </linearGradient>
    <linearGradient id="phone" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#1B2742"/>
      <stop offset="1" stop-color="#0B1224"/>
    </linearGradient>
    <linearGradient id="card" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.10"/>
      <stop offset="1" stop-color="#FFFFFF" stop-opacity="0.03"/>
    </linearGradient>
    <radialGradient id="glowA" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#4F7CFF" stop-opacity="0.42"/>
      <stop offset="1" stop-color="#4F7CFF" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glowB" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#22D3EE" stop-opacity="0.28"/>
      <stop offset="1" stop-color="#22D3EE" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glowC" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#F472B6" stop-opacity="0.25"/>
      <stop offset="1" stop-color="#F472B6" stop-opacity="0"/>
    </radialGradient>
    <pattern id="grid" width="44" height="44" patternUnits="userSpaceOnUse">
      <path d="M44 0H0V44" fill="none" stroke="#7C9CFF" stroke-opacity="0.08" stroke-width="1"/>
    </pattern>
    <filter id="soft" x="-50%" y="-50%" width="200%" height="200%">
      <feGaussianBlur stdDeviation="22"/>
    </filter>
    <style>
      .title {{ font-family: ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif; }}
      .mono {{ font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }}
      .float {{ animation: float 7s ease-in-out infinite; }}
      .float2 {{ animation: float 9s ease-in-out -3s infinite; }}
      .float3 {{ animation: float 8s ease-in-out -5s infinite; }}
      .pulse {{ animation: pulse 2.4s ease-in-out infinite; }}
      .orbit {{ transform-origin: 930px 230px; animation: spin 26s linear infinite; }}
      .orbit-rev {{ transform-origin: 930px 230px; animation: spin-rev 34s linear infinite; }}
      .scan {{ animation: scan 4.8s ease-in-out infinite; }}
      .bar {{ transform-origin: left center; animation: bar 3.6s ease-in-out infinite; }}
      .shimmer {{ animation: shimmer 5s linear infinite; }}
      .drift {{ animation: drift 12s ease-in-out infinite; }}
      @keyframes float {{ 0%,100% {{ transform: translateY(0); }} 50% {{ transform: translateY(-9px); }} }}
      @keyframes pulse {{ 0%,100% {{ opacity: 0.45; transform: scale(0.86); }} 50% {{ opacity: 1; transform: scale(1.12); }} }}
      @keyframes spin {{ from {{ transform: rotate(0deg); }} to {{ transform: rotate(360deg); }} }}
      @keyframes spin-rev {{ from {{ transform: rotate(360deg); }} to {{ transform: rotate(0deg); }} }}
      @keyframes scan {{ 0%,100% {{ transform: translateY(0); opacity: 0; }} 20%,80% {{ opacity: 0.7; }} 50% {{ transform: translateY(198px); opacity: 0.7; }} }}
      @keyframes bar {{ 0%,100% {{ transform: scaleX(0.3); }} 50% {{ transform: scaleX(1); }} }}
      @keyframes shimmer {{ 0% {{ transform: translateX(-220px); }} 100% {{ transform: translateX(1220px); }} }}
      @keyframes drift {{ 0%,100% {{ transform: translate(0,0); }} 50% {{ transform: translate(24px,-14px); }} }}
    </style>
  </defs>

  <rect width="1200" height="460" rx="28" fill="url(#bg)"/>
  <rect width="1200" height="460" rx="28" fill="url(#grid)"/>
  <ellipse cx="200" cy="70" rx="360" ry="240" fill="url(#glowA)" class="drift"/>
  <ellipse cx="1030" cy="390" rx="330" ry="220" fill="url(#glowB)" class="drift"/>
  <ellipse cx="730" cy="40" rx="280" ry="180" fill="url(#glowC)" class="drift"/>
  <rect x="1" y="1" width="1198" height="458" rx="27" fill="none" stroke="#FFFFFF" stroke-opacity="0.12"/>

  <!-- left: release identity -->
  <g class="float2">
    <rect x="72" y="62" width="174" height="32" rx="16" fill="#FFFFFF" fill-opacity="0.07" stroke="#7C9CFF" stroke-opacity="0.35"/>
    <circle cx="93" cy="78" r="5" fill="#22D3EE" class="pulse"/>
    <text x="108" y="83" class="mono" font-size="13" font-weight="700" letter-spacing="1.6" fill="#A9C4FF">RELEASE NOTES</text>
  </g>

  <text x="72" y="169" class="title" font-size="64" font-weight="800" letter-spacing="-1.8" fill="#F8FAFC">TinyDroid<tspan fill="url(#brand)">-Next</tspan></text>
  <text x="72" y="258" class="title" font-size="76" font-weight="800" letter-spacing="-2" fill="url(#version)">{tag}</text>
  <text x="72" y="301" class="title" font-size="20" font-weight="500" fill="#A8B6D8">Android 11 on Linux, Windows, and the browser</text>

  <g class="float3">
    <rect x="72" y="333" width="96" height="36" rx="12" fill="#FFFFFF" fill-opacity="0.06" stroke="#FFFFFF" stroke-opacity="0.12"/>
    <circle cx="90" cy="351" r="4" fill="#22D3EE"/>
    <text x="102" y="356" class="mono" font-size="13" font-weight="600" fill="#DDE7FF">No root</text>
    <rect x="180" y="333" width="168" height="36" rx="12" fill="#FFFFFF" fill-opacity="0.06" stroke="#FFFFFF" stroke-opacity="0.12"/>
    <circle cx="198" cy="351" r="4" fill="#A78BFA"/>
    <text x="210" y="356" class="mono" font-size="13" font-weight="600" fill="#DDE7FF">Ed25519 updates</text>
    <rect x="360" y="333" width="116" height="36" rx="12" fill="#FFFFFF" fill-opacity="0.06" stroke="#FFFFFF" stroke-opacity="0.12"/>
    <circle cx="378" cy="351" r="4" fill="#F472B6"/>
    <text x="390" y="356" class="mono" font-size="13" font-weight="600" fill="#DDE7FF">API 30</text>
  </g>

  <text x="72" y="420" class="mono" font-size="14" fill="#6B7A9C">github.com/SrwR16/tinydroid-next</text>

  <!-- right: compact release core, not the full feature illustration -->
  <g>
    <circle cx="930" cy="230" r="176" fill="none" stroke="#7C9CFF" stroke-opacity="0.16" stroke-dasharray="5 14" class="orbit"/>
    <circle cx="930" cy="230" r="146" fill="none" stroke="#22D3EE" stroke-opacity="0.16" stroke-dasharray="3 13" class="orbit-rev"/>
    <circle cx="930" cy="230" r="112" fill="url(#glowA)" class="pulse"/>

    <g class="float">
      <rect x="819" y="74" width="222" height="312" rx="34" fill="url(#phone)" stroke="#8EA7E8" stroke-opacity="0.32" stroke-width="1.5"/>
      <rect x="831" y="86" width="198" height="288" rx="25" fill="#081021" stroke="#FFFFFF" stroke-opacity="0.08"/>
      <rect x="901" y="97" width="58" height="7" rx="3.5" fill="#22304E"/>
      <text x="851" y="139" class="mono" font-size="12" font-weight="700" letter-spacing="1.2" fill="#7F93BC">TINYDROID</text>
      <text x="851" y="169" class="title" font-size="24" font-weight="800" fill="#F8FAFC">{version}</text>

      <g>
        <rect x="848" y="188" width="164" height="44" rx="13" fill="url(#card)" stroke="#FFFFFF" stroke-opacity="0.08"/>
        <circle cx="868" cy="210" r="5" fill="#22D3EE"/>
        <text x="882" y="214" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Hardware</text>
        <rect x="958" y="200" width="38" height="20" rx="10" fill="#22D3EE" fill-opacity="0.16"/>
        <path d="M970 211l5 5 9-11" fill="none" stroke="#67E8F9" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>

        <rect x="848" y="242" width="164" height="44" rx="13" fill="url(#card)" stroke="#FFFFFF" stroke-opacity="0.08"/>
        <circle cx="868" cy="264" r="5" fill="#A78BFA"/>
        <text x="882" y="268" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Updater</text>
        <rect x="948" y="254" width="48" height="20" rx="10" fill="#A78BFA" fill-opacity="0.16"/>
        <text x="958" y="268" class="mono" font-size="10" font-weight="700" fill="#C4B5FD">SIGNED</text>

        <rect x="848" y="296" width="164" height="44" rx="13" fill="url(#card)" stroke="#FFFFFF" stroke-opacity="0.08"/>
        <circle cx="868" cy="318" r="5" fill="#F472B6"/>
        <text x="882" y="322" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Packages</text>
        <rect x="958" y="308" width="38" height="20" rx="10" fill="#F472B6" fill-opacity="0.16"/>
        <path d="M970 319l5 5 9-11" fill="none" stroke="#F9A8D4" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>

        <rect x="872" y="357" width="116" height="4" rx="2" fill="#FFFFFF" fill-opacity="0.14"/>
        <rect x="872" y="357" width="116" height="4" rx="2" fill="url(#brand)" class="bar"/>
      </g>
      <rect x="852" y="176" width="156" height="2" fill="url(#brand)" class="scan"/>
    </g>

    <g class="float2">
      <rect x="674" y="116" width="112" height="34" rx="17" fill="#0E1730" stroke="#4F7CFF" stroke-opacity="0.4"/>
      <circle cx="692" cy="133" r="4" fill="#7C9CFF"/>
      <text x="704" y="138" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Windows</text>
    </g>
    <g class="float3">
      <rect x="1066" y="176" width="86" height="34" rx="17" fill="#0E1730" stroke="#22D3EE" stroke-opacity="0.4"/>
      <circle cx="1084" cy="193" r="4" fill="#22D3EE"/>
      <text x="1096" y="198" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Linux</text>
    </g>
    <g class="float">
      <rect x="684" y="318" width="102" height="34" rx="17" fill="#0E1730" stroke="#F472B6" stroke-opacity="0.4"/>
      <circle cx="702" cy="335" r="4" fill="#F472B6"/>
      <text x="714" y="340" class="mono" font-size="12" font-weight="600" fill="#DDE7FF">Browser</text>
    </g>
  </g>

  <!-- bottom energy line -->
  <g>
    <rect x="0" y="454" width="1200" height="6" fill="#0A1122"/>
    <rect x="0" y="454" width="1200" height="6" fill="url(#brand)" opacity="0.25"/>
    <rect x="0" y="454" width="220" height="6" rx="3" fill="url(#brand)" class="shimmer"/>
  </g>
</svg>
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--tag", default="")
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    tag = args.tag or f"v{args.version}"
    svg = TEMPLATE.format(version=escape(args.version), tag=escape(tag))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(svg, encoding="utf-8")
    print(args.out)


if __name__ == "__main__":
    main()
