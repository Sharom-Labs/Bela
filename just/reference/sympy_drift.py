# /// script
# requires-python = ">=3.12"
# ///
"""How SymPy master's behaviour differs from SymPy 1.14.0, measured.

Installs SymPy 1.14.0 and a pinned SymPy master commit into two throwaway
venvs under ``target/sympy-drift/`` (no bela needed) and runs the same
inputs under both, recording values, statuses and exception type + message:

  tests          bela's guarded SymPy tests (tests/py/sympy_suite_passing.txt):
                 1.14's test files on 1.14 (``114``) and on master (``m114``),
                 and master's own copy of each test on master (``mm``)
  master-tests   test functions master added or changed since 1.14 (AST
                 comparison of the two trees), on 1.14 (``114``) and on master
                 (``mm``): a master test that fails on 1.14 marks a fix or feature
  doctests       the guarded docstrings (tests/py/sympy_doctests_passing.txt):
                 1.14's examples replayed on both versions; master's own
                 examples on master where the docstring changed
  fuzz           the differential-fuzz findings under --fuzz-dirs (every
                 recorded case, original and minimized) plus a regenerated
                 sample of each campaign's seeds, SymPy only

    just sympy-drift                          # everything (slow; paced by load)
    just sympy-drift --parts tests --modules core,polys
    just sympy-drift --report                 # re-diff stored results only
    just sympy-drift --clean                  # delete the venvs and results

Results: ``target/sympy-drift/results/*.jsonl`` and the differences in
``target/sympy-drift/drift.json``. ``--classes FILE`` (TSV: part, id,
category, PRs, ..., note; default docs/upstream/sympy-master-drift.tsv) adds
categories to the summary; a difference no row classifies is UNCLASSIFIED.
Children are paced: at most ``--jobs`` at a time, each
started only while the 1-minute load average is under ``--load-cap``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import ast
import collections
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import threading
import time

from just.runtime.portable import kill_tree

ROOT = Path(__file__).resolve().parents[2]
CHILD = Path(__file__).resolve().parents[2] / "just/reference/_sympy_drift_child.py"
PINNED_MASTER = "33ba4758383a77c8a49a97f01ba08d7184fb59db"  # 2026-11-01
SYMPY_GIT = "https://github.com/sympy/sympy"
# Optional dependencies installed in both venvs (versions from uv.lock):
# they decide which SymPy tests run rather than skip.
EXTRAS = [
    "mpmath",
    "pytest",
    "hypothesis",
    "numpy",
    "scipy",
    "matplotlib",
    "lark",
    "matchpy",
    "ipython",
    "numexpr",
    "symengine",
]
VERSIONS = ("114", "master")
TESTS_PER_BATCH = 250

_launch = threading.Lock()


# -- environment ---------------------------------------------------------------


def run(cmd, **kw):
    print("+", " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def python_of(venv: Path) -> Path:
    win = venv / "Scripts" / "python.exe"
    return win if win.exists() else venv / "bin" / "python"


def locked_versions() -> dict[str, str]:
    text = (ROOT / "uv.lock").read_text(encoding="utf-8")
    found = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', text)
    return dict(found)


def setup(work: Path, master: str) -> dict:
    """Clone SymPy (for test-file history), make both venvs; the metadata."""
    src = work / "sympy-src"
    if not (src / ".git").exists():
        run(["git", "clone", "--quiet", "--no-checkout", SYMPY_GIT + ".git", src])
    if subprocess.run(
        ["git", "-C", src, "cat-file", "-e", master + "^{commit}"],
        capture_output=True,
        check=False,
    ).returncode:
        run(["git", "-C", src, "fetch", "--quiet", "origin", "master", "--tags"])
    pins = locked_versions()
    extras = [f"{p}=={pins[p]}" if p in pins else p for p in EXTRAS]
    specs = {"114": "sympy==1.14.0", "master": f"sympy @ git+{SYMPY_GIT}@{master}"}
    meta = {"master_sha": master}
    for v in VERSIONS:
        venv = work / f"venv-{v}"
        py = python_of(venv)
        if not py.exists():
            run(["uv", "venv", "--quiet", "--python", "3.13", venv])
            run(
                [
                    "uv",
                    "pip",
                    "install",
                    "--quiet",
                    "--python",
                    python_of(venv),
                    specs[v],
                    *extras,
                ]
            )
        info = subprocess.run(
            [
                python_of(venv),
                "-I",
                "-c",
                (
                    "import sympy, mpmath, sys, os; print(sympy.__version__); "
                    "print(os.path.dirname(sympy.__file__)); print(mpmath.__version__); "
                    "print(sys.version.split()[0])"
                ),
            ],
            capture_output=True,
            text=True,
            check=True,
            encoding="utf-8",
        ).stdout.split("\n")
        meta[v] = {
            "python": str(python_of(venv)),
            "sympy": info[0],
            "dir": info[1],
            "mpmath": info[2],
            "cpython": info[3],
        }
    meta["master_date"] = subprocess.run(
        ["git", "-C", src, "log", "-1", "--format=%cI", master],
        capture_output=True,
        text=True,
        check=True,
        encoding="utf-8",
    ).stdout.strip()
    meta["commits_ahead"] = int(
        subprocess.run(
            ["git", "-C", src, "rev-list", "--count", f"sympy-1.14.0..{master}"],
            capture_output=True,
            text=True,
            check=True,
            encoding="utf-8",
        ).stdout
    )
    (work / "meta.json").write_text(json.dumps(meta, indent=1), encoding="utf-8")
    return meta


# -- running children -----------------------------------------------------------


def wait_for_load(cap: float) -> None:
    if not hasattr(os, "getloadavg"):
        return
    waited = False
    while os.getloadavg()[0] > cap:
        if not waited:
            print(f"  load {os.getloadavg()[0]:.1f} > {cap}: waiting", flush=True)
            waited = True
        time.sleep(15)


def read_out(path: Path) -> list[dict]:
    if not path.exists():
        return []
    recs = []
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            recs.append(json.loads(line))
        except ValueError:
            pass
    return recs


def run_child(python, mode, job: dict, out: Path, item_timeout: float, cap: float):
    """Run ``mode`` over ``job`` until every item has a record, recovering
    from crashes and hangs: the item in flight is recorded as ``crash`` or
    ``hang`` and the child restarts after it."""
    ids = [
        i["id"] if isinstance(i, dict) else i
        for i in job.get("items", job.get("names"))
    ]
    job_path = out.with_suffix(".job.json")
    job_path.write_text(json.dumps(job), encoding="utf-8")
    silence = 2 * item_timeout + 60  # no output for this long: hung
    while True:
        recs = read_out(out)
        have = {r["id"] for r in recs if "id" in r}
        if all(i in have for i in ids):
            break
        with _launch:
            wait_for_load(cap)
            proc = subprocess.Popen(
                [python, "-I", CHILD, mode, job_path, out],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.PIPE,
                text=True,
                env={**os.environ, "MPLBACKEND": "Agg"},
                encoding="utf-8",
            )
            time.sleep(2)  # let the load average see this child before the next
        err = []
        threading.Thread(
            target=lambda err=err, proc=proc: err.append(proc.stderr.read()),
            daemon=True,
        ).start()
        last, size, hung = time.monotonic(), -1, False
        while proc.poll() is None:
            time.sleep(1)
            s = out.stat().st_size if out.exists() else 0
            if s != size:
                size, last = s, time.monotonic()
            elif time.monotonic() - last > silence:
                kill_tree(proc)
                proc.wait()
                hung = True
        recs = read_out(out)
        have = {r["id"] for r in recs if "id" in r}
        if all(i in have for i in ids):
            break
        started = [r["start"] for r in recs if "start" in r and r["start"] not in have]
        tail = (err[0] if err else "")[-400:]
        victim = started[-1] if started else next(i for i in ids if i not in have)
        status = "hang" if hung else f"crash rc={proc.returncode}"
        with open(out, "a", encoding="utf-8") as fh:
            rec = {"id": victim, "status": status, "out": [status], "msg": tail}
            rec["results"] = None
            fh.write(json.dumps(rec) + "\n")
        if not started and not hung:
            # Died before any item (e.g. import failure): record them all.
            with open(out, "a", encoding="utf-8") as fh:
                for i in ids:
                    if i not in have and i != victim:
                        fh.write(
                            json.dumps({"id": i, "status": status, "msg": tail}) + "\n"
                        )
    return {r["id"]: r for r in read_out(out) if "id" in r}


def pool(tasks, jobs):
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex:
        futures = [ex.submit(*t) for t in tasks]
        for n, f in enumerate(concurrent.futures.as_completed(futures), 1):
            f.result()
            if n % 20 == 0 or n == len(futures):
                print(f"  {n}/{len(futures)} batches", flush=True)


# -- inputs ----------------------------------------------------------------------


def test_module(rel: str) -> str:
    return rel.split("/tests/")[0].replace("/", ".")


def doc_module(name: str) -> str:
    parts = name.split(".")[1:]
    if parts and parts[0] == "physics" and len(parts) > 2:
        return ".".join(parts[:2])
    return parts[0] if parts else name


def selected(module: str, modules) -> bool:
    return not modules or any(
        module == m or module.startswith(m + ".") for m in modules
    )


def guarded_tests(modules) -> dict[str, list[str]]:
    by_file: dict[str, list[str]] = collections.defaultdict(list)
    for line in (
        (ROOT / "tests/py/sympy_suite_passing.txt")
        .read_text(encoding="utf-8")
        .splitlines()
    ):
        line = line.strip()
        if line and not line.startswith("#") and "::" in line:
            file, name = line.split("::", 1)
            if selected(test_module(file), modules):
                by_file[file].append(name.split("[")[0])
    return {f: list(dict.fromkeys(n)) for f, n in by_file.items()}


def test_functions(source: str) -> dict[str, str]:
    """Top-level ``test_*`` functions and a dump of each one's code."""
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return {}
    return {
        n.name: ast.dump(n, include_attributes=False)
        for n in tree.body
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))
        and n.name.startswith("test_")
    }


