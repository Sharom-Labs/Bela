# /// script
# requires-python = ">=3.12"
# ///
"""Catalogue the slowest real SymPy code and screen it on SymPy and bela.

    just slow-review tests            # SymPy's own slow tests (both engines)
    just slow-review fast-tests --engine sympy_bela --ids-file FILE  # batched fast tests
    just slow-review bench            # the sympy_benchmarks suite
    just slow-review posts            # Stack Overflow posts reporting slowness
    just slow-review merge            # candidates.jsonl and summary.json
    just slow-review profile ID...    # cProfile the SymPy side of items
    just slow-review remeasure --engine sympy_bela --name N ID...  # one engine again

Everything is written under target/slow-review/. Screening runs each item
once per engine in a fresh process of the real-world environment
(run `just realworld env` to build the current checkout alongside SymPy
1.14.0 and python-flint), niced, with a wall-clock limit. Runs pause while
a merge gate runs. Only CAS work is
counted: engine imports and test-module loading happen before the timer.
Retired instructions are the primary metric; wall time is secondary.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import _pool  # noqa: E402
import _scan  # noqa: E402

OUT = ROOT / "target/slow-review"
SITE = ROOT / "target/realworld/env/lib/python3.14/site-packages"
TIMES = ROOT.parent.parent.parent / "target/sympy_times.json"


def sympy_times_path(arg):
    if arg:
        return Path(arg)
    for candidate in (ROOT / "target/sympy_times.json", TIMES):
        if candidate.exists():
            return candidate
    return None


def cmd_tests(args):
    base = SITE / "sympy"
    marked = _scan.scan(base)
    keys = {(r["file"], r["test"]) for r in marked}
    times = sympy_times_path(args.times)
    ordinary = _scan.slowest_ordinary(times, args.min_seconds, keys) if times else []
    targets = marked + ordinary
    for row in targets:
        row["id"] = f"sympy-test:{row['file']}::{row['test']}"
    (OUT / "tests").mkdir(parents=True, exist_ok=True)
    with (OUT / "tests/targets.jsonl").open("w", encoding="utf-8") as stream:
        for row in targets:
            stream.write(json.dumps(row) + "\n")
    print(f"{len(marked)} marked slow, {len(ordinary)} slowest ordinary", file=sys.stderr)
    worker = HERE / "_test_worker.py"
    jobs = []
    for index, row in enumerate(targets):
        engines = ("sympy", "sympy_bela") if index % 2 == 0 else ("sympy_bela", "sympy")
        for engine in engines:
            def build(out, engine=engine, row=row):
                return [str(_pool.ENV_PYTHON), "-B", "-W", "ignore", str(worker),
                        engine, row["file"], row["test"], str(out)]
            jobs.append((row["id"], engine, build))
    if args.limit:
        jobs = jobs[: args.limit * 2]
    _pool.screen(jobs, OUT / "tests/runs.jsonl", workers=args.jobs,
                 timeout=args.timeout, niceness=args.nice)


def cmd_bench(args):
    repo = Path(args.repo)
    worker = HERE / "_bench_worker.py"
    listing = OUT / "bench/cases.json"
    listing.parent.mkdir(parents=True, exist_ok=True)
    import subprocess

    subprocess.run([str(_pool.ENV_PYTHON), "-B", "-W", "ignore", str(worker), "sympy",
                    str(repo), "list", str(listing)], check=True)
    cases = json.loads(listing.read_text(encoding="utf-8"))["cases"]
    jobs = []
    for index, row in enumerate(cases):
        ident = f"sympy-bench:{row['case']}"
        engines = ("sympy", "sympy_bela") if index % 2 == 0 else ("sympy_bela", "sympy")
        for engine in engines:
            def build(out, engine=engine, case=row["case"]):
                return [str(_pool.ENV_PYTHON), "-B", "-W", "ignore", str(worker),
                        engine, str(repo), "run", case, str(out)]
            jobs.append((ident, engine, build))
    if args.limit:
        jobs = jobs[: args.limit * 2]
    _pool.screen(jobs, OUT / "bench/runs.jsonl", workers=args.jobs,
                 timeout=args.timeout, niceness=args.nice)


RUBI_WHOLE = ("Bondarenko", "Bronstein", "Charlwood", "Hebisch", "Jeffrey", "Welz", "Wester")
RUBI_SAMPLED = ("Apostol", "Moses", "Stewart", "Timofeev")


def rubi_problems(directory: Path, sample: int):
    """Whole small 'independent' suites plus a seeded sample of the large ones
    (Hearn is skipped: it is the REDUCE set already in the corpus)."""
    import random

    def lines(suite):
        path = directory / f"{suite}.m"
        return [l for l in path.read_text(encoding="utf-8").splitlines() if l.startswith("List[")]

    chosen = []
    for suite in RUBI_WHOLE:
        chosen += [(suite, i, l) for i, l in enumerate(lines(suite))]
    pool = [(s, i, l) for s in RUBI_SAMPLED for i, l in enumerate(lines(s))]
    chosen += random.Random("slow-review-rubi").sample(pool, min(sample, len(pool)))
    return chosen


def cmd_rubi(args):
    worker = HERE / "_rubi_worker.py"
    problems = rubi_problems(Path(args.dir), args.sample)
    (OUT / "rubi").mkdir(parents=True, exist_ok=True)
    with (OUT / "rubi/targets.jsonl").open("w", encoding="utf-8") as stream:
        for suite, index, line in problems:
            stream.write(json.dumps({"id": f"rubi:{suite}:{index}", "line": line}) + "\n")
    jobs = []
    for n, (suite, index, line) in enumerate(problems):
        ident = f"rubi:{suite}:{index}"
        engines = ("sympy", "sympy_bela") if n % 2 == 0 else ("sympy_bela", "sympy")
        for engine in engines:
            def build(out, engine=engine, line=line):
                return [str(_pool.ENV_PYTHON), "-B", "-W", "ignore", str(worker),
                        engine, line, str(out)]
            jobs.append((ident, engine, build))
    if args.limit:
        jobs = jobs[: args.limit * 2]
    _pool.screen(jobs, OUT / "rubi/runs.jsonl", workers=args.jobs,
                 timeout=args.timeout, niceness=args.nice)


def cmd_problems(args):
    """FriCAS and REDUCE problem-set items (permissive, trusted code)."""
    worker = HERE / "_cells_worker.py"
    items_dir = OUT / "problems/items"
    items_dir.mkdir(parents=True, exist_ok=True)
    import random

    done = {k[0] for k in _pool.done_keys(OUT / "problems/runs.jsonl")}
    jobs, n = [], 0
    for source in args.sources.split(","):
        path = ROOT / f"target/realworld/corpus/{source}.jsonl"
        items = [json.loads(line) for line in path.open(encoding="utf-8")]
        if args.sample:
            keep = set(random.Random(f"slow-review-{source}").sample(
                range(len(items)), min(args.sample, len(items))))
            items = [it for i, it in enumerate(items) if i in keep or it["id"] in done]
        for item in items:
            safe = item["id"].replace("/", "_").replace(":", "_")
            item_path = items_dir / f"{safe}.json"
            item_path.write_text(json.dumps(item), encoding="utf-8")
            engines = ("sympy", "sympy_bela") if n % 2 == 0 else ("sympy_bela", "sympy")
            n += 1
            for engine in engines:
                def build(out, engine=engine, item_path=item_path):
                    return [str(_pool.ENV_PYTHON), "-B", "-W", "ignore", str(worker),
                            engine, str(item_path), str(out)]
                jobs.append((item["id"], engine, build))
    if args.limit:
        jobs = jobs[: args.limit * 2]
    _pool.screen(jobs, OUT / "problems/runs.jsonl", workers=args.jobs,
                 timeout=args.timeout, niceness=args.nice)


def cmd_posts(args):
    """Select slowness posts, add the earlier heavy items, screen them in
    chunks with the real-world runner (sandboxed), pausing between chunks
    while a merge gate runs."""
    import subprocess
    import _posts

    corpus = ROOT / "target/realworld/corpus/stackoverflow.jsonl"
    ids = {json.loads(line)["id"] for line in corpus.open(encoding="utf-8")}
    rows = _posts.select(Path(args.questions), ids)
    (OUT / "posts").mkdir(parents=True, exist_ok=True)
    with (OUT / "posts/selected.jsonl").open("w", encoding="utf-8") as stream:
        for row in rows:
            stream.write(json.dumps(row) + "\n")
    items = [r["id"] for r in rows]
    for extra in args.heavy:
        for line in Path(extra).read_text(encoding="utf-8").splitlines():
            if line.strip() and line.strip() not in items:
                items.append(line.strip())
    print(f"{len(rows)} slowness posts, {len(items)} items with heavy ones", file=sys.stderr)
    if args.select_only:
        return
    done = set()
    for directory in OUT.glob("realworld*"):
        path = directory / "classes.jsonl"
        if path.exists():
            done |= {json.loads(l)["id"] for l in path.read_text("utf-8").splitlines() if l}
    items = [i for i in items if i not in done][args.part :: args.parts]
    out = OUT / f"realworld-{args.part}"
    first = not (out / "classes.jsonl").exists()
    for start in range(0, len(items), args.chunk):
        _pool.wait_for_quiet(lambda m: print(m, file=sys.stderr, flush=True))
        import time

        # The runner is one more review process: start it only with room
        # under the machine-wide cap (the pools leave it one slot).
        while _pool.running_workers() >= _pool.CAP:
            time.sleep(5)
        chunk = OUT / f"posts/chunk-{args.part}.txt"
        chunk.write_text("\n".join(items[start : start + args.chunk]) + "\n", encoding="utf-8")
        argv = ["uv", "run", str(ROOT / "just/realworld/realworld.py"), "run", "--mode", "screen",
                "--items", str(chunk), "--output", str(out), "--timeout", str(args.timeout),
                "--contended-ok"]
        if not first:
            argv.append("--resume")
        first = False
        prefix = ["nice", "-n", str(args.nice)] if args.nice and sys.platform != "win32" else []
        subprocess.run(prefix + argv, check=True)


def review_ids(top):
    """Top items by SymPy cost plus every item where bela is slower."""
    rows = [json.loads(l) for l in (OUT / "candidates.jsonl").open(encoding="utf-8")]
    rows = [r for r in rows if not r["source"].startswith(("stackoverflow", "stack"))]
    ranked = [r for r in rows if r["agreement"] != "skipped"][:top]
    slower = [r for r in rows if r["bela_slower"]]
    seen, out = set(), []
    for r in ranked + slower:
        if r["id"] not in seen:
            seen.add(r["id"])
            out.append(r)
    return out


def cmd_paired(args):
    import _paired

    rows = [json.loads(l) for l in (OUT / "candidates.jsonl").open(encoding="utf-8")]
    rows = [r for r in rows if r.get("comparable")
            and not r["source"].startswith(("stackoverflow", "stack"))]
    top = rows[: args.top]
    rows = top + [r for r in rows if r["bela_slower"] and r not in top]
    timeouts = {r["id"]: min(240.0, max(30.0, 3 * max(r["sympy"]["seconds"] or 0,
                                                     r["sympy_bela"]["seconds"] or 0) + 20))
                for r in rows}
    ids = [r["id"] for r in rows] if not args.ids else args.ids
    print(f"paired pass over {len(ids)} items", file=sys.stderr)
    _paired.paired(ids, timeouts=timeouts, workers=args.jobs, niceness=args.nice)


def cmd_remeasure(args):
    """Screen chosen worker items again on one engine, e.g. bela on a new
    build or SymPy at a longer limit, into remeasure/NAME.jsonl (resumable)."""
    import _items

    ids = list(args.ids)
    if args.ids_file:
        ids += [l.split()[0] for l in Path(args.ids_file).read_text("utf-8").splitlines() if l.strip()]
    jobs = []
    for ident in ids:
        def build(out, ident=ident):
            return _items.argv_for(ident, args.engine, out)
        jobs.append((ident, args.engine, build))
    _pool.screen(jobs, OUT / "remeasure" / f"{args.name}.jsonl", workers=args.jobs,
                 timeout=args.timeout, niceness=args.nice)


def cmd_profile(args):
    import _profile

    ids = args.ids or [r["id"] for r in review_ids(args.top)]
    _profile.profile(ids, timeout=args.timeout, engine=args.engine)


def cmd_merge(args):
    import _merge

    _merge.main()


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--jobs", type=int, default=3)
    common.add_argument("--timeout", type=float, default=60.0)
    common.add_argument("--nice", type=int, default=10)
    common.add_argument("--limit", type=int)
    t = sub.add_parser("tests", parents=[common])
    t.add_argument("--times", help="stored SymPy per-test timing JSON")
    t.add_argument("--min-seconds", type=float, default=0.5)
    ft = sub.add_parser("fast-tests", help="batch explicitly selected fast SymPy tests by file")
    ft.add_argument("--engine", required=True, choices=("sympy", "sympy_bela"))
    ft.add_argument("--ids-file", required=True, type=Path)
    ft.add_argument("--timeout", type=float, default=5.0)
    ft.add_argument(
        "--memory-gb", type=float, default=4.0,
        help="sampled worker cap in GiB (macOS footprint or Linux RSS; default: 4)",
    )
    ft.add_argument("--output", type=Path)
    ft.set_defaults(python=_pool.ENV_PYTHON)
    b = sub.add_parser("bench", parents=[common])
    b.add_argument("--repo", default=str(OUT / "sympy_benchmarks"),
                   help="sympy_benchmarks checkout (read-only)")
    p = sub.add_parser("posts", parents=[common])
    p.add_argument("--questions", default=str(
        ROOT / "datasets/stackexchange/stackoverflow-sympy/questions.jsonl"))
    p.add_argument("--heavy", action="append", default=[],
                   help="extra item-id files (earlier heavy-items.txt / heavy-killed.txt)")
    p.add_argument("--chunk", type=int, default=10)
    p.add_argument("--select-only", action="store_true")
    p.add_argument("--part", type=int, default=0)
    p.add_argument("--parts", type=int, default=1)
    r = sub.add_parser("rubi", parents=[common])
    r.add_argument("--dir", default=str(OUT / "rubi"),
                   help="FullForm suites from just/rubi/rubi_parse.py --tests SUITE")
    r.add_argument("--sample", type=int, default=50)
    sub.add_parser("merge")
    sub.add_parser("report")
    pp = sub.add_parser("paired", parents=[common])
    pp.add_argument("--top", type=int, default=40)
    pp.add_argument("ids", nargs="*")
    pr = sub.add_parser("profile", parents=[common])
    pr.add_argument("--top", type=int, default=40)
    pr.add_argument("--engine", default="sympy")
    pr.add_argument("ids", nargs="*")
    rm = sub.add_parser("remeasure", parents=[common],
                        help="one engine on chosen worker items (not posts)")
    rm.add_argument("--engine", choices=("sympy", "sympy_bela"), required=True)
    rm.add_argument("--name", required=True, help="results go to remeasure/NAME.jsonl")
    rm.add_argument("--ids-file", help="file of item ids, one per line")
    rm.add_argument("ids", nargs="*")
    q = sub.add_parser("problems", parents=[common])
    q.add_argument("--sources", default="fricas,reduce")
    q.add_argument("--sample", type=int, help="seeded sample per source (finished items kept)")
    args = parser.parse_args()
    if args.cmd not in ("merge", "report") and not (args.cmd == "posts" and args.select_only):
        _pool._env.require_checkout(_pool.ENV_PYTHON)
    {"tests": cmd_tests, "fast-tests": lambda a: __import__("_test_batches").run(a),
     "bench": cmd_bench, "posts": cmd_posts, "rubi": cmd_rubi,
     "problems": cmd_problems, "merge": cmd_merge, "report": lambda a: __import__("_report").main(),
     "paired": cmd_paired, "profile": cmd_profile, "remeasure": cmd_remeasure}[args.cmd](args)


if __name__ == "__main__":
    main()
