#!/usr/bin/env node
/**
 * Run one measured production build of the Fumadocs + Next.js static-export
 * baseline and write a machine-readable result plus the raw build log.
 *
 * Usage:
 *   node scripts/run-build.mjs --mode cold --label fumadocs-1000-cold
 *   node scripts/run-build.mjs --mode warm --label fumadocs-1000-warm
 *
 * Modes:
 *   cold  Remove `.next` (Next/Turbopack cache) and `out` first. The fixture
 *         and installed dependencies are already present. This is the
 *         benchmark definition of a cold build for this baseline.
 *   warm  Keep `.next` and `out` from a preceding build, then run the same
 *         production build again. Next/Fumadocs still performs a full static
 *         export; this measures the browser-independent production pipeline,
 *         not a docforge-style dependency-aware incremental rebuild.
 *
 * Timing is wall clock from just before spawning the Next CLI to process exit,
 * measured with process.hrtime.bigint() (monotonic). Peak RSS is sampled at
 * 100 ms intervals from the build process's descendant tree on macOS/Linux and
 * is an approximation (RSS double-counts shared pages across processes).
 */
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  openSync,
  closeSync,
  readFileSync,
  readSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '..');
const NEXT_BIN = path.join(ROOT, 'node_modules', 'next', 'dist', 'bin', 'next');
const RESULTS_DIR = path.join(ROOT, 'results');
const MANIFEST_PATH = path.join(ROOT, 'fixture-manifest.json');
const SKIP_SEARCH_PARSE_BYTES = 256 * 1024 * 1024;

function parseArgs(argv) {
  const args = { mode: 'cold', label: null, pages: null, deepSearch: true };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--mode') args.mode = argv[++i];
    else if (arg === '--label') args.label = argv[++i];
    else if (arg === '--pages') args.pages = Number(argv[++i]);
    else if (arg === '--no-deep-search') args.deepSearch = false;
    else if (arg === '--help' || arg === '-h') {
      console.log(
        'Usage: node scripts/run-build.mjs --mode cold|warm [--label NAME] [--pages N] [--no-deep-search]',
      );
      process.exit(0);
    } else {
      throw new Error(`unknown option: ${arg} (try --help)`);
    }
  }
  if (!['cold', 'warm'].includes(args.mode)) throw new Error('--mode must be cold or warm');
  if (args.pages !== null && (!Number.isSafeInteger(args.pages) || args.pages < 1)) {
    throw new Error('--pages must be a positive integer');
  }
  return args;
}

function walkFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walkFiles(full));
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

function directoryBytes(dir) {
  if (!existsSync(dir)) return 0;
  let total = 0;
  for (const file of walkFiles(dir)) total += statSync(file).size;
  return total;
}

function fileSha256(file) {
  const hash = createHash('sha256');
  hash.update(readFileSync(file));
  return hash.digest('hex');
}

function pageExpectedHtml(url) {
  return url === '/' ? 'index.html' : `${url.slice(1)}.html`;
}