def changed_master_tests(work: Path, master: str, modules) -> dict[str, list[str]]:
    src = work / "sympy-src"

    def git(*a):
        return subprocess.run(
            ["git", "-C", src, *a],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=False,
        )

    files = [
        f
        for f in git("ls-tree", "-r", "--name-only", master, "sympy").stdout.split()
        if re.search(r"/tests/test_[^/]*\.py$", f)
    ]
    out = {}
    for f in files:
        rel = f.removeprefix("sympy/")
        if not selected(test_module(rel), modules):
            continue
        new = test_functions(git("show", f"{master}:{f}").stdout)
        old_src = git("show", f"sympy-1.14.0:{f}")
        old = test_functions(old_src.stdout) if old_src.returncode == 0 else {}
        names = [n for n, body in new.items() if old.get(n) != body]
        if names:
            out[rel] = names
    return out


def fuzz_corpus(dirs, sample: int, modules, keys=("case", "minimal")) -> list[dict]:
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
    from just.fuzzing._fuzz_gen import case
    from just.fuzzing._fuzz_mods_ops import MOD_OPS, module_of

    kinds = {
        "expr": "core",
        "bool": "logic",
        "set": "sets",
        "matrix": "matrices",
        "poly": "polys",
    }

    def module(c):
        return (
            module_of(c["op"])
            if c["op"] in MOD_OPS
            else kinds.get(c["kind"], c["kind"])
        )

    seen, items = set(), []

    def add(c, origin):
        c = {k: c.get(k) for k in ("desc", "kind", "op", "arg")}
        key = json.dumps(c, sort_keys=True)
        if key in seen or not selected(module(c), modules):
            return
        seen.add(key)
        cid = "f" + hashlib.sha256(key.encode()).hexdigest()[:16]
        items.append({"id": cid, "case": c, "origin": origin, "module": module(c)})

    for d in dirs:
        d = ROOT / d
        for f in sorted(d.rglob("*.jsonl")):
            for line in f.read_text(encoding="utf-8").splitlines():
                try:
                    r = json.loads(line)
                except ValueError:
                    continue
                for k in keys:
                    if isinstance(r.get(k), dict) and "desc" in r[k]:
                        add(r[k], f"{d.name}/{f.name}:{k}")
        for f in sorted(d.rglob("*.json")):
            try:
                meta = json.loads(f.read_text(encoding="utf-8"))
            except ValueError:
                continue
            if not isinstance(meta, dict) or "seeds" not in meta:
                continue
            ops = sorted(meta.get("ops") or {}) or None
            for seed in meta["seeds"]:
                for i in range(min(sample, meta.get("count_per_seed", sample))):
                    try:
                        c = case(seed, i, ops, 4)
                    except ValueError:
                        break
                    add(c, f"{d.name}/{f.name}:seed{seed}#{i}")
    return items


