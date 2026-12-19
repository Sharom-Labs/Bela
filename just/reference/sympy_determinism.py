# /// script
# requires-python = ">=3.12"
# ///
"""Nondeterminism audit of SymPy itself: same calls, different conditions.

    just sympy-determinism                          # doctests and tests, all modules
    just sympy-determinism --kinds doctest --modules core,polys
    just sympy-determinism --kinds fuzz --fuzz-corpus target/fuzz/latest.json
    just sympy-determinism --python target/sympy-master/bin/python --tag master
    just sympy-determinism --report-only

Runs SymPy's own docstring examples (outcome and output per example), test
functions (status per test) and differential-fuzzer cases (SymPy's outcome
per case) in fresh processes under conditions a user does not control
(just/reference/_sympy_determinism_child.py applies them):

- screening, every unit: ``base`` (PYTHONHASHSEED=0, caches cleared and the
  Dummy counter and random seeds reset before each test or case), ``mixA``
  (hash seed 1, Dummy counter +99, warm cache, random seed 1) and ``mixB``
  (a random hash seed, Dummy counter +999, warm cache, random seed 2);
- attribution, only units where a screening variant differed from ``base``:
  ``repeat`` (``base`` again), hash seeds 1, 2 and mixB's, Dummy counter
  +9/+99/+999, ``warm`` alone and random seed 1 alone.

Each item that differed is classified by the single factors that reproduce
the difference: hash, dummy, cache, random; ``timing`` when ``repeat``
(identical conditions) differs too; ``interaction`` when only the combined
variants differ (for fuzz chunks, usually cache history: the screening
variants keep the cache across a chunk's cases); `` (speed)`` is added
when a timeout or Hypothesis health check is involved. Results go to
``target/sympy-determinism/<tag>/`` (one JSON per unit and variant; finished
units are not rerun, so a run can be stopped and resumed) and the report to
``report.json`` and ``report.md`` there.

Load: at most ``--jobs`` children (default 2) on the command's CPU slots, and
no child starts while the 1-minute load average is above ``--max-load``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import hashlib
import json
import os
import random
import subprocess
import threading
import time
from collections import Counter

HERE = Path(__file__).resolve().parents[2] / "just"
ROOT = HERE.parent
sys.path.insert(0, str(HERE))

import slots

CHILD = HERE / "reference/_sympy_determinism_child.py"
KINDS = ("doctest", "test", "fuzz")
FUZZ_CHUNK = 100

SCREEN = {
    "base": {"seed": 0},
    "mixA": {"seed": 1, "dummy": 99, "warm": True, "rng": 1},
    "mixB": {"seed": "random", "dummy": 999, "warm": True, "rng": 2},
}
ATTRIBUTE = {
    "repeat": ({"seed": 0}, "timing"),
    "seed1": ({"seed": 1}, "hash"),
    "seed2": ({"seed": 2}, "hash"),
    "seedB": ({"seed": "mixB"}, "hash"),
    "dummy9": ({"seed": 0, "dummy": 9}, "dummy"),
    "dummy99": ({"seed": 0, "dummy": 99}, "dummy"),
    "dummy999": ({"seed": 0, "dummy": 999}, "dummy"),
    "warm": ({"seed": 0, "warm": True}, "cache"),
    "rng1": ({"seed": 0, "rng": 1}, "random"),
}


def project_python() -> str:
    env = dict(os.environ)
    env.pop("VIRTUAL_ENV", None)
    out = subprocess.run(
        ["uv", "run", "--no-sync", "python", "-c", "import sys; print(sys.executable)"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    )
    return out.stdout.strip()


def wait_for_load(max_load: float) -> None:
    """Sleep while the machine's 1-minute load average is above ``max_load``
    (no load average on Windows: never waits there)."""
    if not hasattr(os, "getloadavg"):
        return
    while os.getloadavg()[0] > max_load:
        time.sleep(15)


def safe(unit: str) -> str:
    return unit.replace("/", "__").replace("\\", "__")


class Runner:
    def __init__(self, args, python: str, out: Path):
        self.args, self.python, self.out = args, python, out
        self.lock = threading.Lock()
        self.done = 0
        meta = out / "meta.json"
        self.meta = (
            json.loads(meta.read_text(encoding="utf-8")) if meta.exists() else {}
        )
        if "mixB_seed" not in self.meta:
            self.meta["mixB_seed"] = random.randrange(3, 2**32 - 1)
        meta.write_text(json.dumps(self.meta, indent=1), encoding="utf-8", newline="\n")

    def path(self, kind: str, variant: str, unit: str) -> Path:
        return self.out / kind / variant / (safe(unit) + ".json")

    def hashseed(self, seed) -> str:
        if seed in ("random", "mixB"):
            return str(self.meta["mixB_seed"])
        return str(seed)

    def run_one(self, kind: str, variant: str, spec: dict, unit: str) -> None:
        dest = self.path(kind, variant, unit)
        if dest.exists():
            return
        dest.parent.mkdir(parents=True, exist_ok=True)
        env = slots.limit_threads(dict(os.environ))
        env.pop("VIRTUAL_ENV", None)
        env["PYTHONHASHSEED"] = self.hashseed(spec["seed"])
        env["PYTHONUNBUFFERED"] = "1"
        env["MPLBACKEND"] = "Agg"  # plotting examples must not open windows
        child_variant = {k: v for k, v in spec.items() if k != "seed"}
        tmp = dest.with_suffix(".tmp")
        cmd = [
            self.python,
            str(CHILD),
            "--kind",
            kind,
            "--unit",
            unit,
            "--variant",
            json.dumps(child_variant),
            "--timeout",
            str(self.args.timeout),
            "--out",
            str(tmp),
        ]
        wait_for_load(self.args.max_load)
        started = time.perf_counter()
        try:
            proc = subprocess.run(
                cmd,
                check=False,
                env=env,
                cwd=ROOT,
                capture_output=True,
                text=True,
                timeout=self.args.unit_timeout,
                encoding="utf-8",
            )
            if tmp.exists():
                rec = json.loads(tmp.read_text(encoding="utf-8"))
                tmp.unlink()
            else:
                tail = (proc.stderr or "").strip().splitlines()[-3:]
                rec = {"results": {"<unit>": f"crash {proc.returncode}: {tail}"}}
        except subprocess.TimeoutExpired:
            rec = {"results": {"<unit>": "timeout"}}
        rec["wall"] = round(time.perf_counter() - started, 2)
        dest.write_text(json.dumps(rec), encoding="utf-8")
        with self.lock:
            self.done += 1
            print(
                f"[{self.done}] {kind} {variant} {unit} {rec['wall']}s",
                flush=True,
            )

    def run_all(self, jobs: list) -> None:
        """Run ``(kind, variant, spec, unit)`` jobs on the allotted workers."""
        jobs = [j for j in jobs if not self.path(j[0], j[1], j[3]).exists()]
        if not jobs:
            return
        with slots.allot(min(self.args.jobs, len(jobs)), "just sympy-determinism") as k:
            it = iter(jobs)
            lock = threading.Lock()

            def work():
                while True:
                    with lock:
                        job = next(it, None)
                    if job is None:
                        return
                    self.run_one(*job)

            threads = [threading.Thread(target=work) for _ in range(max(1, k))]
            for t in threads:
                t.start()
            for t in threads:
                t.join()

    def results(self, kind: str, variant: str, unit: str) -> dict | None:
        p = self.path(kind, variant, unit)
        if not p.exists():
            return None
        return json.loads(p.read_text(encoding="utf-8"))["results"]


def list_units(args, python: str) -> dict[str, list[str]]:
    mods = [
        m.strip().replace(".", "/")
        for m in (args.modules or "").split(",")
        if m.strip()
    ]

    def wanted(rel: str) -> bool:
        return not mods or any(rel == m or rel.startswith(m + "/") for m in mods)

    units: dict[str, list[str]] = {}
    kinds = args.kinds.split(",")
    if "test" in kinds or "doctest" in kinds:
        root = Path(
            subprocess.run(
                [
                    python,
                    "-c",
                    "import sympy, os; print(os.path.dirname(sympy.__file__))",
                ],
                capture_output=True,
                text=True,
                check=True,
                encoding="utf-8",
            ).stdout.strip()
        )
    if "test" in kinds:
        units["test"] = sorted(
            p.relative_to(root).as_posix()
            for p in root.rglob("test_*.py")
            if p.parent.name == "tests" and wanted(p.relative_to(root).as_posix())
        )
    if "doctest" in kinds:
        out = subprocess.run(
            [python, str(HERE / "reference/_sympy_doctest_child.py"), "--list"],
            capture_output=True,
            text=True,
            check=True,
            cwd=ROOT,
            encoding="utf-8",
        ).stdout
        names = [
            json.loads(ln)["module"] for ln in out.splitlines() if ln.startswith("{")
        ]
        units["doctest"] = [n for n in names if wanted("/".join(n.split(".")[1:]))]
    if "fuzz" in kinds:
        units["fuzz"] = fuzz_chunks(args)
    return units


def fuzz_chunks(args) -> list[str]:
    """The distinct cases of the given fuzzer results/findings files, in
    chunk files of FUZZ_CHUNK cases (stable across runs)."""
    cases = {}
    for corpus in args.fuzz_corpus or []:
        for p in (
            sorted(Path(corpus).glob("**/*"))
            if Path(corpus).is_dir()
            else [Path(corpus)]
        ):
            if p.suffix == ".jsonl":
                for ln in p.read_text(encoding="utf-8").splitlines():
                    if ln.strip():
                        try:
                            c = json.loads(ln).get("case")
                        except ValueError:
                            continue
                        if isinstance(c, dict) and "desc" in c:
                            add_case(cases, c)
            elif p.suffix == ".json" and p.name.startswith(
                ("fuzz-", "latest", "campaign")
            ):
                try:
                    data = json.loads(p.read_text(encoding="utf-8"))
                except ValueError:
                    continue
                for f in data.get("findings", []) if isinstance(data, dict) else []:
                    if isinstance(f.get("minimal"), dict):
                        add_case(cases, f["minimal"])
    keys = sorted(cases)
    d = Path(args.out) / "fuzz-cases"
    d.mkdir(parents=True, exist_ok=True)
    chunks = []
    for i in range(0, len(keys), FUZZ_CHUNK):
        p = d / f"chunk-{i // FUZZ_CHUNK:05d}.jsonl"
        if not p.exists():
            p.write_text(
                "".join(
                    json.dumps({"id": k, "case": cases[k]}) + "\n"
                    for k in keys[i : i + FUZZ_CHUNK]
                ),
                encoding="utf-8",
            )
        chunks.append(str(p))
    chunks = chunks[:: args.fuzz_every]
    print(f"fuzz: {len(keys)} distinct cases; running {len(chunks)} chunks", flush=True)
    return chunks


def add_case(cases: dict, c: dict) -> None:
    c = {k: c.get(k) for k in ("desc", "kind", "op", "arg")}
    key = hashlib.sha1(json.dumps(c, sort_keys=True).encode()).hexdigest()[:16]
    cases[key] = c


def canon(v) -> str:
    return json.dumps(v, sort_keys=True) if not isinstance(v, str) else v


def is_timing(*outcomes) -> bool:
    """Whether a timeout or a Hypothesis timing check is among the outcomes."""
    text = " ".join(canon(o) for o in outcomes if o is not None).lower()
    return any(
        s in text
        for s in (
            "timeout",
            "failedhealthcheck",
            "unsatisfiable",
            "deadlineexceeded",
            "flaky",
        )
    )


def differing(runner, kind, unit, variants) -> dict[str, dict[str, str]]:
    """``{key: {variant: outcome}}`` for keys whose outcome under some
    variant differs from ``base``."""
    base = runner.results(kind, "base", unit)
    if base is None:
        return {}
    out = {}
    for v in variants:
        r = runner.results(kind, v, unit)
        if r is None:
            continue
        for key in set(base) | set(r):
            if canon(base.get(key)) != canon(r.get(key)):
                out.setdefault(key, {"base": base.get(key)})[v] = r.get(key)
    return out


def attr_unit(runner, kind, unit, create=False) -> str | None:
    """The unit the attribution variants run: the unit itself, except for a
    fuzz chunk, where only its differing cases are rerun (a ``.diff.jsonl``
    file next to the chunk)."""
    if kind != "fuzz":
        return unit
    p = Path(unit).with_suffix(".diff.jsonl")
    if not p.exists():
        if not create:
            return None
        keys = differing(runner, kind, unit, list(SCREEN)[1:])
        lines = [
            ln
            for ln in Path(unit).read_text(encoding="utf-8").splitlines()
            if json.loads(ln)["id"] in keys
        ]
        p.write_text("".join(ln + "\n" for ln in lines), encoding="utf-8")
    return str(p)


def classify(runner, kind, unit, key) -> tuple[str, dict]:
    base = runner.results(kind, "base", unit) or {}
    b = canon(base.get(key))
    outcomes = {"base": base.get(key)}
    causes = set()
    attr = attr_unit(runner, kind, unit)
    for v in list(SCREEN)[1:] + list(ATTRIBUTE):
        r = (
            runner.results(kind, v, unit if v in SCREEN else attr)
            if attr or v in SCREEN
            else None
        )
        if r is None:
            continue
        outcomes[v] = r.get(key)
        if v in ATTRIBUTE and canon(r.get(key)) != b:
            causes.add(ATTRIBUTE[v][1])
    if "timing" in causes:
        return "timing", outcomes  # repeat (identical conditions) differs
    if not causes:
        cause = "interaction"
    else:
        cause = "+".join(sorted(causes))
    if is_timing(*outcomes.values()):
        # A factor changes how long it takes, and a timeout is involved:
        # e.g. random evaluation points making a computation slow.
        cause += " (speed)"
    return cause, outcomes


def report(runner, units: dict[str, list[str]]) -> dict:
    rep = {"meta": runner.meta, "kinds": {}}
    md = ["# SymPy determinism audit\n"]
    for kind, us in units.items():
        items = []
        compared = 0
        for unit in us:
            base = runner.results(kind, "base", unit)
            if base is None:
                continue
            compared += len(base)
            for key in differing(runner, kind, unit, list(SCREEN)[1:]):
                cause, outcomes = classify(runner, kind, unit, key)
                items.append(
                    {"unit": unit, "key": key, "cause": cause, "outcomes": outcomes}
                )
        counts = Counter(i["cause"] for i in items)
        rep["kinds"][kind] = {
            "units": len(us),
            "items_compared": compared,
            "differing": len(items),
            "by_cause": dict(counts),
            "items": items,
        }
        md.append(f"## {kind}: {len(items)} of {compared} items differ\n")
        md.append("| cause | items |\n|---|---|")
        md += [f"| {c} | {n} |" for c, n in counts.most_common()]
        md.append("")
        md.append(
            "| unit | item | cause | variants differing from base |\n|---|---|---|---|"
        )
        for i in items:
            b = canon(i["outcomes"]["base"])
            vs = [v for v, o in i["outcomes"].items() if v != "base" and canon(o) != b]
            md.append(
                f"| {i['unit']} | {i['key'][:80]} | {i['cause']} | {', '.join(vs)} |"
            )
        md.append("")
    (runner.out / "report.json").write_text(json.dumps(rep, indent=1), encoding="utf-8")
    (runner.out / "report.md").write_text("\n".join(md), encoding="utf-8")
    return rep


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument(
        "--kinds", default="doctest,test", help=f"comma-separated: {','.join(KINDS)}"
    )
    ap.add_argument(
        "--modules", help="comma-separated SymPy subpackages, e.g. core,polys"
    )
    ap.add_argument(
        "--fuzz-corpus",
        action="append",
        help="fuzzer results/findings file or directory",
    )
    ap.add_argument(
        "--fuzz-every", type=int, default=1, help="run every Nth chunk of fuzz cases"
    )
    ap.add_argument(
        "--python", help="interpreter with the SymPy to audit (default: the project's)"
    )
    ap.add_argument("--tag", default="sympy", help="results subdirectory name")
    ap.add_argument(
        "--out",
        type=Path,
        help="results directory (default target/sympy-determinism/<tag>)",
    )
    ap.add_argument(
        "--jobs", type=int, default=2, help="concurrent children (default 2)"
    )
    ap.add_argument(
        "--max-load",
        type=float,
        default=14,
        help="wait while the load average is above this",
    )
    ap.add_argument(
        "--timeout", type=int, default=60, help="seconds per test, example or case"
    )
    ap.add_argument(
        "--unit-timeout", type=int, default=3600, help="seconds per unit child"
    )
    ap.add_argument(
        "--screen",
        default=",".join(SCREEN),
        help="screening variants (base is always run; default: all)",
    )
    ap.add_argument("--stage", choices=("screen", "attribute", "both"), default="both")
    ap.add_argument("--report-only", action="store_true")
    args = ap.parse_args(argv)
    screen = {"base": SCREEN["base"]}
    screen.update({v: SCREEN[v] for v in args.screen.split(",") if v in SCREEN})
    args.out = args.out or ROOT / "target" / "sympy-determinism" / args.tag
    args.out.mkdir(parents=True, exist_ok=True)
    python = args.python or project_python()
    runner = Runner(args, python, args.out)
    units = list_units(args, python)
    started = time.perf_counter()
    if not args.report_only:
        if args.stage in ("screen", "both"):
            # Unit-major order: a unit's screening variants finish together.
            runner.run_all(
                [
                    (k, v, s, u)
                    for k, us in units.items()
                    for u in us
                    for v, s in screen.items()
                ]
            )
        if args.stage in ("attribute", "both"):
            jobs = []
            for k, us in units.items():
                for u in us:
                    if differing(runner, k, u, list(screen)[1:]):
                        a = attr_unit(runner, k, u, create=True)
                        jobs += [(k, v, s, a) for v, (s, _) in ATTRIBUTE.items()]
            runner.run_all(jobs)
    rep = report(runner, units)
    for kind, r in rep["kinds"].items():
        print(
            f"{kind}: {r['units']} units, {r['items_compared']} items, "
            f"{r['differing']} differ {r['by_cause']}"
        )
    print(f"report: {args.out / 'report.md'} ({time.perf_counter() - started:.0f}s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