function readProcessTreeRssKb(rootPid) {
  let text;
  try {
    const args =
      process.platform === 'linux' ? ['-eo', 'pid=,ppid=,rss='] : ['-axo', 'pid=,ppid=,rss='];
    text = execFileSync('ps', args, { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  } catch {
    return null;
  }
  const children = new Map();
  const rss = new Map();
  for (const line of text.split('\n')) {
    const match = /^\s*(\d+)\s+(\d+)\s+(\d+)\s*$/.exec(line);
    if (!match) continue;
    const pid = Number(match[1]);
    const ppid = Number(match[2]);
    rss.set(pid, Number(match[3]));
    if (!children.has(ppid)) children.set(ppid, []);
    children.get(ppid).push(pid);
  }
  let total = 0;
  const seen = new Set();
  const stack = [rootPid];
  while (stack.length > 0) {
    const pid = stack.pop();
    if (seen.has(pid)) continue;
    seen.add(pid);
    total += rss.get(pid) ?? 0;
    for (const child of children.get(pid) ?? []) stack.push(child);
  }
  return total;
}

function readManifest(pagesArg) {
  if (!existsSync(MANIFEST_PATH)) {
    throw new Error('fixture-manifest.json is missing. Run: node scripts/generate-fixture.mjs --pages 1000 --clean');
  }
  const manifest = JSON.parse(readFileSync(MANIFEST_PATH, 'utf8'));
  if (pagesArg !== null && manifest.pageCount !== pagesArg) {
    throw new Error(`manifest pageCount is ${manifest.pageCount}, but --pages ${pagesArg} was requested`);
  }
  return manifest;
}

function validateBuild(manifest, deepSearch) {
  const outDir = path.join(ROOT, 'out');
  const outFiles = walkFiles(outDir);
  const relative = outFiles.map((file) => path.relative(outDir, file).split(path.sep).join('/'));
  const htmlFiles = relative.filter((file) => file.endsWith('.html'));
  const expectedHtml = manifest.pages.map((page) => pageExpectedHtml(page.url));
  const missingHtml = expectedHtml.filter((file) => !htmlFiles.includes(file));
  const unexpectedHtml = htmlFiles.filter((file) => !expectedHtml.includes(file));

  let outputBytes = 0;
  let nextStaticBytes = 0;
  const assetSuffixes = ['.js', '.css', '.woff2', '.woff', '.ttf', '.svg', '.png', '.ico', '.webp', '.avif'];
  let assetBytes = 0;
  for (const file of outFiles) {
    const size = statSync(file).size;
    outputBytes += size;
    const rel = path.relative(outDir, file).split(path.sep).join('/');
    if (rel.startsWith('_next/')) nextStaticBytes += size;
    if (rel.startsWith('_next/') && assetSuffixes.some((suffix) => rel.endsWith(suffix))) {
      assetBytes += size;
    }
  }

  const searchPath = path.join(outDir, 'api', 'search');
  if (!existsSync(searchPath)) throw new Error('static search artifact out/api/search is missing');
  const searchStat = statSync(searchPath);
  const search = {
    path: 'out/api/search',
    bytes: searchStat.size,
    sha256: fileSha256(searchPath),
    parsed: false,
    uniquePageIds: null,
    internalIds: null,
    narrative: null,
  };

  if (deepSearch && searchStat.size <= SKIP_SEARCH_PARSE_BYTES) {
    let parsed;
    try {
      parsed = JSON.parse(readFileSync(searchPath, 'utf8'));
    } catch (error) {
      throw new Error(`static search artifact is not valid JSON: ${error.message}`);
    }
    const ids = parsed?.internalDocumentIDStore?.internalIdToId;
    if (!Array.isArray(ids) || ids.length === 0) {
      throw new Error('static search artifact has no internalDocumentIDStore.internalIdToId entries');
    }
    const unique = new Set(ids.map((id) => String(id).split('#')[0]));
    search.parsed = true;
    search.uniquePageIds = unique.size;
    search.internalIds = ids.length;
    search.narrative = parsed?.type ?? null;
    if (unique.size !== manifest.pageCount) {
      throw new Error(`search index covers ${unique.size} page ids, expected ${manifest.pageCount}`);
    }
  } else {
    // Avoid a multi-hundred-MB JSON parse on the 10k run; verify shape and
    // that the artifact ends like a complete JSON object instead.
    const fd = openSync(searchPath, 'r');
    try {
      const headBuf = Buffer.alloc(Math.min(64, searchStat.size));
      readSync(fd, headBuf, 0, headBuf.length, 0);
      const head = headBuf.toString('utf8');
      if (!head.startsWith('{"type":"advanced"')) {
        throw new Error('static search artifact does not look like an advanced ZBSearch index');
      }
      const tailBuf = Buffer.alloc(Math.min(32, searchStat.size));
      readSync(fd, tailBuf, 0, tailBuf.length, searchStat.size - tailBuf.length);
      const tail = tailBuf.toString('utf8').trimEnd();
      if (!tail.endsWith('}')) throw new Error('static search artifact appears truncated');
    } finally {
      closeSync(fd);
    }
    search.narrative = 'advanced';
  }

  return {
    htmlFiles: htmlFiles.length,
    expectedHtmlFiles: expectedHtml.length,
    missingHtml,
    unexpectedHtml,
    outputFiles: outFiles.length,
    outputBytes,
    nextStaticBytes,
    initialAssetBytes: assetBytes,
    search,
  };
}

async function main() {
  let args;
  try {
    args = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`run-build: ${error.message}`);
    process.exit(2);
  }
  const manifest = readManifest(args.pages);
  if (!existsSync(NEXT_BIN)) {
    console.error('Next CLI not found. Run `npm ci` in benchmarks/baselines/fumadocs first.');
    process.exit(2);
  }
  mkdirSync(RESULTS_DIR, { recursive: true });

  const label = args.label ?? `fumadocs-${manifest.pageCount}-${args.mode}`;
  const logPath = path.join(RESULTS_DIR, `${label}.raw.log`);
  const resultPath = path.join(RESULTS_DIR, `${label}.json`);

  if (args.mode === 'cold') {
    rmSync(path.join(ROOT, '.next'), { recursive: true, force: true });
    rmSync(path.join(ROOT, 'out'), { recursive: true, force: true });
  } else {
    if (!existsSync(path.join(ROOT, '.next')) || !existsSync(path.join(ROOT, 'out'))) {
      console.error('warm mode requires a preceding build (.next and out). Run a cold build first.');
      process.exit(2);
    }
  }

  const env = {
    ...process.env,
    NEXT_TELEMETRY_DISABLED: '1',
    CI: '1',
    FORCE_COLOR: '0',
  };
  delete env.NODE_ENV;
  // macOS's sandbox blocks `ps`, so use the system time wrapper for a peak RSS
  // reading. The reported value is the maximum resident set size recorded by
  // wait4/getrusage for the Next process (not a sum of every worker); it is
  // reported as a clearly labelled approximation, never as process-tree RSS.
  const useTimeWrapper = process.platform === 'darwin' && existsSync('/usr/bin/time');

  const logFd = openSync(logPath, 'w');
  const startedNs = process.hrtime.bigint();
  const startedAt = new Date().toISOString();
  let child;
  let spawnError = null;
  try {
    const executable = useTimeWrapper ? '/usr/bin/time' : process.execPath;
    const childArgs = useTimeWrapper
      ? ['-l', process.execPath, NEXT_BIN, 'build']
      : [NEXT_BIN, 'build'];
    child = spawn(executable, childArgs, {
      cwd: ROOT,
      env,
      stdio: ['ignore', logFd, logFd],
      windowsHide: true,
    });
  } catch (error) {
    spawnError = error;
  }
  if (spawnError || !child) {
    closeSync(logFd);
    console.error(`run-build: failed to spawn Next: ${spawnError?.message ?? 'unknown error'}`);
    process.exit(1);
  }

  let peakRssKb = 0;
  let rssSamples = 0;
  const sample = () => {
    if (!child.pid) return;
    const rss = readProcessTreeRssKb(child.pid);
    if (rss !== null) {
      peakRssKb = Math.max(peakRssKb, rss);
      rssSamples++;
    }
  };
  const rssTimer = setInterval(sample, 100);
  sample();

  const { code, signal } = await new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (exitCode, exitSignal) => resolve({ code: exitCode, signal: exitSignal }));
  }).catch((error) => {
    clearInterval(rssTimer);
    closeSync(logFd);
    console.error(`run-build: failed to run Next: ${error.message}`);
    process.exit(1);
  });

  clearInterval(rssTimer);
  const endedNs = process.hrtime.bigint();
  closeSync(logFd);
  const wallMs = Number(endedNs - startedNs) / 1e6;
  const endedAt = new Date().toISOString();
  let timeWrapperMaxRssBytes = null;
  if (useTimeWrapper) {
    const rawLog = readFileSync(logPath, 'utf8');
    const rssMatch = /^\s*(\d+)\s+maximum resident set size\s*$/m.exec(rawLog);
    if (rssMatch) timeWrapperMaxRssBytes = Number(rssMatch[1]);
  }

  let validation = null;
  let failure = null;
  if (code === 0) {
    try {
      validation = validateBuild(manifest, args.deepSearch);
    } catch (error) {
      failure = error.message;
    }
  } else {
    failure = `next build exited with code ${code}${signal ? ` (signal ${signal})` : ''}`;
  }

  const result = {
    schemaVersion: 1,
    benchmark: 'fumadocs-next-static-export',
    label,
    mode: args.mode,
    command: `${useTimeWrapper ? '/usr/bin/time -l ' : ''}${process.execPath} ${path.relative(ROOT, NEXT_BIN)} build`,
    nodeVersion: process.version,
    platform: `${process.platform}-${process.arch}`,
    osRelease: os.release(),
    cpuModel: os.cpus()[0]?.model ?? null,
    cpuCount: os.cpus().length,
    totalMemoryBytes: os.totalmem(),
    startedAt,
    endedAt,
    wallMs: Number(wallMs.toFixed(1)),
    exitCode: code,
    signal: signal ?? null,
    ok: code === 0 && validation !== null,
    failure,
    fixture: {
      pageCount: manifest.pageCount,
      groupCount: manifest.groupCount,
      seed: manifest.seed,
      variant: manifest.variant,
      workload: manifest.workload,
      totalBytes: manifest.stats.totalBytes,
      meanBytesPerPage: manifest.stats.meanBytesPerPage,
      headingTotal: manifest.stats.headingTotal,
      linkTotal: manifest.stats.linkTotal,
      codeBlocks: manifest.stats.codeBlocks,
      contentSha256: manifest.contentSha256,
    },
    measurement: {
      timer: 'process.hrtime.bigint() around next build spawn to process close; includes Node startup and static search export',
      htmlReadyMs: null,
      searchReadyMs: null,
      note:
        'Fumadocs static export emits HTML and /api/search in one `next build`; the baseline does not expose separate HTML-ready and search-ready completion signals.',
      peakRssMiB:
        timeWrapperMaxRssBytes !== null
          ? Number((timeWrapperMaxRssBytes / 1024 / 1024).toFixed(1))
          : rssSamples > 0
            ? Number((peakRssKb / 1024).toFixed(1))
            : null,
      rssScope:
        timeWrapperMaxRssBytes !== null
          ? 'macOS /usr/bin/time -l maximum resident set size for the Next build process; not a process-tree sum'
          : 'ps descendant-tree RSS sum sampled every 100 ms; shared pages may be double counted',
      rssSamples,
      timeWrapperMaxRssBytes,
      cachePolicy:
        args.mode === 'cold'
          ? 'removed .next and out before the run'
          : 'reused .next and out from the preceding build; full production static export still runs',
    },
    validation: validation
      ? {
          ...validation,
          search: {
            ...validation.search,
            sha256: validation.search.sha256,
          },
        }
      : null,
    rawLog: path.relative(ROOT, logPath).split(path.sep).join('/'),
  };
  writeFileSync(resultPath, `${JSON.stringify(result, null, 2)}\n`);

  console.log(
    `${result.ok ? 'OK' : 'FAIL'} ${label}: wall=${(wallMs / 1000).toFixed(2)}s rss=${result.measurement.peakRssMiB ?? 'n/a'}MiB html=${validation?.htmlFiles ?? '-'} expectedPages=${manifest.pageCount}`,
  );
  if (validation) {
    console.log(
      `  output=${(validation.outputBytes / 1024 / 1024).toFixed(1)}MiB search=${(validation.search.bytes / 1024 / 1024).toFixed(2)}MiB (${validation.search.bytes} bytes) uniquePageIds=${validation.search.uniquePageIds ?? 'not parsed'} cache=${(directoryBytes(path.join(ROOT, '.next', 'cache')) / 1024 / 1024).toFixed(1)}MiB`,
    );
    if (validation.missingHtml.length > 0) {
      console.error(`  MISSING HTML (${validation.missingHtml.length}): ${validation.missingHtml.slice(0, 10).join(', ')}`);
    }
    if (validation.unexpectedHtml.length > 0) {
      console.log(`  other HTML: ${validation.unexpectedHtml.join(', ')}`);
    }
  }
  console.log(`  result: ${path.relative(ROOT, resultPath)}`);
  if (failure) {
    console.error(`  failure: ${failure}`);
    console.error(`  log: ${path.relative(ROOT, logPath)}`);
  }
  process.exit(result.ok ? 0 : 1);
}

main().catch((error) => {
  console.error(error.stack ?? error.message);
  process.exit(1);
});
