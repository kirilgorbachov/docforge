#!/usr/bin/env node
/**
 * Deterministic fixture generator for the Fumadocs + Next.js static-export
 * baseline used by docforge's benchmark harness.
 *
 * Layout (N total pages, including the root overview):
 *   content/docs/index.mdx
 *   content/docs/meta.json
 *   content/docs/group-01/index.mdx        (+ meta.json, page-001.mdx ...)
 *   ...
 *   content/docs/group-20/index.mdx        (+ meta.json, page-001.mdx ...)
 *
 * The generated corpus is the common-feature workload. Directive syntax is
 * intentionally absent: docforge directives and Fumadocs React components are
 * different authoring surfaces, so the primary comparison uses GFM-only pages.
 * A separate full-product fixture can be layered on top without changing the
 * page/group/heading/link/code counts recorded in the manifest.
 *
 * No timestamps, hostnames, or absolute paths are written to the fixture or
 * manifest. The same --pages and --seed always produce byte-identical output.
 */
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..');
const DEFAULT_OUT = path.join(ROOT, 'content', 'docs');
const DEFAULT_MANIFEST = path.join(ROOT, 'fixture-manifest.json');
const DEFAULT_PAGES = 1000;
const DEFAULT_SEED = 20261217;
const GENERATOR_VERSION = 1;
const GROUP_COUNT = 20;

const GROUPS = [
  ['Getting started', 'the first run from installation to a served preview'],
  ['Installation', 'installing the CLI and keeping toolchains reproducible'],
  ['Configuration', 'validating docforge.toml and the defaults that keep projects predictable'],
  ['Guides', 'complete workflows from authoring to deployment'],
  ['Core concepts', 'routing, metadata, build generations, and the incremental graph'],
  ['Authoring', 'writing Markdown that renders identically in every environment'],
  ['Components', 'declarative callouts, tabs, steps, and cards with accessible fallbacks'],
  ['Theming', 'design tokens, dark mode, and a layout that stays readable at every size'],
  ['Navigation', 'building a sidebar, breadcrumbs, and previous/next links from one model'],
  ['Search', 'indexing page content and finding it quickly from the keyboard'],
  ['Deployment', 'base paths, static output, redirects, and cache-friendly publishing'],
  ['Performance', 'measuring cold builds, warm rebuilds, and browser budgets without hype'],
  ['Security', 'escaping untrusted input and keeping the generated site safe to host'],
  ['Integrations', 'working with repositories, CI workflows, and static hosts'],
  ['CLI reference', 'running init, build, check, dev, preview, and clean with confidence'],
  ['API reference', 'the configuration types and generated artifacts that programs can rely on'],
  ['Recipes', 'small, repeatable solutions for documentation tasks teams meet every week'],
  ['Troubleshooting', 'diagnosing build, link, and cache problems from clear evidence'],
  ['Migration', 'moving an existing Markdown site without breaking links or anchors'],
  ['Contributing', 'developing the framework, running tests, and shipping releases'],
];

const TOPICS = [
  'Designing cache keys',
  'Routing without surprises',
  'Incremental rebuilds',
  'Theme tokens and contrast',
  'Responsive navigation',
  'Full-text search tuning',
  'Writing useful code samples',
  'Link validation workflows',
  'Base path deployments',
  'Safe content rendering',
  'Deterministic output',
  'Parallel page rendering',
  'Asset fingerprints',
  'Search result excerpts',
  'Accessible keyboard flows',
  'Dark mode without flashes',
  'Static redirect pages',
  'Breadcrumb consistency',
  'Heading anchor stability',
  'Build diagnostics',
  'Navigation ordering',
  'Draft previews',
  'Frontmatter validation',
  'Public asset isolation',
  'Output staging and rollback',
  'Cache recovery',
  'Thread scheduling',
  'Code highlighting caches',
  'Table of contents tracking',
  'Copy button source text',
  'Callout semantics',
  'Tab keyboard controls',
  'Step sequences',
  'Card link patterns',
  'Footnote references',
  'Task list rendering',
  'Table overflow handling',
  'Sitemap generation',
  'Canonical URLs',
  'Deployment checks',
];