# -- parts -----------------------------------------------------------------------


def results_dir(work: Path) -> Path:
    d = work / "results"
    d.mkdir(parents=True, exist_ok=True)
    return d


def slug(text: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", text)


def part_tests(work, meta, args, part):
    files = (
        guarded_tests(args.modules)
        if part == "tests"
        else changed_master_tests(work, meta["master_sha"], args.modules)
    )
    merge_inputs(work / f"{part}-inputs.json", files)
    configs = (
        [("114", "114", "114"), ("m114", "master", "114"), ("mm", "master", "master")]
        if part == "tests"
        else [("114", "114", "master"), ("mm", "master", "master")]
    )
    if part == "tests":
        # The guarded tests pass on 1.14 (bela checked them against it), so
        # 1.14's copy first runs on master; then 1.14 itself only where
        # master did not plainly pass, and master's own copy only where the
        # two differ.
        def subset(ids):
            out = {f: [n for n in ns if f"{f}::{n}" in ids] for f, ns in files.items()}
            return {f: ns for f, ns in out.items() if ns}

        run_configs(work, meta, args, part, files, configs[1:2])
        m114 = load(work, f"{part}.m114.*.jsonl")
        unclear = {
            i
            for i, r in m114.items()
            if r.get("status") != "pass" or r.get("deprecations")
        }
        run_configs(work, meta, args, part, subset(unclear), configs[:1])
        diffs = {d["id"] for d in compare_tests(work, part)}
        files, configs = subset(diffs), configs[2:]
    run_configs(work, meta, args, part, files, configs)


def run_configs(work, meta, args, part, files, configs):
    tasks = []
    for cfg, lib, tests in configs:
        root = meta[tests]["dir"]
        present = [
            {"root": root, "file": f, "names": n}
            for f, n in files.items()
            if (Path(root) / f).exists()
        ]
        # Several files per child (as SymPy's bin/test runs them), about
        # TESTS_PER_BATCH tests each: process start-up is the main cost.
        batches, size = [[]], 0
        for f in present:
            if size >= TESTS_PER_BATCH:
                batches.append([])
                size = 0
            batches[-1].append(f)
            size += len(f["names"])
        for k, batch in enumerate(b for b in batches if b):
            out = results_dir(work) / f"{part}.{cfg}.{batch_tag(args)}.{k:04d}.jsonl"
            job = {
                "files": batch,
                "items": [f"{f['file']}::{n}" for f in batch for n in f["names"]],
                "timeout": args.timeout,
            }
            tasks.append(
                (
                    run_child,
                    meta[lib]["python"],
                    "tests",
                    job,
                    out,
                    args.timeout * 2,
                    args.load_cap,
                )
            )
    print(
        f"{part}: {sum(map(len, files.values()))} tests in {len(files)} files, "
        f"{len(tasks)} batches"
    )
    pool(tasks, args.jobs)


def batch_tag(args) -> str:
    return slug("+".join(args.modules or ["all"]))


def merge_inputs(path: Path, new: dict) -> None:
    """Add this run's inputs to earlier (per-module) runs' inputs."""
    old = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    old.update(new)
    path.write_text(json.dumps(old), encoding="utf-8")


def chunks(items, n):
    return [items[i : i + n] for i in range(0, len(items), n)]


def part_doctests(work, meta, args):
    names = [
        n.strip()
        for n in (ROOT / "tests/py/sympy_doctests_passing.txt")
        .read_text(encoding="utf-8")
        .splitlines()
        if n.strip()
        and not n.startswith("#")
        and selected(doc_module(n.strip()), args.modules)
    ]
    extracted = {}
    for v in VERSIONS:
        out = results_dir(work) / f"doc-extract.{v}.jsonl"
        extracted[v] = run_child(
            meta[v]["python"], "doc-extract", {"names": names}, out, 600, args.load_cap
        )
    tasks = []
    for v, src in (("114", "114"), ("m114", "114"), ("mm", "master")):
        lib = "114" if v == "114" else "master"
        items = []
        for n in names:
            rec = extracted[src].get(n)
            if not rec or rec.get("missing") or "examples" not in rec:
                continue
            if v == "mm" and rec == extracted["114"].get(n):
                continue  # unchanged docstring: m114 already covers it
            items.append(
                {"id": n, "examples": rec["examples"], "depends": rec.get("depends")}
            )
        for k, part in enumerate(chunks(items, 150)):
            out = results_dir(work) / f"doc-run.{v}.{batch_tag(args)}.{k:03d}.jsonl"
            job = {"items": part, "timeout": args.timeout}
            tasks.append(
                (
                    run_child,
                    meta[lib]["python"],
                    "doc-run",
                    job,
                    out,
                    args.timeout,
                    args.load_cap,
                )
            )
    print(f"doctests: {len(names)} docstrings, {len(tasks)} batches")
    pool(tasks, args.jobs)


def part_fuzz(work, meta, args):
    items = fuzz_corpus(args.fuzz_dirs, args.fuzz_sample, args.modules, args.fuzz_keys)
    merge_inputs(work / "fuzz-inputs.json", {i["id"]: i for i in items})
    tasks = []
    for v in VERSIONS:
        for k, part in enumerate(chunks(items, 400)):
            out = results_dir(work) / f"fuzz.{v}.{batch_tag(args)}.{k:04d}.jsonl"
            job = {
                "items": [{"id": i["id"], "case": i["case"]} for i in part],
                "timeout": args.fuzz_timeout,
            }
            tasks.append(
                (
                    run_child,
                    meta[v]["python"],
                    "fuzz",
                    job,
                    out,
                    args.fuzz_timeout,
                    args.load_cap,
                )
            )
    print(f"fuzz: {len(items)} cases, {len(tasks)} batches")
    pool(tasks, args.jobs)
    # Changed values: is it the same object printed differently? (rebuilt
    # from both versions' srepr under master)
    pairs = [
        {"id": d["id"], "a": d["114"][1], "b": d["master"][1]}
        for d in compare_fuzz(work)
        if d["kind"] == "value-changed"
    ]
    for k, part in enumerate(chunks(pairs, 2000)):
        out = results_dir(work) / f"fuzz-same.{batch_tag(args)}.{k:04d}.jsonl"
        job = {"items": part, "timeout": args.fuzz_timeout}
        run_child(
            meta["master"]["python"],
            "same-value",
            job,
            out,
            args.fuzz_timeout,
            args.load_cap,
        )


# -- comparison --------------------------------------------------------------------


def load(work: Path, pattern: str) -> dict[str, dict]:
    out = {}
    for f in sorted(results_dir(work).glob(pattern)):
        if f.name.endswith(".job.json"):
            continue
        for r in read_out(f):
            if "id" in r:
                out[r["id"]] = r
    return out


def status_key(r):
    if r is None:
        return None
    return (r.get("status"), r.get("exc"))


def compare_tests(work, part) -> list[dict]:
    path = work / f"{part}-inputs.json"
    if not path.exists():
        return []
    files = json.loads(path.read_text(encoding="utf-8"))
    cfgs = ("114", "m114", "mm") if part == "tests" else ("114", "mm")
    res = {c: {} for c in cfgs}
    for c in cfgs:
        res[c] = load(work, f"{part}.{c}.*.jsonl")
    diffs = []
    for file, names in files.items():
        for n in names:
            tid = f"{file}::{n}"
            rs = {c: res[c].get(tid) for c in cfgs}
            base, other = rs["114"], rs["m114" if part == "tests" else "mm"]
            if (
                part == "tests"
                and base is None
                and other
                and other.get("status") == "pass"
                and not other.get("deprecations")
            ):
                continue  # passes on master as on 1.14 (not rerun on 1.14)
            if base is None or other is None:
                continue  # not run (yet) under one of the versions
            if part == "tests":
                differ = status_key(base) != status_key(other)
                if (
                    not differ
                    and base
                    and other
                    and base.get("status") in ("fail", "error")
                ):
                    differ = base.get("msg") != other.get("msg")
                deps = (other or {}).get("deprecations") or []
                if not differ and not deps:
                    continue
            elif status_key(base) == status_key(other):
                continue
            diffs.append(
                {
                    "part": part,
                    "module": test_module(file),
                    "id": tid,
                    **{c: _brief(rs[c]) for c in cfgs},
                    "kind": _test_kind(rs, part),
                }
            )
    return diffs


def _brief(r):
    if r is None:
        return None
    keep = ("status", "exc", "msg", "where", "deprecations", "t")
    return {k: r[k] for k in keep if r.get(k) not in (None, [], "")}


def _test_kind(rs, part):
    good = {"pass", "xfail", "skip"}
    a = (rs.get("114") or {}).get("status")
    b = (rs.get("m114") if part == "tests" else rs.get("mm")) or {}
    b = b.get("status")
    if part == "tests":
        mm = (rs.get("mm") or {}).get("status")
        if a == b:
            return "deprecation-only" if a in good else "message-changed"
        if a in good and b not in good:
            if mm is None or mm == "missing":
                return "1.14-test-fails-on-master (test removed in master)"
            if mm in good:
                return "1.14-test-fails-on-master (master test updated)"
            return "1.14-test-fails-on-master"
        return f"{a}->{b}"
    if a == "import-error":
        return "new-test-file-needs-master-api"
    if a not in good and b in good:
        return "master-test-fails-on-1.14"
    if a in good and b not in good:
        return "master-test-fails-on-master"
    return f"{a}->{b}"


SKIPPED = re.compile(r"#\s*doctest:.*\+SKIP")
ADDRESS = re.compile(r"0x[0-9a-fA-F]+")


def _norm_ws(s):
    """Whitespace-insensitive output; for a raised exception only its type
    and message (the traceback's frames name install paths and lines)."""
    s = s or ""
    if s.startswith("Traceback (most recent call last):") or 'File "' in s:
        # (the stored text may have lost the traceback's head)
        tail = [line for line in s.splitlines() if line and not line.startswith(" ")]
        s = tail[-1] if tail else ""
    return " ".join(ADDRESS.sub("0x?", s).split())


def compare_doctests(work) -> list[dict]:
    ext = {v: load(work, f"doc-extract.{v}.jsonl") for v in VERSIONS}
    runs = {v: load(work, f"doc-run.{v}.*.jsonl") for v in ("114", "m114", "mm")}
    diffs = []
    for name, rec in ext["114"].items():
        if "examples" not in rec:
            continue
        a, b = runs["114"].get(name), runs["m114"].get(name)
        mrec = ext["master"].get(name) or {}
        changed_doc = mrec != rec
        if not a or not b:
            continue
        ra, rb = a.get("results") or [], b.get("results") or []
        exdiffs = []
        for i, ex in enumerate(rec["examples"]):
            if ex["options"].get("SKIP") or SKIPPED.search(ex["source"]):
                continue  # doctest does not run it (nor does bela's guard)
            x = ra[i] if i < len(ra) else None
            y = rb[i] if i < len(rb) else None
            if x is None and y is None:
                continue
            if (
                x is None
                or y is None
                or x[0] != y[0]
                or _norm_ws(x[1]) != _norm_ws(y[1])
            ):
                exdiffs.append(
                    {
                        "i": i,
                        "source": ex["source"][:300],
                        "want": ex["want"][:300],
                        "114": x and [x[0], x[1][:600]],
                        "master": y and [y[0], y[1][:600]],
                    }
                )
        if not exdiffs and not changed_doc:
            continue
        own = runs["mm"].get(name)
        own_ok = None
        if own and own.get("results") is not None:
            own_ok = all(r is None or r[0] == "pass" for r in own["results"])
        diffs.append(
            {
                "part": "doctests",
                "module": doc_module(name),
                "id": name,
                "examples": exdiffs,
                "docstring_changed": changed_doc,
                "master_docstring_missing": bool(mrec.get("missing")),
                "master_own_passes": own_ok,
                "kind": ("output-changed" if exdiffs else "docstring-only-changed"),
            }
        )
    return diffs


def compare_fuzz(work) -> list[dict]:
    path = work / "fuzz-inputs.json"
    if not path.exists():
        return []
    items = json.loads(path.read_text(encoding="utf-8")).values()
    res = {v: load(work, f"fuzz.{v}.*.jsonl") for v in VERSIONS}
    sames = load(work, "fuzz-same.*.jsonl")
    diffs = []
    for it in items:
        a, b = res["114"].get(it["id"]), res["master"].get(it["id"])
        if not a or not b:
            continue
        oa, ob = a.get("out"), b.get("out")
        if oa == ob:
            continue
        if oa and ob and oa[0] == ob[0] == "err" and oa[1] == ob[1]:
            kind = "error-message-changed"
        elif oa and ob and oa[0] == ob[0] == "ok":
            same = (sames.get(it["id"]) or {}).get("same")
            kind = "srepr-changed-same-value" if same else "value-changed"
        else:
            kind = f"{oa[0] if oa else None}->{ob[0] if ob else None}"
        diffs.append(
            {
                "part": "fuzz",
                "module": it["module"],
                "id": it["id"],
                "case": it["case"],
                "origin": it["origin"],
                "kind": kind,
                "114": [str(x)[:800] for x in oa or []],
                "master": [str(x)[:800] for x in ob or []],
                "t": [a.get("t"), b.get("t")],
            }
        )
    return diffs


def pr_of(src: Path, master: str, commit: str, cache: dict) -> str:
    """The pull request that brought ``commit`` into master (``#N``), or the
    short commit when its merge names none."""
    if commit in cache:
        return cache[commit]

    def git(*a):
        return subprocess.run(
            ["git", "-C", src, *a],
            capture_output=True,
            text=True,
            check=False,
            encoding="utf-8",
        ).stdout

    # A squashed commit names its PR in its subject; otherwise the oldest
    # PR merge descending from the commit brought it in.
    subjects = [git("log", "-1", "--format=%s", commit)]
    merges = git(
        "log", "--ancestry-path", "--merges", "--format=%s", f"{commit}..{master}"
    ).splitlines()
    subjects += [s for s in reversed(merges) if s.startswith("Merge pull request #")][
        :1
    ]
    found = None
    for s in subjects:
        if m := re.search(r"\(#(\d+)\)\s*$|^Merge pull request #(\d+)", s):
            found = m.group(1) or m.group(2)
            break
    cache[commit] = f"#{found}" if found else commit[:10]
    return cache[commit]


def function_lines(source: str, name: str):
    """``(first, last)`` line numbers of top-level function ``name``."""
    try:
        tree = ast.parse(source)
    except SyntaxError:
        return None
    for n in tree.body:
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) and n.name == name:
            first = min([n.lineno, *(d.lineno for d in n.decorator_list)])
            return first, n.end_lineno
    return None


