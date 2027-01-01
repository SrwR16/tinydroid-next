#!/usr/bin/env python3
"""Generate a branded Markdown release message from git history since the last tag.

Uses Token Harbor by default with the free models deepseek-v4.1-flash:free and
mimo-v2.6-flash:free. Falls back to a deterministic changelog if no key is set,
the release is a dry run, or every configured model fails.
"""
import argparse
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


def collect(tag, version, prev):
    rng = commit_range(prev, tag)
    log = git("log", rng, "--no-merges", "--pretty=format:%h%x09%s%x09%b%x1e")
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
        if subject.startswith("Release v"):
            continue
        commits.append({"sha": sha, "subject": subject, "body": body[:800]})
    diff_range = f"{prev}..HEAD" if prev else "HEAD~20..HEAD"
    stat = git("diff", "--stat", diff_range)
    files = git("diff", "--name-only", diff_range).splitlines()
    areas = sorted({f.split("/")[0] for f in files if "/" in f and not f.startswith(".")})
    existing = ""
    note = Path("docs/releases") / f"{tag}.md"
    if note.is_file():
        existing = strip_title(note.read_text(encoding="utf-8"))[:12000]
    return commits, stat, areas, existing


def build_prompt(commits, stat, areas, existing, prev, tag, version):
    lines = [f"- {c['sha']} {c['subject']}" + (f"\n  {c['body']}" if c["body"] else "") for c in commits]
    changes = "\n".join(lines) or "- No commits found."
    return f"""Write release notes for {PROJECT} {version} ({tag}).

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
download table, credits section, or footer; the release template adds those.

Use these rules:
- Begin with `## Summary` and 2-3 sentences describing what changed for users.
- Then use only the sections that the commits support: `## Highlights`, `## Fixes`, `## Updates`, `## Verification`, `## Known limits`.
- Keep it concise: at most 12 bullet points across all sections.
- Prefer user-visible behavior and compatibility changes over internal refactors.
- State only facts in the commits and notes. Do not invent features, versions, dates, tests, or platform support.
- Distinguish verified behavior from code that is implemented but not live-tested on that platform.
- Mention Linux, Windows, and browser only where changes relate to them.
- No emojis, no em dashes, no marketing adjectives, and no filler.
"""


def api_key():
    return os.environ.get("AI_API_KEY") or os.environ.get("TOKENHARBOR_API_KEY") or os.environ.get("OPENAI_API_KEY")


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