const SEARCH_PROBES = [
  'cargo install docforge',
  'HTTP 401',
  'async runtime',
  'incremental build',
  'base path',
  'search index',
  'code highlighting',
  'dark mode',
  'static deployment',
  'accessibility audit',
];

const CODE_SNIPPETS = {
  rust: [
    [
      'use std::collections::BTreeMap;',
      '',
      'fn merge_tags(left: &BTreeMap<String, usize>, right: &BTreeMap<String, usize>) -> BTreeMap<String, usize> {',
      '    let mut merged = left.clone();',
      '    for (tag, count) in right {',
      '        *merged.entry(tag.clone()).or_insert(0) += count;',
      '    }',
      '    merged',
      '}',
    ].join('\n'),
    [
      '#[derive(Debug, Clone, PartialEq, Eq)]',
      'pub struct PageKey {',
      '    pub route: String,',
      '    pub source_hash: String,',
      '}',
      '',
      'pub fn needs_render(previous: Option<&PageKey>, next: &PageKey) -> bool {',
      '    previous.map_or(true, |old| old != next)',
      '}',
    ].join('\n'),
  ],
  typescript: [
    [
      'type Route = { path: string; title: string; order: number };',
      '',
      'export function sortRoutes(routes: Route[]): Route[] {',
      '  return [...routes].sort(',
      '    (a, b) => a.order - b.order || a.title.localeCompare(b.title),',
      '  );',
      '}',
    ].join('\n'),
    [
      'export async function copyCode(button: HTMLButtonElement) {',
      '  const source = button.closest("pre")?.querySelector("code")?.textContent ?? "";',
      '  await navigator.clipboard.writeText(source);',
      '  button.dataset.state = "copied";',
      '}',
    ].join('\n'),
  ],
  bash: [
    [
      'cargo install --path . --locked',
      'docforge check --strict',
      'docforge build --threads 8 --timings',
    ].join('\n'),
    [
      'cargo fmt --check',
      'cargo clippy --workspace --all-targets -- -D warnings',
      'cargo test --workspace',
    ].join('\n'),
  ],
  python: [
    [
      'from dataclasses import dataclass',
      '',
      '@dataclass',
      'class Page:',
      '    route: str',
      '    words: int',
      '',
      'def reading_minutes(page: Page) -> int:',
      '    return max(1, round(page.words / 250))',
    ].join('\n'),
    [
      'def chunk(items, size):',
      '    for start in range(0, len(items), size):',
      '        yield items[start : start + size]',
    ].join('\n'),
  ],
  json: [
    [
      '{',
      '  "site": { "title": "Atlas", "base_path": "/docs/" },',
      '  "build": { "strict": true, "threads": 8 },',
      '  "search": { "enabled": true }',
      '}',
    ].join('\n'),
    [
      '{',
      '  "version": 1,',
      '  "pages": [',
      '    { "route": "/", "title": "Documentation overview" },',
      '    { "route": "/guides/", "title": "Guides" }',
      '  ]',
      '}',
    ].join('\n'),
  ],
  toml: [
    [
      '[site]',
      'title = "Atlas"',
      'description = "A documentation site"',
      'base_path = "/docs/"',
      '',
      '[build]',
      'strict = true',
      'content_dir = "docs"',
    ].join('\n'),
    [
      '[search]',
      'enabled = true',
      '',
      '[theme]',
      'accent = "#6366f1"',
      'mode = "system"',
    ].join('\n'),
  ],
  yaml: [
    [
      'site:',
      '  title: Atlas',
      '  language: en',
      'navigation:',
      '  - label: Getting started',
      '    directory: getting-started',
    ].join('\n'),
    [
      'title: Installation',
      'description: Install and configure Atlas.',
      'order: 20',
      'sidebar_label: Install',
    ].join('\n'),
  ],
  html: [
    [
      '<nav aria-label="Documentation">',
      '  <a href="/docs/" aria-current="page">Overview</a>',
      '  <a href="/docs/guides/">Guides</a>',
      '</nav>',
    ].join('\n'),
    [
      '<figure class="df-callout">',
      '  <figcaption>Important</figcaption>',
      '  <p>This configuration is required.</p>',
      '</figure>',
    ].join('\n'),
  ],
  css: [
    [
      ':root {',
      '  --df-accent: #6366f1;',
      '  --df-radius: 0.75rem;',
      '}',
      '.df-card:focus-visible {',
      '  outline: 2px solid var(--df-accent);',
      '  outline-offset: 2px;',
      '}',
    ].join('\n'),
    [
      '@media (prefers-reduced-motion: reduce) {',
      '  *, *::before, *::after {',
      '    animation-duration: 0.01ms !important;',
      '    transition-duration: 0.01ms !important;',
      '  }',
      '}',
    ].join('\n'),
  ],
  sql: [
    [
      'SELECT path, title',
      'FROM pages',
      'WHERE published = TRUE',
      'ORDER BY path',
      'LIMIT 20;',
    ].join('\n'),
    [
      'SELECT language, COUNT(*) AS blocks',
      'FROM code_samples',
      'GROUP BY language',
      'ORDER BY blocks DESC;',
    ].join('\n'),
  ],
};

