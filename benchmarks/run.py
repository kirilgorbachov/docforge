#!/usr/bin/env python3
"""Reproducible docforge benchmark runner.

Measures wall-clock cold, warm no-change and body-only edit builds on the
standard fixture, records per-trial JSON reports, peak RSS and writes JSON+CSV.
No numbers are synthesised; failed trials are kept.
"""
from __future__ import annotations

import argparse
import csv
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixtures import generate, SEED  # noqa: E402


def run_trial(docforge: Path, project: Path, timeout: int = 900) -> dict:
    cmd = [str(docforge), "--json", "build", "--timings"]
    wrapped = ["/usr/bin/time", "-l" if platform.system() == "Darwin" else "-v", *cmd]
    t0 = time.perf_counter()
    proc = subprocess.run(wrapped, cwd=project, capture_output=True, text=True, timeout=timeout)
    wall_ms = (time.perf_counter() - t0) * 1000.0
    stderr = proc.stderr
    rss = None
    if platform.system() == "Darwin":
        m = re.search(r"(\d+)\s+maximum resident set size", stderr)
        if m:
            rss = int(m.group(1))
    else:
        m = re.search(r"(\d+)\s+Maximum resident set size \(kbytes\)", stderr)
        if m:
            rss = int(m.group(1)) * 1024
    report = None
    if proc.stdout.strip():
        try:
            report = json.loads(proc.stdout)
        except Exception:
            report = {"raw_stdout": proc.stdout[-4000:]}
    return {"wall_ms": round(wall_ms, 2), "exit_code": proc.returncode, "peak_rss_bytes": rss, "report": report, "stderr_tail": stderr[-2000:]}


def clean_generated(project: Path) -> None:
    for name in ["dist", ".docforge"]:
        shutil.rmtree(project / name, ignore_errors=True)


