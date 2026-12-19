"""Permissive CAS regression corpora as bela correctness checks.

    just cas-corpora fetch                               # fetch the corpora (cache)
    just cas-corpora convert                             # corpora -> problems.jsonl
    just cas-corpora run [--corpus fricas] [--kind integrate] [--limit N]
    just cas-corpora report                              # counts + wrong cases

Problems come from FriCAS, Reduce and Fungrim (converters
``_corpora_{fricas,reduce,fungrim}.py``). ``run`` sends each problem through
bela and SymPy in ONE worker process (under ``taskpolicy -b`` on macOS,
``nice`` elsewhere), with a hard timeout per request (the worker is killed
by PID and restarted), and judges every answer mathematically: integrals by
differentiation, limits/definite integrals against the expected value or
quadrature, identities at points satisfying their conditions. The Arb
referee certifies wrong answers when ``just/_referee*.py`` and python-flint
are importable (``BELA_REFEREE_DIR`` may point at them). Results append to
``<cache>/runs/results.jsonl`` and a rerun skips problems already done.
Details: docs/notes/corpora-2026-11-17.md.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import json
import os
import queue
import shutil
import subprocess
import threading
import time
from collections import Counter, defaultdict

HERE = Path(__file__).resolve().parents[2] / "just"
sys.path.insert(0, str(HERE))

from just.corpora._corpora_problem import dedupe, read_jsonl, write_jsonl

ENGINES = ("sympy_bela", "sympy")
STARTUP_TIMEOUT = 300.0  # importing the engines on a loaded machine
OUTCOMES = ("correct", "wrong", "unevaluated", "timeout", "error", "unknown")


def cache_dir() -> Path:
    env = os.environ.get("BELA_CORPORA_CACHE")
    return Path(env) if env else Path.home() / ".cache" / "bela" / "corpora"


# ------------------------------------------------------------------ convert


def convert(root: Path) -> tuple[list[dict], dict]:
    from just.corpora import _corpora_fricas, _corpora_fungrim, _corpora_reduce

    problems, stats = [], {}
    for name, mod in (
        ("fricas", _corpora_fricas),
        ("reduce", _corpora_reduce),
        ("fungrim", _corpora_fungrim),
    ):
        src = root / name
        if not src.exists():
            print(
                f"{name}: not fetched (uv run just/corpora/corpora_fetch.py)",
                file=sys.stderr,
            )
            continue
        ps, st = mod.convert(src)
        ps = dedupe(ps)
        kinds = Counter(p["kind"] for p in ps)
        stats[name] = {
            "files": st["files"],
            "tests_seen": st["tests_seen"],
            "converted": st["converted"],
            "problems": len(ps),
            "kinds": dict(kinds),
            "skip_reasons": Counter(s[-1] for s in st["skipped"]).most_common(15),
        }
        problems += ps
    return problems, stats


# ---------------------------------------------------------------------- run


class Worker:
    """The single worker process, killed and restarted on a timeout."""

    def __init__(self, env):
        self.env = env
        self.proc = None
        self.q: queue.Queue = queue.Queue()

    def start(self):
        cmd = [sys.executable, "-u", str(HERE / "corpora/_corpora_worker.py")]
        if sys.platform == "darwin" and shutil.which("taskpolicy"):
            cmd = ["taskpolicy", "-b", *cmd]
        elif os.name == "posix" and shutil.which("nice"):
            cmd = ["nice", "-n", "15", *cmd]
        self.proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            env=self.env,
            encoding="utf-8",
        )
        self.q = queue.Queue()
        threading.Thread(
            target=self._read, args=(self.proc, self.q), daemon=True
        ).start()
        try:
            line = self.q.get(timeout=STARTUP_TIMEOUT)
        except queue.Empty:
            line = None
        if not line or not json.loads(line).get("ready"):
            self.kill()
            raise RuntimeError("corpus worker failed to start")

    @staticmethod
    def _read(proc, q):
        for line in proc.stdout:
            q.put(line)
        q.put(None)

    def request(self, req: dict, timeout: float) -> dict:
        if self.proc is None or self.proc.poll() is not None:
            self.start()
        try:
            self.proc.stdin.write(json.dumps(req) + "\n")
            self.proc.stdin.flush()
            line = self.q.get(timeout=timeout)
        except queue.Empty:
            self.kill()
            return {"status": "timeout", "verdict": "timeout"}
        except (BrokenPipeError, OSError):
            self.kill()
            return {"status": "error", "verdict": "error", "error": "worker died"}
        if line is None:
            self.kill()
            return {"status": "error", "verdict": "error", "error": "worker crashed"}
        return json.loads(line)

    def kill(self):
        if self.proc is not None and self.proc.poll() is None:
            self.proc.kill()
            try:
                self.proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
        self.proc = None


def interleave(problems):
    """Round-robin over (corpus, kind) groups, so a partial run samples
    every group."""
    groups = defaultdict(list)
    for p in problems:
        groups[(p["corpus"], p["kind"])].append(p)
    out, queues = [], [list(g) for _, g in sorted(groups.items())]
    while any(queues):
        for q in queues:
            if q:
                out.append(q.pop(0))
    return out


def run(problems, out: Path, *, timeout, judge_timeout, engines, log=True):
    have = merged(read_jsonl(out)) if out.exists() else {}
    todo = [p for p in problems if not all(e in have.get(p["id"], {}) for e in engines)]
    done = len(problems) - len(todo)
    print(f"{len(todo)} problems to run ({done} already in {out})")
    env = dict(os.environ)
    env.setdefault("PYTHONUTF8", "1")
    env["BELA_CORPORA_ENGINES"] = ",".join(engines)
    w = Worker(env)
    out.parent.mkdir(parents=True, exist_ok=True)
    t_start = time.time()
    try:
        with out.open("a") as f:
            for i, p in enumerate(todo, 1):
                rec = {"id": p["id"], "corpus": p["corpus"], "kind": p["kind"]}
                for eng in engines:
                    if eng in have.get(p["id"], {}):
                        continue
                    res = w.request({"op": "run", "engine": eng, "problem": p}, timeout)
                    if res["status"] == "timeout":
                        verdict = {"verdict": "timeout", "note": f">{timeout}s"}
                    elif res["status"] == "error":
                        verdict = {"verdict": "error", "note": res.get("error", "")}
                    else:
                        verdict = w.request(
                            {"op": "judge", "problem": p, "result": res}, judge_timeout
                        )
                        if verdict.get("verdict") == "timeout":
                            verdict = {"verdict": "unknown", "note": "judge timeout"}
                    res.pop("values", None)
                    res.pop("lhs", None)
                    res.pop("rhs", None)
                    rec[eng] = {**res, **verdict}
                f.write(json.dumps(rec) + "\n")
                f.flush()
                if log:
                    vs = " ".join(
                        f"{e}={rec[e]['verdict']}" for e in engines if e in rec
                    )
                    el = time.time() - t_start
                    print(f"[{i}/{len(todo)} {el:.0f}s] {p['id']} {vs}", flush=True)
    finally:
        w.kill()


# ------------------------------------------------------------------- report


def merged(records: list[dict]) -> dict[str, dict]:
    """Records by id, later lines adding (or replacing) engines' results:
    each engine may be run separately into the same file."""
    out: dict[str, dict] = {}
    for r in records:
        out.setdefault(r["id"], {}).update(r)
    return out


def report(results: list[dict], problems: dict[str, dict], engines=ENGINES) -> str:
    lines = []
    table = defaultdict(Counter)
    for r in results:
        for e in engines:
            if e in r:
                table[(r["corpus"], e)][r[e]["verdict"]] += 1
    lines.append("| corpus | engine | " + " | ".join(OUTCOMES) + " | total |")
    lines.append("|---" * (len(OUTCOMES) + 3) + "|")
    for (corpus, e), c in sorted(table.items()):
        cells = " | ".join(str(c.get(o, 0)) for o in OUTCOMES)
        lines.append(f"| {corpus} | {e} | {cells} | {sum(c.values())} |")
    groups = {
        "bela wrong, SymPy right": lambda a, b: a == "wrong" and b == "correct",
        "bela wrong, SymPy not right": lambda a, b: a == "wrong" and b not in ("correct", "wrong"),
        "Both wrong": lambda a, b: a == "wrong" and b == "wrong",
        "SymPy wrong, bela right": lambda a, b: b == "wrong" and a == "correct",
        "bela timeout/error, SymPy right": lambda a, b: a in ("timeout", "error") and b == "correct",
    }  # fmt: skip
    for title, pred in groups.items():
        rows = [r for r in results if "sympy_bela" in r and "sympy" in r
                and pred(r["sympy_bela"]["verdict"], r["sympy"]["verdict"])]  # fmt: skip
        lines.append(f"\n### {title} ({len(rows)})\n")
        for r in rows:
            p = problems.get(r["id"], {})
            s = r["sympy_bela"]
            cert = (
                " (certified)"
                if s.get("certified") or r["sympy"].get("certified")
                else ""
            )
            lines.append(
                f"- `{r['id']}` [{r['kind']}]{cert}: `{p.get('raw', '')[:160]}`"
            )
            lines.append(
                f"  - bela: `{s.get('str', s.get('note', ''))[:160]}` — {s.get('note', '')[:160]}"
            )
            y = r["sympy"]
            lines.append(
                f"  - SymPy: `{y.get('str', y.get('note', ''))[:160]}` — {y.get('note', '')[:120]}"
            )
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("fetch", help="fetch the corpora (just/corpora/corpora_fetch.py)")
    sub.add_parser("convert")
    r = sub.add_parser("run")
    r.add_argument("--corpus", action="append")
    r.add_argument("--kind", action="append")
    r.add_argument("--id", action="append", help="problem id (repeatable)")
    r.add_argument("--limit", type=int)
    r.add_argument("--offset", type=int, default=0)
    r.add_argument("--timeout", type=float, default=30.0)
    r.add_argument("--judge-timeout", type=float, default=60.0)
    r.add_argument("--engines", default=",".join(ENGINES))
    r.add_argument("--out", type=Path)
    r.add_argument(
        "--in-order",
        action="store_true",
        help="file order (default: round-robin over corpus and kind)",
    )
    rp = sub.add_parser("report")
    rp.add_argument("--out", type=Path)
    args = ap.parse_args(argv)
    root = cache_dir()
    pfile = root / "problems.jsonl"
    if args.cmd == "fetch":
        from just.corpora import corpora_fetch

        sys.argv = [sys.argv[0]]
        corpora_fetch.main()
        return
    if args.cmd == "convert":
        problems, stats = convert(root)
        write_jsonl(pfile, problems)
        (root / "problems-stats.json").write_text(
            json.dumps(stats, indent=1), encoding="utf-8", newline="\n"
        )
        for name, st in stats.items():
            print(f"{name}: {st['problems']} problems from {st['tests_seen']} tests "
                  f"in {st['files']} files; {st['kinds']}")  # fmt: skip
        print(f"-> {pfile}")
        return
    problems = read_jsonl(pfile)
    out = getattr(args, "out", None) or root / "runs" / "results.jsonl"
    if args.cmd == "run":
        sel = problems
        if args.corpus:
            sel = [p for p in sel if p["corpus"] in args.corpus]
        if args.kind:
            sel = [p for p in sel if p["kind"] in args.kind]
        if args.id:
            sel = [p for p in sel if p["id"] in args.id]
        if not args.in_order:
            sel = interleave(sel)
        sel = sel[args.offset :]
        if args.limit:
            sel = sel[: args.limit]
        run(sel, out, timeout=args.timeout, judge_timeout=args.judge_timeout,
            engines=args.engines.split(","))  # fmt: skip
        return
    results = list(merged(read_jsonl(out)).values())
    print(report(results, {p["id"]: p for p in problems}))


if __name__ == "__main__":
    main()
