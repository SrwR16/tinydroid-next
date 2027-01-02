#!/usr/bin/env python3
"""Generate a branded Markdown release message from git history since the last tag.

Uses Token Harbor by default with the free models deepseek-v4.1-flash:free and
mimo-v2.6-flash:free. Tries up to three keys per provider family (the base
variable plus _2 and _3), then Anthropic keys. Falls back to a deterministic
changelog if no key is set, the release is a dry run, or every configured key
and model fails. Only commits touching application paths, excluding release
metadata-only commits, are collected.
"""
import argparse
import html
import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

PROJECT = "TinyDroid-Next"
REPO = "SrwR16/tinydroid-next"
REPO_URL = f"https://github.com/{REPO}"
DEFAULT_BASE = "https://tokenharbor.ai/v1"
DEFAULT_MODELS = ["deepseek-v4.1-flash:free", "mimo-v2.6-flash:free"]
APP_PATHS = ("core/", "host/", "java/", "web/", "apps/", "lang/")
RELEASE_METADATA_FILES = {
    "host/Cargo.toml",
    "Cargo.lock",
    "host/win/tinydroid.rc",
    "host/win/tinydroid.manifest",
    "host/win/tinydroid.o",
}


def git(*args):
    r = subprocess.run(["git", *args], text=True, capture_output=True)
    return r.stdout.strip() if r.returncode == 0 else ""


def previous_tag(tag):
    tags = [t for t in git("tag", "--list", "v*", "--sort=-v:refname").splitlines() if t and t != tag]
    return tags[0] if tags else ""


def commit_range(prev, tag):
    if prev:
        return f"{prev}..HEAD"
    return tag if git("rev-parse", "-q", "--verify", tag) else "HEAD"


def strip_title(text):
    lines = text.strip().splitlines()
    if lines and lines[0].startswith("# "):
        lines = lines[1:]
    return "\n".join(lines).strip()


def release_metadata_only(sha):
    files = [f for f in git("diff-tree", "--no-commit-id", "--name-only", "-r", sha).splitlines() if f]
    app_files = [f for f in files if f.startswith(APP_PATHS)]
    return bool(app_files) and all(f in RELEASE_METADATA_FILES for f in app_files)


def collect(tag, version, prev):
    rng = commit_range(prev, tag)
    log = git("log", rng, "--no-merges", "--pretty=format:%h%x09%s%x09%b%x1e", "--", *APP_PATHS)
    commits = []
    for raw in log.split("\x1e"):
        raw = raw.strip()
        if not raw:
            continue
        parts = raw.split("\t")
        if len(parts) < 2:
            continue
        sha, subject = parts[0].strip(), parts[1].strip()
        body = parts[2].strip() if len(parts) > 2 else ""
        if re.fullmatch(r"Release v\d+\.\d+\.\d+", subject) or release_metadata_only(sha):
            continue
        commits.append({"sha": sha, "subject": subject, "body": body[:800]})
    diff_range = f"{prev}..HEAD" if prev else "HEAD~20..HEAD"
    stat = git("diff", "--stat", diff_range, "--", *APP_PATHS)
    files = git("diff", "--name-only", diff_range, "--", *APP_PATHS).splitlines()
    areas = sorted({f.split("/")[0] for f in files if "/" in f and not f.startswith(".")})
    existing = ""
    note = Path("docs/releases") / f"{tag}.md"
    if note.is_file():
        existing = strip_title(note.read_text(encoding="utf-8"))[:12000]
    return commits, stat, areas, existing