const LANGUAGES = Object.keys(CODE_SNIPPETS);

const SAFETY_PARAGRAPHS = [
  'Treat every input as untrusted text: validate frontmatter, normalize paths, and check links before the output is published. A failed validation must leave the last good generation untouched.',
  'Small pages are easier to review, cache, and move. Keep generated state out of source control and make every derived file reproducible from checked-in inputs.',
  'A predictable default is a feature. Document the value in one place, validate it when loading configuration, and surface a source location when validation fails.',
  'The fastest build is the one that does no unnecessary work. Fingerprint inputs, reuse immutable intermediate records, and recompute only the stages whose inputs or settings changed.',
];

const IMPLEMENTATION_PARAGRAPHS = [
  'Editorial changes should not invalidate unrelated routes. Store parsed records separately from rendered pages so that a body-only edit can reuse navigation, heading state, and cached highlight fragments.',
  'Routes and links form a graph. Resolve them after discovery, detect duplicate or ambiguous targets, and keep redirects explicit so a rename never leaves a dangling reference behind.',
  'Static output is easier to trust when it is staged first. Validate every file in a temporary generation and switch to it only after all pages, assets, and search records are present.',
  'Measure before optimizing. Stage timings, cache hits, rendered pages, and bytes written tell you which part of the pipeline actually deserves attention on the next change.',
];

const OVERVIEW_SENTENCES = [
  'A dependable setup keeps the authoring loop fast and the release build reproducible.',
  'Good tooling is mostly invisible: pages stay readable and builds stay predictable.',
  'The smallest useful change is easier to test, cache, and explain than a large rewrite.',
  'Clear defaults make the right behaviour the easy choice for every contributor.',
  'A reproducible fixture turns vague performance claims into decisions you can defend.',
  'Predictable output is the foundation for fast rebuilds, reliable links, and calm releases.',
];

function parseArgs(argv) {
  const args = {
    pages: DEFAULT_PAGES,
    seed: DEFAULT_SEED,
    out: DEFAULT_OUT,
    manifest: DEFAULT_MANIFEST,
    clean: false,
    variant: 'common',
    codeHeavy: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--pages' || arg === '--seed' || arg === '--out' || arg === '--manifest' || arg === '--variant') {
      const value = argv[++i];
      if (value === undefined) throw new Error(`missing value for ${arg}`);
      if (arg === '--pages') args.pages = Number(value);
      else if (arg === '--seed') args.seed = Number(value);
      else if (arg === '--out') args.out = path.resolve(process.cwd(), value);
      else if (arg === '--manifest') args.manifest = path.resolve(process.cwd(), value);
      else args.variant = value;
    } else if (arg === '--clean') {
      args.clean = true;
    } else if (arg === '--code-heavy') {
      args.codeHeavy = true;
    } else if (arg === '--help' || arg === '-h') {
      console.log(`Usage: node scripts/generate-fixture.mjs [options]

  --pages N       Total pages including the root overview (default ${DEFAULT_PAGES}, minimum 1)
  --seed N        Deterministic content seed (default ${DEFAULT_SEED})
  --out DIR       Output content directory (default content/docs)
  --manifest FILE Manifest path (default fixture-manifest.json)
  --clean         Remove the output directory before writing
  --variant NAME  common (default). full is intentionally not implemented here.
  --code-heavy    Add two extra code blocks per page for the code-heavy workload
`);
      process.exit(0);
    } else {
      throw new Error(`unknown option: ${arg} (try --help)`);
    }
  }
  if (!Number.isSafeInteger(args.pages) || args.pages < 1) throw new Error('--pages must be a positive integer');
  if (!Number.isSafeInteger(args.seed)) throw new Error('--seed must be a safe integer');
  if (args.variant !== 'common') {
    throw new Error(
      'only --variant common is generated: directive syntax differs between frameworks and is excluded from the primary common-feature benchmark',
    );
  }
  return args;
}

