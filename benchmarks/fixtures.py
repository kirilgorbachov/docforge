#!/usr/bin/env python3
"""Deterministic docforge benchmark fixture generator.

Standard workload: N pages, average ~2 KiB Markdown, nested groups, >=2 headings
and >=2 internal links per page, representative code fences, and directives on
a subset of pages. Same seed => identical bytes.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import random
import shutil
from pathlib import Path

SEED = 20261217
LANGUAGES = ["rust", "typescript", "javascript", "python", "bash", "json", "toml", "yaml", "html", "css", "sql"]
SNIPPETS = {
    "rust": 'fn main() {\n    let items: Vec<String> = vec!["docs".into(), "search".into()];\n    for item in &items {\n        println!("{item}");\n    }\n}',
    "typescript": 'type Result<T> = { ok: true; value: T } | { ok: false; error: string };\nconst answer: Result<number> = { ok: true, value: 42 };\nconsole.log(answer);',
    "javascript": 'const pages = await fetch("/api/pages").then((r) => r.json());\nconst draft = pages.find((page) => page.draft);\nconsole.log(pages.length, draft?.title);',
    "python": 'from pathlib import Path\n\ndef headings(markdown: str) -> list[str]:\n    return [line[3:].strip() for line in markdown.splitlines() if line.startswith("## ")]',
    "bash": 'docforge check\ncargo build --release --locked\n./target/release/docforge build --timings',
    "json": '{\n  "site": { "title": "Benchmark", "base_path": "/" },\n  "build": { "strict": true }\n}',
    "toml": '[site]\ntitle = "Benchmark"\nbase_path = "/docs/"\n\n[search]\nenabled = true',
    "yaml": 'title: Benchmark page\ndescription: Deterministic fixture\norder: 10\ndraft: false\nredirect_from:\n  - /old-page/',
    "html": '<article class="card">\n  <h2>Static docs</h2>\n  <p>No hydration required.</p>\n</article>',
    "css": ':root { --accent: #6366f1; --bg: #fbfaf7; }\n.card { border: 1px solid var(--accent); padding: 1rem; }',
    "sql": 'SELECT slug, title, published_at\nFROM pages\nWHERE draft = false\nORDER BY "order" ASC\nLIMIT 20;',
}


def fixture_plan(n: int) -> list[int]:
    """Return the number of pages (including the group index) in each group."""
    groups = 10 if n <= 100 else 20 if n <= 1000 else 100
    remaining = n - 1
    base, extra = divmod(remaining, groups)
    return [base + (1 if i < extra else 0) for i in range(groups)]


def page_text(index: int, group: int, number: int, group_size: int, groups: int) -> tuple[str, dict]:
    """Return (markdown, metrics) for page index (0 = root index)."""
    stats = {"h2": 0, "h3": 0, "h4": 0, "links": 0, "code": 0, "directives": 0}
    if index == 0:
        lines = ["---", "title: Docforge benchmark documentation", "description: Deterministic benchmark fixture root.", "order: 0", "---", ""]
        lines += ["## Overview", "", "A deterministic documentation workload for measuring docforge builds.", ""]
        lines += ["## Groups", ""]
        for g in range(1, groups + 1):
            lines.append(f"- [Group {g:03d}](g{g:03d}/index.md)")
        stats["h2"] = 2
        stats["links"] = groups
        lines += ["", "## Details", "", "Every page has at least two headings and two internal links.", ""]
        stats["h2"] += 1
        return "\n".join(lines) + "\n", stats

    is_group_index = number == 1
    stem = f"Group {group:03d}" if is_group_index else f"Benchmark page {group:03d}-{number:03d}"
    title = f"{stem} overview" if is_group_index else stem
    order = 0 if is_group_index else number * 10
    desc = f"Deterministic fixture page for group {group:03d}, covering docs, links and search."
    lines = ["---", f"title: {title}", f"description: {desc}", f"order: {order}", "---", ""]
    lines += ["## Overview", "", desc, "The page checks routing, navigation, code fences and full-text search.", ""]

    links = 0
    if is_group_index:
        if group_size > 1:
            lines.append("[Start with the first page](./page-002.md)")
            links += 1
        if group < groups:
            lines.append(f"[Next group](../g{group + 1:03d}/index.md)")
            links += 1
        lines.append("[Jump to Details](#details)")
        links += 1
    else:
        lines.append("[Group overview](./index.md) · [Back to Overview](#overview) · [Details](#details)")
        links += 3
        if number < group_size:
            lines.append(f"\nContinue with [the next page](./page-{number + 1:03d}.md) or [the group overview](./index.md).")
            links += 2
        else:
            lines.append(f"\nThis is the last page in the group. Return to [the group overview](./index.md) or read [the next group](../g{min(group + 1, groups):03d}/index.md).")
            links += 2
    lines.append("")

    lines += ["## Details", "", "Search for `HTTP 401`, `cargo install`, `async` and the unique token `token-{0:05d}`.".format(index), ""]
    lang = LANGUAGES[(index + group) % len(LANGUAGES)]
    lines += ["### Example implementation", "", "```" + lang, SNIPPETS[lang], "```", ""]
    stats["code"] += 1
    stats["h3"] += 1

    lines += [
        "### Implementation notes",
        "",
        "Documentation changes should be small, reviewable and buildable in a single pass. "
        "The reference deployment runs validation before publishing, keeps a content-addressed cache, "
        "and reports timings for parsing, rendering, search indexing and publication. "
        "A useful page explains one idea completely, links to related material, and includes an example that a reader can copy.",
        "",
        "Configuration stays explicit: paths are relative to the project file, unknown keys are rejected, "
        "and output directories are never allowed to overlap source assets. These constraints make builds "
        "predictable on laptops and CI runners alike.",
        "",
        "```" + LANGUAGES[(index + group + 3) % len(LANGUAGES)],
        SNIPPETS[LANGUAGES[(index + group + 3) % len(LANGUAGES)]],
        "```",
        "",
        "| Setting | Value | Purpose |",
        "|---|---|---|",
        f"| page | {index:05d} | Stable identifier in the fixture |",
        f"| group | {group:03d} | Nested navigation section |",
        "| search | enabled | Pagefind indexes the rendered article |",
        "| strict | true | Broken links and anchors fail the build |",
        "",
        "- Keep headings descriptive and unique within the page.",
        "- Prefer source-relative Markdown links; renamed routes are resolved through frontmatter.",
        "- Validate with `docforge check` before opening a pull request.",
        "",
    ]
    stats["h3"] += 1
    stats["h2"] += 2
    stats["code"] += 1
    stats["links"] += 1

    if index % 7 == 0:
        lines += [':::note title="Benchmark note"', "", f"Directive content for page {index:05d}: typed attributes are validated and escaped.", "", ":::", ""]
        stats["directives"] += 1
    if index % 11 == 0:
        lines += [":::tabs", ':::tab title="Rust"', "```rust", "let value = 401u16;", "```", ":::", ':::tab title="TypeScript"', "```typescript", "const value: number = 401;", "```", ":::", ":::", ""]
        stats["directives"] += 1
    if index % 13 == 0:
        lines += [":::steps", "### Install", "Run `cargo install docforge`.", "### Build", "Run `docforge build`.", ":::", ""]
        stats["directives"] += 1
    if index % 17 == 0:
        lines += [":::cards", ':::card title="Read the guide" href="./index.md"', "A card renders as an ordinary link.", ":::", ":::", ""]
        stats["directives"] += 1

    if index % 5 == 0:
        lines += ["### Notes", "", "> A blockquote with *emphasis* and ~~strikethrough~~ plus a [reference link](./index.md).", ""]
        stats["h3"] += 1
        links += 1
    if index % 9 == 0:
        lines += ["#### Deep detail", "", "Additional context for table-of-contents coverage.", ""]
        stats["h4"] += 1

    lines += ["## Code and tables", "", "| Field | Value |", "|---|---|", f"| page | {index} |", "| group | " + f"{group:03d}" + " |", "", "```bash", "docforge build --timings", "```", ""]
    stats["code"] += 1
    stats["h2"] += 2
    stats["links"] += links
    return "\n".join(lines) + "\n", stats


def generate(target: Path, pages: int, seed: int = SEED, clean: bool = True) -> dict:
    if clean and target.exists():
        shutil.rmtree(target)
    docs = target / "docs"
    docs.mkdir(parents=True, exist_ok=True)
    group_sizes = fixture_plan(pages)
    groups = len(group_sizes)
    rng = random.Random(seed)
    totals = {"h2": 0, "h3": 0, "h4": 0, "links": 0, "code": 0, "directives": 0}
    total_bytes = 0
    digest = hashlib.sha256()
    for idx in range(pages):
        if idx == 0:
            group, number, size = 0, 0, 0
        else:
            rem = idx - 1
            group = 1
            while rem >= group_sizes[group - 1]:
                rem -= group_sizes[group - 1]
                group += 1
            number = rem + 1
            size = group_sizes[group - 1]
        text, stats = page_text(idx, group, number, size, groups)
        for k in totals:
            totals[k] += stats[k]
        total_bytes += len(text.encode("utf-8"))
        digest.update(text.encode("utf-8"))
        rel = "index.md" if idx == 0 else (f"g{group:03d}/index.md" if number == 1 else f"g{group:03d}/page-{number:03d}.md")
        path = docs / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    (target / "docforge.toml").write_text(
        '[site]\ntitle = "Docforge benchmark"\ndescription = "Deterministic benchmark fixture"\nlanguage = "en"\n\n[build]\nstrict = true\n\n[search]\nenabled = true\n',
        encoding="utf-8",
    )
    (target / "public").mkdir(exist_ok=True)
    (target / "public" / "favicon.txt").write_text("fixture\n", encoding="utf-8")
    manifest = {
        "schema": 1,
        "seed": seed,
        "pages": pages,
        "groups": groups,
        "groupSizeMin": min(group_sizes),
        "groupSizeMax": max(group_sizes),
        "totalBytes": total_bytes,
        "meanBytesPerPage": round(total_bytes / pages, 2),
        "headings": {"h2": totals["h2"], "h3": totals["h3"], "h4": totals["h4"], "total": totals["h2"] + totals["h3"] + totals["h4"]},
        "internalLinkOccurrences": totals["links"],
        "codeFences": totals["code"],
        "directives": totals["directives"],
        "languages": LANGUAGES,
        "sha256OfPageContents": digest.hexdigest(),
        "variant": "standard",
    }
    return manifest


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--pages", type=int, default=100)
    ap.add_argument("--target", type=Path, default=Path(".scratch/bench-fixtures/standard-100"))
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument("--manifest-out", type=Path)
    ap.add_argument("--no-clean", action="store_true")
    args = ap.parse_args()
    manifest = generate(args.target, args.pages, args.seed, clean=not args.no_clean)
    text = json.dumps(manifest, indent=2, sort_keys=True)
    if args.manifest_out:
        args.manifest_out.parent.mkdir(parents=True, exist_ok=True)
        args.manifest_out.write_text(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
