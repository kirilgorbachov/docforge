#!/usr/bin/env node
/*
 * docforge browser acceptance suite.
 *
 * Requires a built binary and existing production output for the project:
 *   cargo build --release --locked
 *   ./target/release/docforge build --strict
 *   cd tests/browser && npm ci && npx playwright install chromium
 *   node run.cjs
 *
 * Starts `docforge preview --port 0` itself (never rebuilds), checks real
 * search/tabs/theme/mobile/no-JS/axe behaviour, and writes release screenshots.
 */
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { chromium } = require("playwright-core");

function arg(name, fallback) {
  const i = process.argv.indexOf(`--${name}`);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
}
const projectRoot = path.resolve(arg("project", path.resolve(__dirname, "../..")));
const docforge = path.resolve(arg("docforge", path.join(projectRoot, "target/release/docforge")));
const screenshotDir = path.resolve(arg("screenshots", path.join(projectRoot, "screenshots")));
const only = arg("grep", "");

function findChromium() {
  if (process.env.CHROMIUM_PATH && fs.existsSync(process.env.CHROMIUM_PATH)) return process.env.CHROMIUM_PATH;
  try {
    const p = chromium.executablePath();
    if (p && fs.existsSync(p)) return p;
  } catch (_) {}
  const cache = path.join(os.homedir(), "Library/Caches/ms-playwright");
  if (fs.existsSync(cache)) {
    const dirs = fs.readdirSync(cache).filter((n) => /^chromium_headless_shell-|^chromium-/.test(n)).sort().reverse();
    for (const d of dirs) {
      const candidates = [
        path.join(cache, d, "chrome-headless-shell-mac-arm64/chrome-headless-shell"),
        path.join(cache, d, "chrome-mac/Chromium.app/Contents/MacOS/Chromium"),
        path.join(cache, d, "chrome-linux/headless_shell"),
        path.join(cache, d, "chrome-linux/headless-shell"),
      ];
      for (const c of candidates) if (fs.existsSync(c)) return c;
    }
  }
  return null;
}