def call_openai(prompt, model):
    key = api_key()
    if not key:
        return None
    body = json.dumps({
        "model": model,
        "temperature": 0.2,
        "messages": [
            {"role": "system", "content": "You write accurate release notes for a non-commercial Android compatibility layer. Return Markdown only, with no top-level title or footer."},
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


def call_anthropic(prompt):
    key = os.environ.get("ANTHROPIC_API_KEY")
    if not key:
        return None
    model = os.environ.get("ANTHROPIC_MODEL", "claude-sonnet-4-5")
    body = json.dumps({
        "model": model,
        "max_tokens": 1800,
        "temperature": 0.2,
        "system": "You write accurate release notes for a non-commercial Android compatibility layer. Return Markdown only, with no top-level title or footer.",
        "messages": [{"role": "user", "content": prompt}],
    }).encode()
    req = urllib.request.Request(
        "https://api.anthropic.com/v1/messages",
        data=body,
        headers={"x-api-key": key, "anthropic-version": "2023-06-01", "Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=90) as r:
        data = json.load(r)
    return "\n".join(block.get("text", "") for block in data.get("content", []) if block.get("type") == "text").strip()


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
    for marker in ["\n## Downloads\n", "\n## Install or update\n", "\n## Verification\n", "\n## Credits and license\n"]:
        if marker in body:
            body = body.split(marker, 1)[0].strip()
    return body


def asset_table(tag, version):
    base = f"{REPO_URL}/releases/download/{tag}"
    rows = [
        (f"tinydroid-v{version}.zip", "Windows 64-bit package"),
        (f"tinydroid-v{version}-linux-x86_64.tar.xz", "Linux x86-64 package"),
        (f"tinydroid-v{version}.exe", "Windows program-only update asset"),
        (f"tinydroid-v{version}-linux-x86_64", "Linux program-only update asset"),
        (f"tinydroid-v{version}-check.zip", "Windows self-check test apps for Check.cmd"),
        ("update.json", "Signed updater manifest"),
        ("update.json.sig", "Ed25519 signature for the updater manifest"),
        ("SHA256SUMS", "SHA-256 checksums for all release files"),
        ("LICENSE.txt", "Original PolyForm Noncommercial License text"),
        ("NOTICE.txt", "Original notices and credits"),
        ("openjdk-classes-src.tar.gz", "Source for OpenJDK classes used by the system image"),
    ]
    out = ["| Asset | Purpose |", "| --- | --- |"]
    for name, purpose in rows:
        out.append(f"| [`{name}`]({base}/{name}) | {purpose} |")
    return "\n".join(out)


def hero_url(tag):
    root = Path(__file__).resolve().parent.parent
    candidates = sorted(root.glob("assets/readme*/hero.svg"))
    if not candidates:
        return ""
    return f"https://raw.githubusercontent.com/{REPO}/{tag}/{candidates[-1].relative_to(root).as_posix()}"


def render(tag, version, body):
    hero = hero_url(tag)
    badges = [
        f"![Version {version}](https://img.shields.io/badge/version-{version}-4f7cff?style=flat-square)",
        "![Android 11 API 30](https://img.shields.io/badge/Android-11%20API%2030-16c8bc?style=flat-square)",
        "![PolyForm Noncommercial](https://img.shields.io/badge/license-PolyForm%20Noncommercial-e4ff4c?style=flat-square)",
        "![Ed25519 signed updates](https://img.shields.io/badge/updates-Ed25519%20signed-ff5a9e?style=flat-square)",
    ]
    out = []
    if hero:
        out += [
            '<p align="center">',
            f'  <img src="{hero}" alt="TinyDroid-Next" width="100%">',
            '</p>',
            "",
        ]
    out += ['<p align="center">', "  " + " ".join(badges), '</p>', ""]
    out += [body.strip(), "", "## Downloads", "", asset_table(tag, version), ""]
    out += [
        "## Install or update",
        "",
        "- **Windows:** unpack the ZIP, run the program, and drag in an APK. If SmartScreen warns because the binary is unsigned, choose \"More info\", then \"Run anyway\". Verify the download against `SHA256SUMS` first.",
        "- **Linux:** unpack the `.tar.xz` and run `./tinydroid --serve 8080 --net`, or `./tinydroid` for the native window.",
        "- **In the app:** open Home screen, then Settings, then Updates to check, install, or roll back a signed release.",
        "",
        "## Verification",
        "",
        "Release `update.json` is Ed25519 signed and verified against the pinned public key in the program before the updater parses it. Program binaries are not Authenticode code-signed. Verify downloads with `Get-FileHash` or `certutil` on Windows, or `sha256sum -c SHA256SUMS` on Linux.",
        "",
        "## Credits and license",
        "",
        "TinyDroid-Next is a non-commercial community fork of [Tinydroid](https://github.com/zhinea/tinydroid) by zhinea and the Tinydroid authors. The original PolyForm Noncommercial License 1.0.0 and NOTICE remain in force. Commercial licensing questions go to the original owner at fadla@biome.id.",
    ]
    return "\n".join(out).rstrip() + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--version", required=True)
    ap.add_argument("--previous", default="")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--use-ai", action="store_true")
    args = ap.parse_args()
    prev = args.previous or previous_tag(args.tag)
    commits, stat, areas, existing = collect(args.tag, args.version, prev)
    body = None
    if args.use_ai:
        prompt = build_prompt(commits, stat, areas, existing, prev, args.tag, args.version)
        if api_key():
            for model in models():
                try:
                    body = call_openai(prompt, model)
                except Exception as e:
                    print(f"releasenotes: model {model} failed: {e}", file=sys.stderr)
                    body = None
                    continue
                if body:
                    print(f"releasenotes: generated with {api_base()} model {model}")
                    break
        elif os.environ.get("ANTHROPIC_API_KEY"):
            try:
                body = call_anthropic(prompt)
            except Exception as e:
                print(f"releasenotes: Anthropic request failed, using fallback: {e}", file=sys.stderr)
                body = None
            if body:
                print("releasenotes: generated with Anthropic")
        else:
            print("releasenotes: no AI key configured, using fallback", file=sys.stderr)
    if not body:
        body = fallback_body(args.tag, args.version, prev, commits, existing)
        print("releasenotes: generated fallback notes", file=sys.stderr)
    notes = render(args.tag, args.version, clean_body(body))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(notes, encoding="utf-8")
    print(args.out)


if __name__ == "__main__":
    main()
