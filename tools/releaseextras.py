#!/usr/bin/env python3
"""Generate the fixed release-note assets that share the README visual identity."""
import argparse
from pathlib import Path

SANS = "ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"

BUTTON_WINDOWS = f"""<svg xmlns="http://www.w3.org/2000/svg" width="250" height="56" viewBox="0 0 250 56" role="img" aria-label="Download for Windows">
  <title>Download for Windows</title>
  <rect x="1" y="1" width="248" height="54" rx="27" fill="#2747FF" stroke="#2747FF" stroke-width="2"/>
  <text x="125" y="35" font-family="{SANS}" font-size="18" font-weight="700" fill="#FFF7EA" text-anchor="middle">Download for Windows</text>
</svg>
"""

BUTTON_LINUX = f"""<svg xmlns="http://www.w3.org/2000/svg" width="250" height="56" viewBox="0 0 250 56" role="img" aria-label="Download for Linux">
  <title>Download for Linux</title>
  <rect x="1" y="1" width="248" height="54" rx="27" fill="#FFF7EA" stroke="#15120E" stroke-width="2"/>
  <text x="125" y="35" font-family="{SANS}" font-size="18" font-weight="700" fill="#15120E" text-anchor="middle">Download for Linux</text>
</svg>
"""

VERIFICATION = f"""<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="228" viewBox="0 0 1000 228" role="img" aria-label="Verification chain: signed manifest, Ed25519 signature, SHA-256 checksums, and a real Windows check.">
  <title>Verification chain for TinyDroid-Next releases</title>
  <style>
    .go {{ animation: move 6s linear infinite; }}
    .pulse {{ animation: pulse 2.4s ease-in-out infinite; }}
    .p2 {{ animation-delay: -0.6s; }}
    .p3 {{ animation-delay: -1.2s; }}
    .p4 {{ animation-delay: -1.8s; }}
    @keyframes move {{ 0% {{ transform: translateX(0); opacity: 0; }} 10%, 88% {{ opacity: 1; }} 100% {{ transform: translateX(864px); opacity: 0; }} }}
    @keyframes pulse {{ 0%, 100% {{ opacity: 0.45; }} 50% {{ opacity: 1; }} }}
    @media (prefers-reduced-motion: reduce) {{ * {{ animation: none !important; }} }}
  </style>
  <rect x="0" y="0" width="1000" height="228" rx="22" fill="#FFF7EA"/>
  <text x="40" y="48" font-family="{SANS}" font-size="23" font-weight="800" fill="#15120E">Verified before publishing</text>
  <text x="40" y="74" font-family="{MONO}" font-size="13" fill="#6E6456">Every release passes the same checks on Linux and Windows.</text>

  <line x1="146" y1="122" x2="884" y2="122" stroke="#2747FF" stroke-opacity="0.22" stroke-width="3"/>
  <line x1="146" y1="122" x2="884" y2="122" stroke="#2747FF" stroke-width="3" stroke-dasharray="14 14"/>
  <circle cx="146" cy="122" r="5" fill="#2747FF" class="go"/>

  <g font-family="{SANS}">
    <g>
      <rect x="40" y="90" width="212" height="104" rx="16" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <circle cx="66" cy="120" r="10" fill="#2747FF" class="pulse"/>
      <path d="M61 120l4 4 7-8" fill="none" stroke="#FFF7EA" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="84" y="124" font-size="16" font-weight="800" fill="#15120E">Signed manifest</text>
      <text x="84" y="144" font-family="{MONO}" font-size="12" fill="#6E6456">update.json</text>
      <text x="60" y="176" font-family="{MONO}" font-size="11" fill="#2747FF">01</text>
    </g>
    <g>
      <rect x="272" y="90" width="212" height="104" rx="16" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <circle cx="298" cy="120" r="10" fill="#2747FF" class="pulse p2"/>
      <path d="M293 120l4 4 7-8" fill="none" stroke="#FFF7EA" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="316" y="124" font-size="16" font-weight="800" fill="#15120E">Ed25519 signature</text>
      <text x="316" y="144" font-family="{MONO}" font-size="12" fill="#6E6456">pinned public key</text>
      <text x="292" y="176" font-family="{MONO}" font-size="11" fill="#2747FF">02</text>
    </g>
    <g>
      <rect x="504" y="90" width="212" height="104" rx="16" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <circle cx="530" cy="120" r="10" fill="#2747FF" class="pulse p3"/>
      <path d="M525 120l4 4 7-8" fill="none" stroke="#FFF7EA" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="548" y="124" font-size="16" font-weight="800" fill="#15120E">Size and SHA-256</text>
      <text x="548" y="144" font-family="{MONO}" font-size="12" fill="#6E6456">exact download match</text>
      <text x="524" y="176" font-family="{MONO}" font-size="11" fill="#2747FF">03</text>
    </g>
    <g>
      <rect x="736" y="90" width="212" height="104" rx="16" fill="#FFF7EA" stroke="#15120E" stroke-width="1.5"/>
      <circle cx="762" cy="120" r="10" fill="#2747FF" class="pulse p4"/>
      <path d="M757 120l4 4 7-8" fill="none" stroke="#FFF7EA" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
      <text x="780" y="124" font-size="16" font-weight="800" fill="#15120E">Windows check</text>
      <text x="780" y="144" font-family="{MONO}" font-size="12" fill="#6E6456">real Windows runner</text>
      <text x="756" y="176" font-family="{MONO}" font-size="11" fill="#2747FF">04</text>
    </g>
  </g>
</svg>
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", type=Path, default=Path("assets/releases/shared"))
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    (args.out_dir / "btn-windows.svg").write_text(BUTTON_WINDOWS, encoding="utf-8")
    (args.out_dir / "btn-linux.svg").write_text(BUTTON_LINUX, encoding="utf-8")
    (args.out_dir / "verification.svg").write_text(VERIFICATION, encoding="utf-8")
    print(args.out_dir)


if __name__ == "__main__":
    main()