async function startPreview() {
  assert.ok(fs.existsSync(docforge), `docforge binary not found: ${docforge}\nBuild it with: cargo build --release --locked`);
  const child = spawn(docforge, ["--json", "preview", "--port", "0"], { cwd: projectRoot, stdio: ["ignore", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.on("data", (d) => { stderr += d.toString(); });
  const url = await new Promise((resolve, reject) => {
    let buf = "";
    const timer = setTimeout(() => reject(new Error(`preview did not become ready.\n${stderr}`)), 30000);
    child.stdout.on("data", (d) => {
      buf += d.toString();
      const lines = buf.split("\n");
      buf = lines.pop();
      for (const line of lines) {
        try {
          const j = JSON.parse(line);
          if (j.event === "ready") { clearTimeout(timer); resolve(j.url); }
        } catch (_) {}
      }
    });
    child.on("exit", (code) => { clearTimeout(timer); reject(new Error(`preview exited with ${code}. ${stderr}`)); });
  });
  return { child, url, stderr: () => stderr };
}

const results = [];
async function step(name, fn) {
  if (only && !name.includes(only)) return;
  try {
    await fn();
    results.push({ name, ok: true });
    console.log(`PASS ${name}`);
  } catch (error) {
    results.push({ name, ok: false, error: String(error && error.message ? error.message : error) });
    console.error(`FAIL ${name}\n  ${String(error && error.stack ? error.stack : error).split("\n").slice(0, 5).join("\n  ")}`);
  }
}

async function axe(page, label, allowed = []) {
  await page.addScriptTag({ path: require.resolve("axe-core/axe.min.js") });
  const res = await page.evaluate(async () => {
    return await axe.run(document, {
      runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
      resultTypes: ["violations"],
    });
  });
  const violations = res.violations.filter((v) => !allowed.includes(v.id));
  console.log(`  axe ${label}: ${violations.length} violation(s)`);
  for (const v of violations) {
    console.log(`    ${v.impact} ${v.id}: ${v.help} (${v.nodes.length} node(s); e.g. ${v.nodes[0].target.join(" ")})`);
  }
  const serious = violations.filter((v) => v.impact === "serious" || v.impact === "critical");
  assert.equal(serious.length, 0, `axe serious/critical violations on ${label}: ${serious.map((v) => v.id).join(", ")}`);
  return violations;
}

(async () => {
  fs.mkdirSync(screenshotDir, { recursive: true });
  const preview = await startPreview();
  const executablePath = findChromium();
  const browser = await chromium.launch({ ...(executablePath ? { executablePath } : {}), headless: true, args: ["--no-sandbox"] });
  const errors = [];
  const newPage = async (context, opts = {}) => {
    const page = await context.newPage();
    page.on("console", (msg) => { if (msg.type() === "error") errors.push(`${msg.text()}`); });
    page.on("pageerror", (err) => errors.push(String(err)));
    if (opts.width) await page.setViewportSize({ width: opts.width, height: opts.height || 900 });
    return page;
  };

  try {
    const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, colorScheme: "light" });
    const page = await newPage(context);

    await step("page structure, single H1, active sidebar and metadata", async () => {
      await page.goto(preview.url + "guide/components/", { waitUntil: "load" });
      assert.match(await page.title(), /Components/);
      assert.equal(await page.locator("h1").count(), 1, "exactly one H1");
      assert.equal(await page.locator(".nav-link.is-active").innerText(), "Components");
      assert.equal(await page.locator('a[aria-current="page"]').count() >= 1, true);
      assert.equal(await page.locator(".code-block").count() >= 5, true);
      assert.equal(await page.locator(".callout").count(), 4);
      assert.equal(await page.locator('.tabs[data-tabs]').count() >= 1, true);
      assert.equal(await page.locator(".steps > .step").count() >= 3, true);
      assert.equal(await page.locator(".cards .card").count() >= 1, true);
      assert.equal(await page.locator(".toc--desktop .toc__link").count() >= 5, true);
    });

    await step("tabs: click and ArrowRight keyboard activation", async () => {
      const tablist = page.locator(".tabs").first();
      const tabs = tablist.locator('[role="tab"]');
      assert.equal(await tabs.count(), 3);
      assert.equal(await tablist.locator(".tabs__panel:visible").count(), 1);
      await tabs.first().focus();
      await page.keyboard.press("ArrowRight");
      assert.equal(await tabs.nth(1).getAttribute("aria-selected"), "true");
      assert.equal(await page.evaluate(() => document.activeElement.textContent.trim()), "Linux");
      assert.equal(await tablist.locator(".tabs__panel:visible").count(), 1);
      const visiblePanelId = await tablist.locator(".tabs__panel:visible").getAttribute("id");
      assert.equal(visiblePanelId, await tabs.nth(1).getAttribute("aria-controls"));
      await tabs.nth(1).click();
      assert.equal(await tabs.nth(1).getAttribute("aria-selected"), "true");
    });

    await step("search: open, idle state, results, links and section links", async () => {
      await page.goto(preview.url + "guide/incremental-builds/", { waitUntil: "load" });
      await page.keyboard.press("Control+K");
      await page.waitForSelector("#search-dialog[open]", { timeout: 5000 });
      await page.waitForFunction(() => {
        const s = document.querySelector("#search-status");
        return s && s.textContent.trim().length > 0;
      }, { timeout: 10000 });
      const idle = await page.locator("#search-status").innerText();
      assert.match(idle, /Search titles|Type to search/i);
      await page.fill("#search-input", "incremental");
      await page.waitForFunction(() => document.querySelectorAll("#search-results .search-result").length > 0, { timeout: 15000 });
      const count = await page.locator(".search-result").count();
      assert.equal(count > 0, true);
      assert.equal(await page.locator(".search-result__link").count(), count);
      assert.equal(await page.locator(".search-result mark").count() > 0, true);
      const sectionCount = await page.locator(".search-result__section").count();
      assert.equal(sectionCount > 0, true, "Pagefind section links should be rendered");
      const firstSection = page.locator(".search-result__section").first();
      const sectionHref = await firstSection.getAttribute("href");
      assert.match(sectionHref, /^\/[^/]*/);
      await firstSection.click();
      await page.waitForTimeout(500);
      assert.equal(await page.locator("#search-dialog").evaluate((d) => d.open), false);
      assert.match(page.url(), /#/);
      assert.equal(page.url().includes("/guide/incremental-builds/"), true);
    });

    await step("search: Enter opens a result and closes the dialog; focus restores", async () => {
      await page.goto(preview.url + "guide/incremental-builds/", { waitUntil: "load" });
      await page.evaluate(() => document.activeElement && document.activeElement.blur());
      await page.keyboard.press("Control+K");
      await page.waitForSelector("#search-dialog[open]");
      await page.fill("#search-input", "cargo install");
      await page.waitForFunction(() => {
        const first = document.querySelector("#search-results .search-result");
        return first && first.classList.contains("is-active");
      }, { timeout: 15000 });
      const chosenHref = await page.locator(".search-result__link").first().getAttribute("href");
      await page.keyboard.press("Enter");
      await page.waitForURL((u) => u.pathname !== "/guide/incremental-builds/", { timeout: 8000 });
      assert.equal(new URL(page.url()).pathname, new URL(chosenHref, page.url()).pathname);
      await page.waitForTimeout(150);
      assert.equal(await page.locator("#search-dialog").evaluate((d) => d.open), false);
      await page.evaluate(() => document.activeElement && document.activeElement.blur());
      await page.keyboard.press("Control+K");
      await page.waitForSelector("#search-dialog[open]");
      await page.waitForTimeout(400);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(150);
      assert.equal(await page.evaluate(() => document.activeElement && document.activeElement.hasAttribute("data-search-open")), true);
    });

    await step("search: keyboard arrow navigation and empty state", async () => {
      await page.keyboard.press("Control+K");
      await page.waitForSelector("#search-dialog[open]");
      await page.fill("#search-input", "zzzzunlikelyqueryzzzz");
      await page.waitForFunction(() => {
        const s = document.querySelector("#search-status");
        return s && /No results/.test(s.textContent);
      }, { timeout: 15000 });
      assert.equal(await page.locator(".search-result").count(), 0);
      await page.fill("#search-input", "theme");
      await page.waitForFunction(() => {
        const first = document.querySelector("#search-results .search-result");
        return document.querySelectorAll("#search-results .search-result").length >= 2 && first && first.classList.contains("is-active");
      }, { timeout: 15000 });
      await page.waitForTimeout(250);
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction(() => {
        const rows = document.querySelectorAll("#search-results .search-result");
        return rows.length >= 2 && rows[1].classList.contains("is-active");
      }, { timeout: 5000 });
      await page.keyboard.press("ArrowDown");
      await page.waitForFunction(() => {
        const rows = document.querySelectorAll("#search-results .search-result");
        return rows.length >= 3 && rows[2].classList.contains("is-active");
      }, { timeout: 5000 });
      await page.keyboard.press("Escape");
    });

    await step("theme toggle cycles and persists without wrong-theme flash markers", async () => {
      await page.goto(preview.url + "guide/components/", { waitUntil: "load" });
      const before = await page.evaluate(() => ({ theme: document.documentElement.dataset.theme, pref: document.documentElement.dataset.themePreference, bg: getComputedStyle(document.body).backgroundColor }));
      assert.equal(before.theme, "light");
      await page.locator("[data-theme-toggle]").click();
      await page.waitForFunction(() => document.documentElement.dataset.themePreference === "light");
      await page.locator("[data-theme-toggle]").click();
      await page.waitForFunction(() => document.documentElement.dataset.theme === "dark");
      const dark = await page.evaluate(() => ({ bg: getComputedStyle(document.body).backgroundColor, c: getComputedStyle(document.documentElement).getPropertyValue("--df-bg").trim() }));
      assert.notEqual(dark.bg, before.bg);
      assert.equal(dark.c, "#0e1015");
      await page.reload({ waitUntil: "load" });
      assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark", "dark preference persists across reload");
      assert.equal(await page.evaluate(() => localStorage.getItem("docforge:theme")), "dark");
      await page.screenshot({ path: path.join(screenshotDir, "search-theme-dark-1440.png"), fullPage: false });
      await page.evaluate(() => localStorage.removeItem("docforge:theme"));
    });

    await step("mobile: no horizontal scroll, drawer focus/escape/backdrop", async () => {
      const mobile = await newPage(context, { width: 390, height: 844 });
      await mobile.goto(preview.url + "guide/components/", { waitUntil: "load" });
      assert.equal(await mobile.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), true);
      await mobile.locator("[data-nav-toggle]").click();
      await mobile.waitForFunction(() => document.documentElement.dataset.navOpen === "true");
      assert.equal(await mobile.locator("[data-nav-toggle]").getAttribute("aria-expanded"), "true");
      assert.equal(await mobile.locator(".sidebar").isVisible(), true);
      await mobile.keyboard.press("Escape");
      await mobile.waitForFunction(() => document.documentElement.dataset.navOpen !== "true");
      assert.equal(await mobile.evaluate(() => document.activeElement && document.activeElement.hasAttribute("data-nav-toggle")), true);
      await mobile.locator("[data-nav-toggle]").click();
      await mobile.locator("[data-sidebar-backdrop]").click({ position: { x: 380, y: 300 } });
      await mobile.waitForFunction(() => document.documentElement.dataset.navOpen !== "true");
      await mobile.close();
    });

    await step("no-JS: navigation readable, all tab panels visible, dark OS fallback, clear fallbacks", async () => {
      const nojs = await browser.newContext({ viewport: { width: 768, height: 900 }, javaScriptEnabled: false, colorScheme: "dark" });
      const p = await nojs.newPage();
      const errs = [];
      p.on("pageerror", (e) => errs.push(String(e)));
      await p.goto(preview.url + "guide/components/", { waitUntil: "load" });
      assert.equal(await p.locator(".sidebar").isVisible(), true);
      assert.equal(await p.locator(".topbar__menu").isVisible(), false);
      assert.equal(await p.locator(".search-trigger").isVisible(), false);
      assert.equal(await p.locator(".theme-toggle").isVisible(), false);
      assert.equal(await p.locator(".tabs__tab").first().isVisible(), false, "tab buttons hidden without JS");
      const panels = await p.locator(".tabs__panel").count();
      assert.equal(panels >= 3, true);
      assert.equal(await p.locator(".tabs__panel:visible").count(), panels, "all panels readable without JS");
      assert.equal(await p.locator(".tabs__panel-title").first().isVisible(), true);
      assert.equal(await p.locator(".copy-button").first().isVisible(), false);
      assert.equal(await p.locator(".copy-fallback").first().isVisible(), true);
      const bg = await p.evaluate(() => getComputedStyle(document.body).backgroundColor);
      assert.equal(bg, "rgb(14, 16, 21)", "no-JS system dark fallback applies");
      assert.equal(await p.evaluate(() => document.documentElement.classList.contains("js")), false);
      assert.equal(errs.length, 0);
      await nojs.close();
    });

    await step("accessibility: axe WCAG 2.2 AA on normal page and open search dialog", async () => {
      await page.goto(preview.url + "guide/components/", { waitUntil: "load" });
      await axe(page, "guide/components light");
      await page.emulateMedia({ colorScheme: "dark" });
      await page.reload({ waitUntil: "load" });
      await axe(page, "guide/components dark");
      await page.emulateMedia({ colorScheme: "light" });
      await page.reload({ waitUntil: "load" });
      await page.keyboard.press("Control+K");
      await page.fill("#search-input", "theme");
      await page.waitForFunction(() => document.querySelectorAll("#search-results .search-result").length >= 2, { timeout: 15000 });
      await axe(page, "search dialog with results");
      await page.keyboard.press("Escape");
    });

    await step("release screenshots: 390/768/1440 in light and dark", async () => {
      const shot = await browser.newContext({ viewport: { width: 1440, height: 1000 }, colorScheme: "light" });
      const p = await shot.newPage();
      for (const scheme of ["light", "dark"]) {
        await p.emulateMedia({ colorScheme: scheme });
        for (const width of [1440, 768, 390]) {
          await p.setViewportSize({ width, height: width === 390 ? 844 : 1000 });
          await p.goto(preview.url + "guide/components/", { waitUntil: "load" });
          await p.waitForTimeout(250);
          assert.equal(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), true, `no horizontal scroll at ${width}`);
          await p.screenshot({ path: path.join(screenshotDir, `guide-components-${width}-${scheme}.png`), fullPage: true });
        }
      }
      await p.emulateMedia({ colorScheme: "light" });
      await p.setViewportSize({ width: 1440, height: 1000 });
      await p.goto(preview.url, { waitUntil: "load" });
      await p.waitForTimeout(250);
      await p.screenshot({ path: path.join(screenshotDir, "home-1440-light.png"), fullPage: true });
      await p.keyboard.press("Control+K");
      await p.fill("#search-input", "cargo install");
      await p.waitForFunction(() => document.querySelectorAll("#search-results .search-result").length > 0, { timeout: 15000 });
      await p.screenshot({ path: path.join(screenshotDir, "search-dialog-1440-light.png"), fullPage: false });
      await p.keyboard.press("Escape");
      await shot.close();
    });

    await step("no browser console/page errors", async () => {
      assert.deepEqual(errors, []);
    });
  } finally {
    await browser.close().catch(() => {});
    preview.child.kill("SIGINT");
  }

  const failed = results.filter((r) => !r.ok);
  fs.writeFileSync(path.join(__dirname, "test-results.json"), JSON.stringify({ generatedAt: new Date().toISOString(), previewUrl: preview.url, results, consoleErrors: errors }, null, 2));
  console.log(`\n${results.length - failed.length}/${results.length} browser checks passed; ${errors.length} console error(s).`);
  if (failed.length) {
    console.error("Failed:\n" + failed.map((f) => ` - ${f.name}: ${f.error}`).join("\n"));
    process.exitCode = 1;
  }
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
