#!/usr/bin/env python3
"""Verify relative Markdown file links and heading anchors across tracked docs."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import unicodedata
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent

FENCE_RE = re.compile(r"^\s*(`{3,}|~{3,})")
HEADING_RE = re.compile(r"^\s{0,3}(#{1,6})\s+(.*?)\s*$")
HTML_ANCHOR_RE = re.compile(r'<a\s+[^>]*(?:id|name)=["\']([^"\']+)["\']', re.IGNORECASE)
INLINE_CODE_RE = re.compile(r"(`+)([^`]|(?!(?<!`)\1(?!`))`)*\1")
MD_LINK_RE = re.compile(r"!?\[(?:[^\[\]]|\[[^\[\]]*\])*\]\(([^)\n]+)\)")
REF_DEF_RE = re.compile(r"^\s{0,3}\[([^\]]+)\]:\s*(\S+)")

EXTERNAL_SCHEMES = (
    "http://",
    "https://",
    "mailto:",
    "tel:",
    "file://",
    "data:",
    "javascript:",
)


def tracked_markdown_files() -> list[Path]:
    try:
        out = subprocess.check_output(
            ["git", "ls-files", "-z", "--", "*.md"],
            cwd=ROOT,
        )
        paths = [
            ROOT / p
            for p in out.decode("utf-8").split("\0")
            if p
            and not p.startswith("crates/troll/embedded/")
            and (ROOT / p).is_file()
        ]
        if paths:
            return sorted(paths)
    except (OSError, subprocess.CalledProcessError):
        pass

    result: list[Path] = []
    skip_dirs = {".git", "target", "node_modules"}
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in skip_dirs]
        for name in filenames:
            if name.endswith(".md"):
                result.append(Path(dirpath) / name)
    return sorted(result)


def strip_markdown_inline(text: str) -> str:
    # Strip trailing ATX closing hashes
    text = re.sub(r"\s+#+\s*$", "", text)
    # Replace markdown links/images with their label
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", text)
    # Strip inline code backticks
    text = text.replace("`", "")
    # Strip HTML tags
    text = re.sub(r"<[^>]+>", "", text)
    return text.strip()


def github_slug(heading_text: str) -> str:
    plain = strip_markdown_inline(heading_text).lower()
    out: list[str] = []
    for ch in plain:
        if ch == " ":
            out.append("-")
        elif ch in ("-", "_"):
            out.append(ch)
        else:
            cat = unicodedata.category(ch)
            if cat[0] in ("L", "N"):
                out.append(ch)
    return "".join(out)


def parse_anchors(path: Path) -> set[str]:
    anchors: set[str] = set()
    counts: dict[str, int] = {}
    in_fence = False
    fence_char = ""
    fence_len = 0

    for line in path.read_text(encoding="utf-8").splitlines():
        m = FENCE_RE.match(line)
        if m:
            marker = m.group(1)
            if not in_fence:
                in_fence = True
                fence_char = marker[0]
                fence_len = len(marker)
                continue
            if marker[0] == fence_char and len(marker) >= fence_len:
                in_fence = False
                continue
        if in_fence:
            continue

        for html_id in HTML_ANCHOR_RE.findall(line):
            anchors.add(html_id.strip().lower())

        hm = HEADING_RE.match(line)
        if hm:
            base = github_slug(hm.group(2))
            if not base:
                continue
            seen = counts.get(base, 0)
            counts[base] = seen + 1
            slug = base if seen == 0 else f"{base}-{seen}"
            anchors.add(slug)

    return anchors


def strip_inline_code(line: str) -> str:
    return INLINE_CODE_RE.sub("", line)


def clean_target(raw: str) -> str:
    target = raw.strip()
    if target.startswith("<"):
        if target.endswith(">") and target.count(">") == 1:
            return target[1:-1].strip()
        # Placeholder paths like `<cargo registry>/...` are not real relative files.
        return ""
    # Drop optional title: path "title" or path 'title'
    parts = target.split(None, 1)
    return parts[0] if parts else ""


def check_file(path: Path, anchor_cache: dict[Path, set[str]]) -> list[str]:
    errors: list[str] = []
    rel_src = path.relative_to(ROOT).as_posix()
    in_fence = False
    fence_char = ""
    fence_len = 0

    for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        m = FENCE_RE.match(line)
        if m:
            marker = m.group(1)
            if not in_fence:
                in_fence = True
                fence_char = marker[0]
                fence_len = len(marker)
                continue
            if marker[0] == fence_char and len(marker) >= fence_len:
                in_fence = False
                continue
        if in_fence:
            continue

        stripped = strip_inline_code(line)
        raw_targets = [match.group(1) for match in MD_LINK_RE.finditer(stripped)]
        ref_match = REF_DEF_RE.match(stripped)
        if ref_match:
            raw_targets.append(ref_match.group(2))

        for raw in raw_targets:
            target = clean_target(raw)
            if not target:
                continue
            lower = target.lower()
            if lower.startswith(EXTERNAL_SCHEMES) or target.startswith("//"):
                continue

            if "#" in target:
                path_part, fragment = target.split("#", 1)
            else:
                path_part, fragment = target, ""

            path_part = unquote(path_part)
            fragment = unquote(fragment).strip()

            if path_part == "":
                dest = path
            else:
                if path_part.startswith("/"):
                    dest = (ROOT / path_part.lstrip("/")).resolve()
                else:
                    dest = (path.parent / path_part).resolve()

            if not dest.exists():
                errors.append(
                    f"{rel_src}:{lineno}: broken link target '{target}' (missing {dest.relative_to(ROOT) if dest.is_relative_to(ROOT) else dest})"
                )
                continue

            if fragment and dest.is_file() and dest.suffix.lower() == ".md":
                if dest not in anchor_cache:
                    anchor_cache[dest] = parse_anchors(dest)
                if fragment.lower() not in anchor_cache[dest]:
                    rel_dest = (
                        dest.relative_to(ROOT).as_posix()
                        if dest.is_relative_to(ROOT)
                        else str(dest)
                    )
                    errors.append(
                        f"{rel_src}:{lineno}: broken anchor '#{fragment}' in '{rel_dest}' (link '{target}')"
                    )

    return errors


def main() -> int:
    files = tracked_markdown_files()
    anchor_cache: dict[Path, set[str]] = {}
    all_errors: list[str] = []
    for path in files:
        all_errors.extend(check_file(path, anchor_cache))

    if all_errors:
        for err in all_errors:
            print(err, file=sys.stderr)
        print(
            f"\nFound {len(all_errors)} broken Markdown link(s) across {len(files)} file(s).",
            file=sys.stderr,
        )
        return 1

    print(f"Markdown links OK ({len(files)} tracked files checked).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