def attribute(work: Path, diffs: list[dict]) -> None:
    """The upstream PRs behind each differing test: ``git blame`` on master
    of the lines in master's copy of the test function that 1.14's copy
    lacks (all of a new test). Cached in ``attribution.json``."""
    meta_path, src = work / "meta.json", work / "sympy-src"
    if not meta_path.exists() or not src.exists():
        return
    master = json.loads(meta_path.read_text(encoding="utf-8"))["master_sha"]
    path = work / "attribution.json"
    cache = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    prs = cache.setdefault("_pr", {})
    sources: dict = {}

    def show(rev, file):
        if (rev, file) not in sources:
            r = subprocess.run(
                ["git", "-C", src, "show", f"{rev}:sympy/{file}"],
                capture_output=True,
                text=True,
                encoding="utf-8",
                check=False,
            )
            sources[rev, file] = r.stdout if r.returncode == 0 else ""
        return sources[rev, file]

    for d in diffs:
        if d["part"] not in ("tests", "master-tests"):
            continue
        file, name = d["id"].split("::")
        if d["id"] not in cache:
            new, old = show(master, file), show("sympy-1.14.0", file)
            span, old_span = function_lines(new, name), function_lines(old, name)
            commits = set()
            if span:
                lines = new.splitlines()
                old_lines = set()
                if old_span:
                    old_lines = {
                        t.strip()
                        for t in old.splitlines()[old_span[0] - 1 : old_span[1]]
                    }
                for i in range(span[0], span[1] + 1):
                    if lines[i - 1].strip() and lines[i - 1].strip() not in old_lines:
                        out = subprocess.run(
                            [
                                "git",
                                "-C",
                                src,
                                "blame",
                                "--porcelain",
                                "-L",
                                f"{i},{i}",
                                master,
                                "--",
                                f"sympy/{file}",
                            ],
                            capture_output=True,
                            text=True,
                            check=False,
                            encoding="utf-8",
                        ).stdout
                        if out:
                            commits.add(out.split()[0])
            cache[d["id"]] = sorted({pr_of(src, master, c, prs) for c in commits})
        if cache[d["id"]]:
            d["upstream"] = cache[d["id"]]
    path.write_text(json.dumps(cache), encoding="utf-8")