function hash32(value) {
  let x = (value + 0x9e3779b9) >>> 0;
  x = Math.imul(x ^ (x >>> 16), 0x85ebca6b) >>> 0;
  x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35) >>> 0;
  return (x ^ (x >>> 16)) >>> 0;
}

function pick(list, key) {
  return list[hash32(key) % list.length];
}

function pad(value, width = 3) {
  return String(value).padStart(width, '0');
}

function folderName(groupIndex) {
  return `group-${pad(groupIndex + 1, 2)}`;
}

function buildPlan(args) {
  const total = args.pages;
  const groups = [];
  if (total > 1) {
    const groupCount = Math.min(GROUP_COUNT, total - 1);
    const remaining = total - 1;
    const base = Math.floor(remaining / groupCount);
    const extra = remaining % groupCount;
    let ordinal = 1; // 0 is the root overview
    for (let g = 0; g < groupCount; g++) {
      const pageCount = base + (g < extra ? 1 : 0);
      if (pageCount < 1) throw new Error('internal error: empty group');
      const [title, blurb] = GROUPS[g];
      const slug = folderName(g);
      const entries = [];
      // Every group has an index page and (pageCount - 1) numbered content pages.
      for (let local = 0; local < pageCount; local++) {
        const isGroupIndex = local === 0;
        const contentIndex = local; // local 0 -> group index; 1.. -> page-001..
        const topic = isGroupIndex ? null : TOPICS[(g * 7 + local - 1) % TOPICS.length];
        const suffix = local === 0 ? '' : ` ${pad(local, 3)}`;
        entries.push({
          slug,
          groupIndex: g,
          groupTitle: title,
          groupBlurb: blurb,
          isGroupIndex,
          pageInGroup: local,
          sourceIndex: ordinal,
          title: isGroupIndex ? title : `${topic}${suffix}`,
          topic: isGroupIndex ? title.toLowerCase() : topic.toLowerCase(),
          topicTitle: isGroupIndex ? title : topic,
          filename: isGroupIndex ? 'index.mdx' : `page-${pad(local)}.mdx`,
        });
        ordinal++;
      }
      groups.push({ slug, title, blurb, entries });
    }
    if (ordinal !== total) throw new Error(`internal error: generated ${ordinal} pages, expected ${total}`);
  }
  return { total, groups };
}

function pageUrl(groupSlug, filename) {
  const base = filename === 'index.mdx' ? `/${groupSlug}` : `/${groupSlug}/${filename.replace(/\.mdx$/, '')}`;
  return base;
}

function normalizeRoute(url) {
  return url === '/' ? '/' : `${url.replace(/\/$/, '')}/`;
}

function linkTo(label, href) {
  return `[${label}](${href})`;
}