def release_reference(tag=""):
    """Read the release banner and extract identity facts for the AI prompt."""
    root = Path(__file__).resolve().parent.parent / "assets" / "releases"
    path = root / tag / "release-note.svg" if tag else root / "release-note.svg"
    if not path.is_file() and tag:
        candidates = sorted(root.glob("*/release-note.svg"))
        path = candidates[-1] if candidates else path
    if not path.is_file():
        return ""
    svg = path.read_text(encoding="utf-8")
    title = re.search(r"<title[^>]*>(.*?)</title>", svg, re.S)
    desc = re.search(r"<desc[^>]*>(.*?)</desc>", svg, re.S)
    colors = []
    for color in re.findall(r"#[0-9A-Fa-f]{6}", svg):
        if color.upper() not in [c.upper() for c in colors]:
            colors.append(color.upper())
    important = [c for c in colors if c.upper() in ("#FFF7EA", "#2747FF", "#15120E")]
    lines = []
    if title:
        lines.append(f"- Banner title: {html.unescape(title.group(1)).strip()}")
    if desc:
        lines.append(f"- Banner description: {html.unescape(desc.group(1)).strip()}")
    if important:
        lines.append(f"- Brand palette: {', '.join(important)}")
    lines.append("- Product mascot: the blue Tinydroid blob in the logo")
    return "\n".join(lines)


def build_prompt(commits, stat, areas, existing, prev, tag, version, reference=""):
    lines = [f"- {c['sha']} {c['subject']}" + (f"\n  {c['body']}" if c["body"] else "") for c in commits]
    changes = "\n".join(lines) or "- No commits found."
    identity = f"\nIdentity reference from the release banner:\n{reference}\n" if reference else ""
    return f"""Write release notes for {PROJECT} {version} ({tag}).
{identity}
Use the identity reference only for product name, tagline, platform naming, and tone.
Never output SVG, HTML, image links, banners, or design instructions.

Repository: {REPO_URL}
Previous release: {prev or "none"}
Areas touched: {", ".join(areas) or "many"}

Changed commits since the previous release:
{changes}

Diff stat:
{stat or "not available"}

Existing manual notes for this version, if any:
{existing or "none"}

Return only the body sections in Markdown. Do not include a top-level title,
download table, credits, license terms, commercial contact, sponsor links, or footer.

Use these rules:
- Begin with `## Summary` and 2-3 sentences describing what changed for users.
- Include `## Highlights` with up to three bullets, one sentence each, for the main user-visible changes.
- Then use only the sections that the commits support: `## Highlights`, `## Fixes`, `## Updates`, `## Verification`, `## Known limits`.
- Use `## Known limits` only when a commit or manual note states a real limitation; do not invent one because a test is absent.
- Keep it concise: at most 12 bullet points across all sections.
- Prefer user-visible behavior and compatibility changes over internal refactors.
- State only facts in the commits and notes. Do not invent features, versions, dates, tests, or platform support.
- Distinguish verified behavior from code that is implemented but not live-tested on that platform.
- Mention Linux, Windows, and browser only where changes relate to them.
- No emojis, no em dashes, no marketing adjectives, and no filler.
- Do not mention Tinydroid credit, licensing, commercial contact, or sponsors.
- Describe changes to the application only. Ignore repository maintenance such as workflow files, release tooling, documentation, website, release artwork and other assets, tests, and build scripts.
"""


KEY_SLOTS = ("", "_2", "_3")
ANTHROPIC_BASE = "https://api.anthropic.com/v1"


def family_keys(family, seen):
    keys = []
    for slot, suffix in enumerate(KEY_SLOTS, 1):
        value = os.environ.get(f"{family}{suffix}", "").strip()
        if value and value not in seen:
            seen.add(value)
            keys.append((slot, value))
    return keys


def openai_keys():
    keys = []
    seen = set()
    for family in ("AI_API_KEY", "TOKENHARBOR_API_KEY", "OPENAI_API_KEY"):
        keys.extend(family_keys(family, seen))
    return keys


def anthropic_keys():
    return family_keys("ANTHROPIC_API_KEY", set())


def api_base():
    return (os.environ.get("AI_API_BASE") or os.environ.get("OPENAI_BASE_URL") or os.environ.get("OPENAI_API_BASE") or DEFAULT_BASE).rstrip("/")


def models():
    raw = []
    if os.environ.get("AI_MODEL", "").strip():
        raw.append(os.environ["AI_MODEL"].strip())
    if os.environ.get("AI_MODELS", "").strip():
        raw.extend(x.strip() for x in os.environ["AI_MODELS"].split(",") if x.strip())
    if not raw:
        raw = list(DEFAULT_MODELS)
    out = []
    for m in raw:
        if m not in out:
            out.append(m)
    return out


