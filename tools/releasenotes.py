#!/usr/bin/env python3
"""Generate release notes from the git history since the previous tag.

If AI is enabled and an API key is configured, sends a compact change summary to
an OpenAI-compatible chat endpoint or Anthropic Messages API. Otherwise writes a
structured changelog using the same change data. The output is Markdown.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

PROJECT = "TinyDroid-Next"
REPO = "https://github.com/SrwR16/tinydroid-next"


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
    stat = git("diff", "--stat", f"{prev}..HEAD" if prev else "HEAD~20..HEAD") if prev else ""
    files = git("diff", "--name-only", f"{prev}..HEAD" if prev else "HEAD~20..HEAD").splitlines()
    areas = sorted({f.split("/")[0] for f in files if "/" in f and not f.startswith(".")})
    existing = ""
    note = Path("docs/releases") / f"{tag}.md"
    if note.is_file():
        existing = note.read_text(encoding="utf-8")[:12000]
    return commits, stat, areas, existing


def build_prompt(commits, stat, areas, existing, prev, tag, version):
    lines = [f"- {c['sha']} {c['subject']}" + (f"\n  {c['body']}" if c["body"] else "") for c in commits]
    changes = "\n".join(lines) or "- No commits found."
    return f"""Write release notes for {PROJECT} {version} ({tag}).

Repository: {REPO}
Previous release: {prev or "none"}
Areas touched: {", ".join(areas) or "many"}

Changed commits since the previous release:
{changes}

Diff stat:
{stat or "not available"}

Existing manual notes for this version, if any:
{existing or "none"}

Write clear Markdown for the GitHub release body. Rules:
- Start with a short 2-3 sentence summary of what this release changes for users.
- Use short sections such as Highlights, Fixes, Updater, Verification, and Known limits only when supported by the changes.
- State only facts from the commits and notes. Do not invent features, versions, dates, or test results.
- Mention breaking changes or migration steps explicitly when present.
- Mention Linux, Windows, and browser only where the changes relate to them.
- Keep it concise, specific, and readable. Avoid marketing adjectives, emojis, em dashes, and filler.
- End with a short note that {PROJECT} is a non-commercial fork of Tinydroid and that official binaries are unsigned while update manifests are Ed25519 signed.
"""


DEFAULT_BASE = "https://tokenharbor.ai/v1"
DEFAULT_MODELS = ["deepseek-v4.1-flash:free", "mimo-v2.6-flash:free"]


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
    base = api_base()
    key = api_key()
    if not key:
        return None
    body = json.dumps({
        "model": model,
        "temperature": 0.2,
        "messages": [
            {"role": "system", "content": "You write accurate release notes for an open-source Android compatibility layer. Return Markdown only."},
            {"role": "user", "content": prompt},
        ],
    }).encode()
    req = urllib.request.Request(
        f"{base}/chat/completions",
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
        "system": "You write accurate release notes for an open-source Android compatibility layer. Return Markdown only.",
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


def fallback(tag, version, prev, commits, stat, existing):
    out = [f"## {PROJECT} {version}", ""]
    out.append(f"Changes since {prev}." if prev else "Initial release notes.")
    out.append("")
    if existing:
        out.append(existing.strip())
        out.append("")
    else:
        out.append("### Changes")
        out.append("")
        if commits:
            for c in commits:
                out.append(f"- {c['subject']} ({c['sha']})")
        else:
            out.append("- No recorded changes.")
        out.append("")
    if stat:
        out.append("### Changed files")
        out.append("")
        out.append("```text")
        out.append(stat[-4000:])
        out.append("```")
        out.append("")
    out.append(f"{PROJECT} is a non-commercial fork of Tinydroid. Program binaries are unsigned; update manifests are Ed25519 signed.")
    out.append("")
    return "\n".join(out)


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
    notes = None
    if args.use_ai:
        prompt = build_prompt(commits, stat, areas, existing, prev, args.tag, args.version)
        if api_key():
            for model in models():
                try:
                    notes = call_openai(prompt, model)
                except Exception as e:
                    print(f"releasenotes: model {model} failed: {e}", file=sys.stderr)
                    notes = None
                    continue
                if notes:
                    print(f"releasenotes: generated with {api_base()} model {model}")
                    break
        elif os.environ.get("ANTHROPIC_API_KEY"):
            try:
                notes = call_anthropic(prompt)
            except Exception as e:
                print(f"releasenotes: Anthropic request failed, using fallback: {e}", file=sys.stderr)
                notes = None
            if notes:
                print("releasenotes: generated with Anthropic")
        else:
            print("releasenotes: no AI key configured, using fallback", file=sys.stderr)
    if not notes:
        notes = fallback(args.tag, args.version, prev, commits, stat, existing)
        print("releasenotes: generated fallback notes")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(notes.rstrip() + "\n", encoding="utf-8")
    print(args.out)


if __name__ == "__main__":
    main()