function rootPage(args, plan) {
  const groups = plan.groups;
  const firstGroups = groups.slice(0, 3);
  const groupLinks = firstGroups.map((g, i) => `${i + 1}. ${linkTo(`the ${g.title} group`, `/${g.slug}`)}`).join('\n');
  const groupCount = groups.length;
  return {
    filename: 'index.mdx',
    url: '/',
    title: 'Documentation overview',
    description: `A deterministic ${args.pages.toLocaleString('en-US')}-page documentation corpus for docforge and Fumadocs benchmarks.`,
    content: `---
title: "Documentation overview"
description: "A deterministic ${args.pages.toLocaleString('en-US')}-page documentation corpus for docforge and Fumadocs benchmarks."
---

This corpus is generated from a public seed and is designed to exercise routing, navigation, internal links, headings, tables, task lists, and build-time highlighted code at realistic scale. It contains ${args.pages.toLocaleString('en-US')} pages arranged in ${groupCount} nested groups${args.codeHeavy ? ' with a code-heavy variant' : ''}.

## How the fixture is organized

Every page is self-contained and links to its neighbours. Group indexes collect the pages below them, while content pages carry an overview, a checklist, an implementation example, a verification table, and next steps. Start with ${linkTo('the Getting started group', groups[0]?.slug ? `/${groups[0].slug}` : '/')} or jump straight to a group below.

${groupLinks || '- This single-page fixture starts and ends here.'}

## Search probes

Use the generated search index to find the exact phrases \`cargo install docforge\`, \`HTTP 401\`, and \`async runtime\`. Search results should point at the corresponding page and section rather than at navigation or hidden chrome. Other pages carry probe phrases such as \`incremental build\`, \`base path\`, and \`search index\`.

## Build and verify

Run the production static build with:

\`\`\`bash
docforge build --threads 8 --timings
\`\`\`

Compare the generated output with a clean build after incremental edits. A correct fixture has at least two headings and two internal links on every page, and a warm build returns the same bytes as a cold build.

| Check | Expected result |
| --- | --- |
| Groups | ${groupCount} groups, each with an index page |
| Routes | ${args.pages.toLocaleString('en-US')} canonical pages |
| Search | Probe phrases resolve to this corpus |

Avoid ~~unchecked assumptions~~ about cache invalidation; verify them with the fixture instead.
`,
  };
}

function renderGenericPage(page, plan, args, nextTarget) {
  const group = plan.groups[page.groupIndex];
  const langA = LANGUAGES[(page.sourceIndex + args.seed) % LANGUAGES.length];
  const langB = LANGUAGES[(page.sourceIndex + 3 + args.seed) % LANGUAGES.length];
  const snippetA = pick(CODE_SNIPPETS[langA], args.seed + page.sourceIndex * 17 + 3);
  const snippetB = pick(CODE_SNIPPETS[langB], args.seed + page.sourceIndex * 31 + 11);
  const probe = SEARCH_PROBES[(page.sourceIndex + args.seed) % SEARCH_PROBES.length];
  const safety = pick(SAFETY_PARAGRAPHS, args.seed + page.sourceIndex * 13 + 1);
  const implementation = pick(IMPLEMENTATION_PARAGRAPHS, args.seed + page.sourceIndex * 19 + 5);
  const isIndex = page.isGroupIndex;
  const indexHref = isIndex ? '/' : './index.mdx';
  const nextHref = nextTarget.href;
  const nextTopic = nextTarget.topicTitle ?? nextTarget.title;
  const topic = page.topicTitle;
  const topicLower = topic.toLowerCase();
  const nextSentence =
    nextTarget.kind === 'root'
      ? `Return to [the documentation overview](/) when you are ready to explore another group.`
      : `Continue with [the next page](${nextHref}) to see how ${nextTopic} builds on this setup.`;
  const backSentence = isIndex
    ? `Browse [the documentation overview](/) for other groups.`
    : `Return to [the ${group.title} overview](${indexHref}) for related pages.`;
  let extraCode = '';
  if (args.codeHeavy) {
    const langC = LANGUAGES[(page.sourceIndex + 5 + args.seed) % LANGUAGES.length];
    const langD = LANGUAGES[(page.sourceIndex + 7 + args.seed) % LANGUAGES.length];
    extraCode = `
### Additional ${langC} sample

\`\`\`${langC}
${pick(CODE_SNIPPETS[langC], args.seed + page.sourceIndex * 37 + 21)}
\`\`\`

\`\`\`${langD}
${pick(CODE_SNIPPETS[langD], args.seed + page.sourceIndex * 41 + 29)}
\`\`\`
`;
  }

  const content = `---
title: ${JSON.stringify(page.title)}
description: ${JSON.stringify(`A practical guide to ${topicLower} for teams shipping documentation with docforge.`)}
---

This page covers ${topicLower} for the ${group.title.toLowerCase()} section. It is page ${page.sourceIndex + 1} of ${args.pages} and uses \`${probe}\` as its search probe. Examples stay small enough to repeat in a clean build.

## Overview

${topicTitleSentence(topic)} ${pick(OVERVIEW_SENTENCES, args.seed + page.sourceIndex * 23 + 9)}

- Keep inputs beside the documents they describe.
- Prefer explicit defaults over hidden state.
- Measure the result with a repeatable fixture.

## Prerequisites

You need a checkout containing the documentation sources and a staging directory that can be replaced safely.

- [x] Generated output is excluded from version control.
- [ ] Every internal link has been checked after the edit.

### Working safely with ${topicLower}

${safety}

## Implementation

The ${langA} example below shows a compact step for ${topicLower}. Values are explicit so local development and a release build behave the same way.

\`\`\`${langA}
${snippetA}
\`\`\`

${implementation}

## Verification

Build once with an empty cache, then again with a warm cache. Search for \`${probe}\` to confirm that the index was refreshed.

| Check | Expected result |
| --- | --- |
| Route | The page resolves without a redirect |
| Links | Previous, next, and group links resolve |
| Search | The probe phrase returns this page |

## Next steps

${nextSentence} ${backSentence}

\`\`\`${langB}
${snippetB}
\`\`\`
${extraCode}`;

  return {
    filename: page.filename,
    url: pageUrl(group.slug, page.filename),
    title: page.title,
    description: `A practical guide to ${topicLower} for teams shipping documentation with docforge.`,
    content,
  };
}