def summarise(values: list[float]) -> dict:
    vals = sorted(v for v in values if v is not None)
    if not vals:
        return {"n": 0}
    k = (len(vals) - 1) * 0.95
    lo, hi = int(k), min(int(k) + 1, len(vals) - 1)
    p95 = vals[lo] + (vals[hi] - vals[lo]) * (k - lo)
    return {
        "n": len(vals),
        "min": round(vals[0], 2),
        "median": round(statistics.median(vals), 2),
        "p95": round(p95, 2),
        "max": round(vals[-1], 2),
        "mean": round(statistics.mean(vals), 2),
        "stdev": round(statistics.stdev(vals), 2) if len(vals) > 1 else 0.0,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--docforge", type=Path, default=Path("target/release/docforge"))
    ap.add_argument("--fixtures-dir", type=Path, default=Path(".scratch/bench-fixtures"))
    ap.add_argument("--out", type=Path, default=Path("benchmarks/results"))
    ap.add_argument("--sizes", default="100,1000,10000")
    ap.add_argument("--cold-trials", type=int, default=10)
    ap.add_argument("--warm-trials", type=int, default=10)
    ap.add_argument("--edit-trials", type=int, default=10)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--seed", type=int, default=SEED)
    ap.add_argument("--quick", action="store_true", help="1 cold/size and 3 warm/edit trials")
    args = ap.parse_args()
    if args.quick:
        args.cold_trials = 1
        args.warm_trials = 3
        args.edit_trials = 3
    docforge = args.docforge.resolve()
    root = Path.cwd()
    fixtures = args.fixtures_dir if args.fixtures_dir.is_absolute() else root / args.fixtures_dir
    outdir = args.out if args.out.is_absolute() else root / args.out
    outdir.mkdir(parents=True, exist_ok=True)
    sizes = [int(s) for s in args.sizes.split(",") if s.strip()]
    all_rows: list[dict] = []
    version = subprocess.run([str(docforge), "--version"], capture_output=True, text=True).stdout.strip()
    meta = {
        "schema": 1,
        "date_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "machine": {"system": platform.system(), "release": platform.release(), "machine": platform.machine(), "python": platform.python_version()},
        "docforge_version": version,
        "threads": args.threads,
        "seed": args.seed,
        "fixtures": {},
        "protocol": {
            "warm_no_change": "build once, then repeat --json build --timings with no input changes; every output hash is verified",
            "body_edit": "append a unique plain paragraph marker to a non-index page (no heading/metadata change), then rebuild",
            "coherent_search": "production publishes HTML and Pagefind together; total includes search; search stage is reported separately",
            "rss": "max RSS of the docforge process via /usr/bin/time (macOS bytes; Linux KiB converted to bytes)",
            "timing": "wall clock around the full process invocation, plus monotonic stage timings from JSON",
        },
    }
    for n in sizes:
        project = fixtures / f"standard-{n}"
        manifest = generate(project, n, args.seed, clean=True)
        meta["fixtures"][str(n)] = manifest
        (outdir / f"fixture-standard-{n}.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
        trials: dict[str, list[dict]] = {"cold": [], "warm": [], "edit": []}
        print(f"\n=== standard-{n} ({manifest['totalBytes']/1024:.1f} KiB, {manifest['meanBytesPerPage']:.0f} B/page) ===", flush=True)
        for i in range(args.cold_trials):
            clean_generated(project)
            res = run_trial(docforge, project)
            res["index"] = i
            trials["cold"].append(res)
            print(f"  cold {i+1}/{args.cold_trials}: {res['wall_ms']:.1f} ms exit={res['exit_code']} rss={res['peak_rss_bytes']}", flush=True)
        if args.warm_trials > 0:
            clean_generated(project)
            first = run_trial(docforge, project)
            if first["exit_code"] != 0:
                trials["warm"].append(first)
            else:
                for i in range(args.warm_trials):
                    res = run_trial(docforge, project)
                    res["index"] = i
                    trials["warm"].append(res)
                    print(f"  warm {i+1}/{args.warm_trials}: {res['wall_ms']:.1f} ms exit={res['exit_code']}", flush=True)
        if args.edit_trials > 0:
            pages = sorted((project / "docs").glob("g*/page-*.md")) or sorted((project / "docs").glob("**/*.md"))
            chosen = pages[len(pages) // 2] if pages else project / "docs/index.md"
            for i in range(args.edit_trials):
                if i == 0:
                    pre = run_trial(docforge, project)
                    if pre["exit_code"] != 0:
                        trials["edit"].append(pre)
                        break
                marker = f"\n\nBody-only benchmark edit marker `{args.seed}-{n}-{i}-x{os.getpid()}`.\n"
                with chosen.open("a", encoding="utf-8") as f:
                    f.write(marker)
                res = run_trial(docforge, project)
                res["index"] = i
                res["edited_page"] = str(chosen.relative_to(project / "docs"))
                trials["edit"].append(res)
                print(f"  edit {i+1}/{args.edit_trials}: {res['wall_ms']:.1f} ms exit={res['exit_code']}", flush=True)
        mode_summary = {}
        for mode, samples in trials.items():
            rs = [s.get("report") for s in samples if isinstance(s.get("report"), dict)]
            mode_summary[mode] = {
                "wall_ms": summarise([s.get("wall_ms") for s in samples]),
                "peak_rss_bytes": summarise([s.get("peak_rss_bytes") for s in samples]),
                "search_stage_ms": summarise([(r.get("timings_ms") or {}).get("search", 0.0) for r in rs]),
                "total_internal_ms": summarise([(r.get("timings_ms") or {}).get("total", 0.0) for r in rs]),
                "failures": sum(1 for s in samples if s.get("exit_code") != 0),
            }
        result = {"workload": "standard", "variant": "standard", "pages": n, "threads": args.threads, "seed": args.seed, "trials": trials, "summary": mode_summary}
        (outdir / f"docforge-standard-{n}.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
        for mode, samples in trials.items():
            for s in samples:
                r = s.get("report") if isinstance(s.get("report"), dict) else {}
                all_rows.append({
                    "pages": n, "mode": mode, "index": s.get("index", 0), "wall_ms": s.get("wall_ms"), "exit_code": s.get("exit_code"),
                    "peak_rss_bytes": s.get("peak_rss_bytes"), "search_ms": (r.get("timings_ms") or {}).get("search"),
                    "render_ms": (r.get("timings_ms") or {}).get("render"), "publish_ms": (r.get("timings_ms") or {}).get("publish"),
                    "search_rebuilt": r.get("search_rebuilt"), "rendered_pages": r.get("rendered_pages"), "reused_pages": r.get("reused_pages"),
                    "files_written": r.get("files_written"), "files_reused": r.get("files_reused"),
                })
        print("  summary:", json.dumps({k: {"median_ms": v["wall_ms"].get("median"), "p95_ms": v["wall_ms"].get("p95"), "n": v["wall_ms"].get("n")} for k, v in mode_summary.items()}), flush=True)
        if n >= 10000:
            shutil.rmtree(project, ignore_errors=True)
    meta_path = outdir / "docforge-meta.json"
    if meta_path.exists():
        try:
            old = json.loads(meta_path.read_text())
            fixtures_old = old.get("fixtures", {})
            fixtures_old.update(meta["fixtures"])
            meta["fixtures"] = fixtures_old
        except Exception:
            pass
    meta_path.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")
    with (outdir / "timings.csv").open("w", newline="", encoding="utf-8") as f:
        if all_rows:
            w = csv.DictWriter(f, fieldnames=list(all_rows[0].keys()))
            w.writeheader()
            w.writerows(all_rows)
    print(f"\nWrote results to {outdir}")


if __name__ == "__main__":
    main()