def report(work: Path, classes_path: Path | None) -> None:
    diffs = compare_tests(work, "tests") + compare_tests(work, "master-tests")
    diffs += compare_doctests(work) + compare_fuzz(work)
    attribute(work, diffs)
    classes = {}
    if classes_path and classes_path.exists():
        for line in classes_path.read_text(encoding="utf-8").splitlines():
            if line.strip() and not line.startswith("#"):
                cols = line.split("\t")
                classes[(cols[0], cols[1])] = cols[2:]
    for d in diffs:
        c = classes.get((d["part"], d["id"]))
        if c:
            d["category"], d["pr"], d["note"] = c[0], (c[1:2] or [""])[0], c[-1]
    (work / "drift.json").write_text(json.dumps(diffs, indent=1), encoding="utf-8")
    meta = (
        json.loads((work / "meta.json").read_text(encoding="utf-8"))
        if (work / "meta.json").exists()
        else {}
    )
    print(
        f"\nSymPy {meta.get('114', {}).get('sympy')} vs master {meta.get('master_sha')} ({meta.get('master_date')}, {meta.get('commits_ahead')} commits)"
    )
    by = collections.Counter((d["part"], d["kind"]) for d in diffs)
    for (part, kind), n in sorted(by.items()):
        print(f"  {part:13} {kind:55} {n}")
    mods = collections.Counter((d["part"], d["module"]) for d in diffs)
    print("\nper module:")
    for (part, mod), n in sorted(mods.items(), key=lambda x: (-x[1], x[0])):
        print(f"  {part:13} {mod:30} {n}")
    if classes:
        cats = collections.Counter(
            (d["part"], d.get("category", "UNCLASSIFIED")) for d in diffs
        )
        print("\ncategories:")
        for (part, cat), n in sorted(cats.items()):
            print(f"  {part:13} {cat:30} {n}")
    print(f"\n{len(diffs)} differences -> {work / 'drift.json'}")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument(
        "--master",
        default=PINNED_MASTER,
        help="SymPy master commit (default: the audited pin; 'latest' resolves)",
    )
    ap.add_argument("--parts", default="tests,master-tests,doctests,fuzz")
    ap.add_argument("--modules", help="comma-separated SymPy modules (e.g. core,polys)")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--load-cap", type=float, default=14.0)
    ap.add_argument(
        "--timeout", type=float, default=60, help="seconds per test/docstring example"
    )
    ap.add_argument("--fuzz-timeout", type=float, default=8)
    ap.add_argument(
        "--fuzz-sample", type=int, default=20, help="regenerated cases per seed"
    )
    ap.add_argument(
        "--fuzz-dirs",
        default="",
        help="comma-separated corpus paths relative to the checkout",
    )
    ap.add_argument(
        "--fuzz-keys",
        default="case,minimal",
        help="which recorded cases to replay: case (original), minimal (shrunk)",
    )
    ap.add_argument("--work", type=Path, default=ROOT / "target" / "sympy-drift")
    ap.add_argument(
        "--classes", type=Path, default=ROOT / "docs/upstream/sympy-master-drift.tsv"
    )
    ap.add_argument("--report", action="store_true", help="only re-diff stored results")
    ap.add_argument("--clean", action="store_true", help="delete the work directory")
    args = ap.parse_args(argv)
    if args.clean:
        shutil.rmtree(args.work, ignore_errors=True)
        print(f"removed {args.work}")
        return 0
    args.modules = args.modules.split(",") if args.modules else None
    args.fuzz_dirs = [d for d in args.fuzz_dirs.split(",") if d]
    args.fuzz_keys = tuple(args.fuzz_keys.split(","))
    args.work.mkdir(parents=True, exist_ok=True)
    if not args.report:
        if args.master == "latest":
            args.master = subprocess.run(
                ["git", "ls-remote", SYMPY_GIT, "refs/heads/master"],
                capture_output=True,
                text=True,
                check=True,
                encoding="utf-8",
            ).stdout.split()[0]
        meta = setup(args.work, args.master)
        parts = args.parts.split(",")
        for part in ("tests", "master-tests"):
            if part in parts:
                part_tests(args.work, meta, args, part)
        if "doctests" in parts:
            part_doctests(args.work, meta, args)
        if "fuzz" in parts:
            part_fuzz(args.work, meta, args)
    report(args.work, args.classes)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