function topicTitleSentence(topic) {
  return `${topic} has to work at two speeds: the author's save-to-preview loop and the release build that publishes thousands of pages.`;
}

function buildPages(args, plan) {
  const files = [];
  const pages = [];
  const root = rootPage(args, plan);
  files.push({ path: 'index.mdx', content: root.content });
  pages.push({ path: 'index.mdx', url: root.url, title: root.title, bytes: Buffer.byteLength(root.content) });

  for (let g = 0; g < plan.groups.length; g++) {
    const group = plan.groups[g];
    const meta = {
      title: group.title,
      pages: group.entries.map((p) => p.filename.replace(/\.mdx$/, '')),
    };
    files.push({ path: `${group.slug}/meta.json`, content: `${JSON.stringify(meta, null, 2)}\n` });

    for (let e = 0; e < group.entries.length; e++) {
      const page = group.entries[e];
      let nextTarget;
      if (page.isGroupIndex) {
        const first = group.entries[1];
        if (first) {
          nextTarget = {
            kind: 'page',
            href: `./${first.filename}`,
            title: first.title,
            topicTitle: first.topicTitle,
          };
        } else if (plan.groups[g + 1]) {
          nextTarget = {
            kind: 'group',
            href: `../${plan.groups[g + 1].slug}/index.mdx`,
            title: plan.groups[g + 1].title,
            topicTitle: plan.groups[g + 1].title,
          };
        } else {
          nextTarget = { kind: 'root', href: '/', title: 'Documentation overview' };
        }
      } else if (group.entries[e + 1]) {
        const next = group.entries[e + 1];
        nextTarget = {
          kind: 'page',
          href: `./${next.filename}`,
          title: next.title,
          topicTitle: next.topicTitle,
        };
      } else if (plan.groups[g + 1]) {
        nextTarget = {
          kind: 'group',
          href: `../${plan.groups[g + 1].slug}/index.mdx`,
          title: plan.groups[g + 1].title,
          topicTitle: plan.groups[g + 1].title,
        };
      } else {
        nextTarget = { kind: 'root', href: '/', title: 'Documentation overview' };
      }

      const rendered = renderGenericPage(page, plan, args, nextTarget);
      files.push({ path: `${group.slug}/${page.filename}`, content: rendered.content });
      pages.push({
        path: `${group.slug}/${page.filename}`,
        url: rendered.url,
        normalizedRoute: normalizeRoute(rendered.url),
        title: rendered.title,
        bytes: Buffer.byteLength(rendered.content),
      });
    }
  }

  const rootMeta = {
    title: 'Documentation',
    pages: ['index', ...plan.groups.map((g) => g.slug)],
  };
  files.push({ path: 'meta.json', content: `${JSON.stringify(rootMeta, null, 2)}\n` });
  return { files, pages };
}

