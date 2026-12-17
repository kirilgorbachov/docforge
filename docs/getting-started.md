---
title: Getting started
description: From an empty folder to a deployable documentation site in a few minutes.
order: 20
---

## Install the CLI

From a source checkout, compile the release binary:

```sh
cargo build --release --locked
./target/release/docforge --version
```

For local development you can also use `cargo install --path . --locked`.
Release archives contain a single native executable and checksums; copy it
onto your `PATH`.

## Create a project

```sh
docforge init my-docs
cd my-docs
docforge dev
```

Open <http://127.0.0.1:3000>. `init` is completely offline. It writes a
starter with examples of every supported component, refuses to overwrite
existing files, and lists collisions instead of doing a partial scaffold.
Use `--force` only when you explicitly consent to overwriting scaffold paths.

The generated tree looks like this:

```text
my-docs/
├── docforge.toml
├── docs/
│   ├── index.md
│   ├── getting-started.md
│   ├── guide/
│   │   ├── index.md
│   │   └── components.md
│   └── api/
│       └── index.md
├── public/
│   └── logo.svg
└── README.md
```

## Write your first page

Create `docs/guide/hello.md`:

```markdown
---
title: Hello, docs
description: A first page with a callout and a code sample.
order: 20
---

## A new heading

Write normal Markdown, add a [link](../getting-started.md), and save.

:::note title="Try it"
Edit this paragraph and watch the browser update.
:::
```

The page is routed to `/guide/hello/` automatically. Its title comes from
frontmatter, the first H1, or a humanized filename — in that order. A body H1
that repeats the title is suppressed so the page has exactly one generated
H1.

## Run the authoring loop

:::steps
### Develop
Run `docforge dev`. It performs an initial dev generation, watches `docs/`,
`public/` and `docforge.toml`, debounces saves and reloads browsers over
server-sent events after a coherent generation is ready.
### Validate
Run `docforge check`. It loads configuration and content, resolves routes and
navigation, validates links and anchors, and renders every active page in
memory — without publishing or writing cache.
### Build
Run `docforge build`. Output and search index are staged, verified and then
activated. A failed build leaves the previous output untouched.
### Preview
Run `docforge preview`. It serves the built `dist/` exactly as built and never
rebuilds silently. It verifies the output manifest and content hashes first.
:::

:::note title="Dev output is separate"
`docforge dev` serves its generations from `.docforge/dev-site/`. Production
output in `dist/` is only written by `docforge build`, so a running dev server
never mutates what you are about to deploy. Dev pages include the draft banner,
the live-reload client and a dev overlay for failed edits.
:::

## Deploy

`docforge build` produces a complete static directory in `dist/`: HTML, hashed
theme assets, copied public and content assets, redirect pages, a themed 404
page and a local Pagefind search bundle. Upload it to any ordinary static host.

If your documentation lives at a subpath, set `site.base_path`:

```toml
[site]
base_path = "/docs/"
```

The output directory always represents the site mount root. With the setting
above, `/guide/hello/` is written to `dist/guide/hello/index.html` and its
public URL is `/docs/guide/hello/`. Root-relative links in Markdown are
base-aware and never double-prefixed.

Read [Deployment](./guide/deployment.md) for GitHub Pages, generic hosts and a
tested CSP recommendation.

## Next steps

- Browse the [component catalogue](./guide/components.md).
- Learn the [authoring rules](./guide/markdown.md) and [routing model](./guide/markdown.md#routing).
- Tune [configuration](./guide/configuration.md), [navigation](./guide/configuration.md#navigation) and [theming](./guide/theming.md).
