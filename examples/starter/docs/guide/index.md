---
title: Guides
description: Practical, task-focused walkthroughs for writing and shipping docs.
sidebar_label: Overview
order: 0
---

The guides cover the parts of docforge you will use every day.

## Choose a guide

:::cards
:::card title="Components" href="./components.md"
The complete component catalogue: callouts, tabs, steps, cards and code.
:::
:::

## A simple authoring loop

:::steps
### Write
Add or edit a Markdown file under `docs/`.
### Preview
Run `docforge dev` and keep the browser open.
### Validate
Run `docforge check` before opening a pull request.
:::

:::warning title="Drafts are not published"
A page with `draft: true` is visible in dev with a banner, but excluded from
production builds. Links to drafts fail production validation.
:::