function analyze(files, pages) {
  let totalBytes = 0;
  let headingTotal = 0;
  let linkTotal = 0;
  let codeBlocks = 0;
  const headingCounts = { h2: 0, h3: 0, h4: 0 };
  const languageCounts = {};
  const linkCountsByPage = [];

  for (const page of pages) {
    const file = files.find((f) => f.path === page.path);
    totalBytes += file.content.length;
    let inFence = false;
    let linksThisPage = 0;
    let headingsThisPage = 0;
    let fencesThisPage = 0;
    for (const line of file.content.split('\n')) {
      if (line.startsWith('```')) {
        if (!inFence) {
          fencesThisPage++;
          codeBlocks++;
          const lang = line.slice(3).trim().split(/\s+/)[0];
          if (lang) languageCounts[lang] = (languageCounts[lang] ?? 0) + 1;
        }
        inFence = !inFence;
        continue;
      }
      if (inFence) continue;
      const heading = /^(#{2,4})\s+/.exec(line);
      if (heading) {
        const level = heading[1].length;
        headingCounts[`h${level}`]++;
        headingTotal++;
        headingsThisPage++;
      }
      const links = line.matchAll(/\[[^\]]+\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g);
      for (const match of links) {
        const href = match[1];
        if (!/^[a-z][a-z0-9+.-]*:/i.test(href)) {
          linkTotal++;
          linksThisPage++;
        }
      }
    }
    page.bytes = file.content.length;
    linkCountsByPage.push(linksThisPage);
  }

  return {
    totalBytes,
    meanBytesPerPage: Number((totalBytes / pages.length).toFixed(1)),
    headingCounts,
    headingTotal,
    linkTotal,
    minLinksPerPage: Math.min(...linkCountsByPage),
    codeBlocks,
    languageCounts,
    codeFencesPerPageMin: undefined,
  };
}

function main() {
  let args;
  try {
    args = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`generate-fixture: ${error.message}`);
    process.exit(2);
  }

  const outDir = path.resolve(args.out);
  if (outDir === ROOT || outDir === path.dirname(ROOT) || outDir === path.parse(outDir).root) {
    throw new Error(`refusing unsafe --out path: ${outDir}`);
  }
  if (existsSync(outDir) && !statSync(outDir).isDirectory()) {
    throw new Error(`--out must be a directory: ${outDir}`);
  }
  if (args.clean && existsSync(outDir)) rmSync(outDir, { recursive: true, force: true });
  mkdirSync(outDir, { recursive: true });

  const plan = buildPlan(args);
  const { files, pages } = buildPages(args, plan);

  // Remove stale generated files so a smaller fixture never inherits leftovers.
  if (existsSync(outDir)) {
    for (const entry of readdirSync(outDir)) rmSync(path.join(outDir, entry), { recursive: true, force: true });
  }
  for (const file of files) {
    const target = path.join(outDir, file.path);
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, file.content);
  }

  const stats = analyze(files, pages);
  const hash = createHash('sha256');
  for (const file of [...files].sort((a, b) => a.path.localeCompare(b.path))) {
    hash.update(file.path);
    hash.update('\0');
    hash.update(file.content);
    hash.update('\0');
  }
  const manifest = {
    schemaVersion: GENERATOR_VERSION,
    generator: 'benchmarks/baselines/fumadocs/scripts/generate-fixture.mjs',
    workload: args.codeHeavy ? 'code-heavy' : 'standard',
    variant: args.variant,
    seed: args.seed,
    pageCount: pages.length,
    groupCount: plan.groups.length,
    stats: {
      ...stats,
      codeBlocksPerPage: Number((stats.codeBlocks / pages.length).toFixed(2)),
    },
    contentSha256: hash.digest('hex'),
    groups: plan.groups.map((g) => ({ slug: g.slug, title: g.title, pageCount: g.entries.length })),
    pages,
  };
  mkdirSync(path.dirname(args.manifest), { recursive: true });
  writeFileSync(args.manifest, `${JSON.stringify(manifest, null, 2)}\n`);

  console.log(`generated ${pages.length} pages in ${plan.groups.length} groups`);
  console.log(
    `bytes=${stats.totalBytes} mean=${stats.meanBytesPerPage} headings=${stats.headingTotal} links=${stats.linkTotal} codeBlocks=${stats.codeBlocks} sha256=${manifest.contentSha256}`,
  );
  console.log(`manifest: ${path.relative(process.cwd(), args.manifest)}`);
  console.log(`content:  ${path.relative(process.cwd(), outDir)}`);
}

main();