def anthropic_model():
    return os.environ.get("ANTHROPIC_MODEL", "claude-sonnet-4-5")


def redact(message, key):
    return message.replace(key, "***") if key else message


def call_openai(prompt, model, key):
    if not key:
        return None
    body = json.dumps({
        "model": model,
        "temperature": 0.2,
        "messages": [
            {"role": "system", "content": "You write accurate release notes for an Android compatibility layer. Return Markdown only, with no top-level title or footer."},
            {"role": "user", "content": prompt},
        ],
    }).encode()
    req = urllib.request.Request(
        f"{api_base()}/chat/completions",
        data=body,
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=90) as r:
        data = json.load(r)
    return data["choices"][0]["message"]["content"].strip()


def call_anthropic(prompt, key):
    if not key:
        return None
    model = anthropic_model()
    body = json.dumps({
        "model": model,
        "max_tokens": 1800,
        "temperature": 0.2,
        "system": "You write accurate release notes for an Android compatibility layer. Return Markdown only, with no top-level title or footer.",
        "messages": [{"role": "user", "content": prompt}],
    }).encode()
    req = urllib.request.Request(
        f"{ANTHROPIC_BASE}/messages",
        data=body,
        headers={"x-api-key": key, "anthropic-version": "2023-06-01", "Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=90) as r:
        data = json.load(r)
    return "\n".join(block.get("text", "") for block in data.get("content", []) if block.get("type") == "text").strip()


def try_openai(prompt):
    base = api_base()
    for slot, key in openai_keys():
        for model in models():
            try:
                body = call_openai(prompt, model, key)
            except Exception as e:
                print(f"releasenotes: {base} key {slot} model {model} failed: {redact(str(e), key)}", file=sys.stderr)
                continue
            if body:
                print(f"releasenotes: generated with {base} key {slot} model {model}")
                return body
            print(f"releasenotes: {base} key {slot} model {model} returned an empty response", file=sys.stderr)
    return None


def try_anthropic(prompt):
    model = anthropic_model()
    for slot, key in anthropic_keys():
        try:
            body = call_anthropic(prompt, key)
        except Exception as e:
            print(f"releasenotes: Anthropic {ANTHROPIC_BASE} key {slot} model {model} failed: {redact(str(e), key)}", file=sys.stderr)
            continue
        if body:
            print(f"releasenotes: generated with Anthropic {ANTHROPIC_BASE} key {slot} model {model}")
            return body
        print(f"releasenotes: Anthropic {ANTHROPIC_BASE} key {slot} model {model} returned an empty response", file=sys.stderr)
    return None


def fallback_body(tag, version, prev, commits, existing):
    if existing:
        return strip_title(existing)
    out = ["## Summary", "", f"Changes since {prev}." if prev else "Release notes for this version.", "", "## Changes", ""]
    if commits:
        for c in commits:
            out.append(f"- {c['subject']} ({c['sha']})")
    else:
        out.append("- No recorded changes.")
    return "\n".join(out).strip()


def clean_body(body):
    body = strip_title(body or "").strip()
    # Do not let a generated body duplicate the fixed sections below.
    for marker in ["\n## Downloads\n", "\n## Install or update\n", "\n## Verification\n"]:
        if marker in body:
            body = body.split(marker, 1)[0].strip()
    return body


def extract_highlights(body):
    highlights = []

    def add(text):
        text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
        text = text.replace("**", "").replace("__", "").replace("`", "").strip()
        if text and not any(text.lower() == h.lower() for h in highlights):
            highlights.append(text)

    for heading in ["Highlights", "Fixes", "Updates", "Changes"]:
        match = re.search(rf"(?ms)^## {heading}\s*\n(.*?)(?=^## |\Z)", body)
        if not match:
            continue
        for line in match.group(1).splitlines():
            bullet = re.match(r"\s*[-*]\s+(.+)", line)
            if bullet:
                add(bullet.group(1))
            if len(highlights) >= 3:
                break
        if len(highlights) >= 3:
            break
    if len(highlights) < 3:
        summary = re.search(r"(?ms)^## Summary\s*\n(.*?)(?=^## |\Z)", body)
        if summary:
            for sentence in re.split(r"(?<=[.!?])\s+", " ".join(summary.group(1).split())):
                if len(sentence.strip()) > 20:
                    add(sentence.strip())
                if len(highlights) >= 3:
                    break
    return highlights[:3]


def drop_section(body, heading):
    body = re.sub(rf"(?ms)^## {re.escape(heading)}\s*\n.*?(?=^## |\Z)", "", body)
    return re.sub(r"\n{3,}", "\n\n", body).strip()


def raw_url(rel_path, ref, tag):
    ref = ref or git("rev-parse", "HEAD") or tag
    return f"https://raw.githubusercontent.com/{REPO}/{ref}/{rel_path}"


def asset_buttons(tag, version, ref):
    base = f"{REPO_URL}/releases/download/{tag}"
    win = raw_url("assets/releases/shared/btn-windows.svg", ref, tag)
    lin = raw_url("assets/releases/shared/btn-linux.svg", ref, tag)
    return "\n".join([
        '<p align="center">',
        f'  <a href="{base}/tinydroid-v{version}.zip"><img src="{win}" alt="Download for Windows 64-bit" height="52"></a>',
        f'  <a href="{base}/tinydroid-v{version}-linux-x86_64.tar.xz"><img src="{lin}" alt="Download for Linux x86-64" height="52"></a>',
        '</p>',
    ])


def asset_table(tag, version, include_packages=False):
    base = f"{REPO_URL}/releases/download/{tag}"
    rows = []
    if include_packages:
        rows += [
            (f"tinydroid-v{version}.zip", "Windows 64-bit package"),
            (f"tinydroid-v{version}-linux-x86_64.tar.xz", "Linux x86-64 package"),
        ]
    rows += [
        (f"tinydroid-v{version}.exe", "Windows program-only update asset"),
        (f"tinydroid-v{version}-linux-x86_64", "Linux program-only update asset"),
        ("update.json", "Signed updater manifest"),
        ("update.json.sig", "Ed25519 signature for the updater manifest"),
        ("SHA256SUMS", "SHA-256 checksums for the release files"),
    ]
    heading = "Asset" if include_packages else "Also available"
    out = [f"| {heading} | Purpose |", "| --- | --- |"]
    for name, purpose in rows:
        out.append(f"| [`{name}`]({base}/{name}) | {purpose} |")
    return "\n".join(out)


def hero_url(tag, ref=""):
    root = Path(__file__).resolve().parent.parent
    banner = root / "assets" / "releases" / tag / "release-note.svg"
    if banner.is_file():
        asset = banner
    else:
        candidates = sorted(root.glob("assets/readme*/hero.svg"))
        if not candidates:
            return ""
        asset = candidates[-1]
    return raw_url(asset.relative_to(root).as_posix(), ref, tag)


def highlights_url(tag, ref=""):
    root = Path(__file__).resolve().parent.parent
    path = root / "assets" / "releases" / tag / "release-highlights.svg"
    if not path.is_file():
        return ""
    return raw_url(path.relative_to(root).as_posix(), ref, tag)


def render(tag, version, body, ref="", artwork=True):
    hero = hero_url(tag, ref) if artwork else ""
    highlights = highlights_url(tag, ref) if artwork else ""
    if highlights:
        body = drop_section(body, "Highlights")
    badges = [
        f'<img src="https://img.shields.io/badge/version-{version}-4f7cff?style=flat-square" alt="Version {version}">',
        '<img src="https://img.shields.io/badge/Android-11%20API%2030-16c8bc?style=flat-square" alt="Android 11 API 30">',
        '<img src="https://img.shields.io/badge/updates-Ed25519%20signed-ff5a9e?style=flat-square" alt="Ed25519 signed updates">',
    ]
    out = []
    if hero:
        out += [
            '<p align="center">',
            f'  <img src="{hero}" alt="TinyDroid-Next {version} release" width="100%">',
            '</p>',
            "",
        ]
    out += ['<p align="center">', "  " + "\n  ".join(badges), '</p>', ""]
    if highlights:
        out += [
            '<p align="center">',
            f'  <img src="{highlights}" alt="TinyDroid-Next {version} highlights" width="100%">',
            '</p>',
            "",
        ]
    downloads = []
    if artwork:
        downloads += [asset_buttons(tag, version, ref), ""]
    downloads += [asset_table(tag, version, include_packages=not artwork)]
    out += [body.strip(), "", "## Downloads", ""] + downloads + [""]
    verify = raw_url("assets/releases/shared/verification.svg", ref, tag)
    verification = []
    if artwork:
        verification += [
            '<p align="center">',
            f'  <img src="{verify}" alt="Verification chain: signed manifest, Ed25519 signature, SHA-256 checksums, Windows check" width="100%">',
            '</p>',
            "",
        ]
    verification.append("Release `update.json` is Ed25519 signed and verified against the pinned public key in the program before the updater parses it. Program binaries are not Authenticode code-signed. Verify downloads with `Get-FileHash` or `certutil` on Windows, or `sha256sum -c SHA256SUMS` on Linux.")
    out += [
        "## Install or update",
        "",
        "- **Windows:** unpack the ZIP, run the program, and drag in an APK. If SmartScreen warns because the binary is unsigned, choose \"More info\", then \"Run anyway\". Verify the download against `SHA256SUMS` first.",
        "- **Linux:** unpack the `.tar.xz` and run `./tinydroid --serve 8080 --net`, or `./tinydroid` for the native window.",
        "- **In the app:** open Home screen, then Settings, then Updates to check, install, or roll back a signed release.",
        "",
        "## Verification",
        "",
    ] + verification
    return "\n".join(out).rstrip() + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--version", required=True)
    ap.add_argument("--previous", default="")
    ap.add_argument("--out", type=Path, default=None)
    ap.add_argument("--ref", default="", help="Git commit or tag used for image URLs")
    ap.add_argument("--use-ai", action="store_true")
    ap.add_argument("--body-out", type=Path, default=None, help="Write the generated body without fixed sections")
    ap.add_argument("--body-in", type=Path, default=None, help="Render final notes from a saved body")
    ap.add_argument("--highlights-out", type=Path, default=None, help="Write up to three highlights as JSON")
    ap.add_argument("--no-artwork", action="store_true", help="Render text-only notes without release SVG assets")
    args = ap.parse_args()
    if not args.out and not args.body_out:
        ap.error("give --out or --body-out")

    if args.body_in:
        body = clean_body(args.body_in.read_text(encoding="utf-8"))
    else:
        prev = args.previous or previous_tag(args.tag)
        commits, stat, areas, existing = collect(args.tag, args.version, prev)
        body = None
        if args.use_ai:
            prompt = build_prompt(commits, stat, areas, existing, prev, args.tag, args.version, release_reference(args.tag))
            if openai_keys() or anthropic_keys():
                body = try_openai(prompt)
                if not body:
                    body = try_anthropic(prompt)
            else:
                print("releasenotes: no AI key configured, using fallback", file=sys.stderr)
        if not body:
            body = fallback_body(args.tag, args.version, prev, commits, existing)
            print("releasenotes: generated fallback notes", file=sys.stderr)
        body = clean_body(body)
        if args.highlights_out:
            highlights = extract_highlights(body)
            if not highlights:
                highlights = [f"TinyDroid-Next {args.version} release"]
            args.highlights_out.parent.mkdir(parents=True, exist_ok=True)
            args.highlights_out.write_text(json.dumps(highlights, ensure_ascii=False, indent=2), encoding="utf-8")
            print(args.highlights_out)
        if args.body_out:
            body = drop_section(body, "Highlights")
            args.body_out.parent.mkdir(parents=True, exist_ok=True)
            args.body_out.write_text(body.strip() + "\n", encoding="utf-8")
            print(args.body_out)

    if args.out:
        notes = render(args.tag, args.version, body, args.ref, artwork=not args.no_artwork)
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(notes, encoding="utf-8")
        print(args.out)


if __name__ == "__main__":
    main()
