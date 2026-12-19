"""ODE extension of the CAS harness, sharing its killable phase supervisor."""

import argparse
import fnmatch
import hashlib
import json
import os
import platform
import subprocess
import threading
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor, as_completed
from datetime import UTC, datetime
from pathlib import Path

from .ode_corpus import CACHE, REPORT, SHA256, load
from .runner import ROOT, supervise


def classify(solve, symbolic, numeric):
    if not solve.get("returned"):
        return solve.get("status", "error")
    a = symbolic.get("verification_result", {})
    b = numeric.get("verification_result", {})
    if a.get("verified_wrong") or b.get("verified_wrong"):
        return "verified_wrong"
    if b.get("refuted"):
        return "numeric_mismatch"
    if a.get("complete_family"):
        return "verified"
    if a.get("passed") and b.get("passed"):
        return "residual_only"
    if a.get("passed"):
        return "symbolic_only"
    if b.get("passed"):
        return "numeric_only"
    return "unverified"


CERTIFIED_STATUSES = frozenset({"verified", "checked_jet"})


def evidence_envelope(status, *, verified=False):
    """Acceptance is a whole-result decision, never inferred from local checks."""
    certified = status in CERTIFIED_STATUSES
    return {
        "evidence": "verified" if certified else "unverified",
        "scope": {"verified": "exact_family", "checked_jet": "formal_family"}.get(
            status
        ),
        "diagnostic": status,
        "refused": verified and not certified,
    }


def evidence_row(solve, checks, status, *, verified=False):
    envelope = evidence_envelope(status, verified=verified)
    if envelope["refused"]:
        # Checker diagnostics may contain the result as well as the solve
        # event. Strip both in strict mode.
        return {
            **envelope,
            "status": "refused",
            "solve": {"returned": False, "status": "refused"},
        }
    return {**checks, **envelope, "status": status, "solve": solve}


def summarize(rows):
    groups = {"suite": defaultdict(list), "class": defaultdict(list)}
    for row in rows:
        for key in groups:
            groups[key][row[key]].append(row)

    def aggregate(values):
        result = {}
        for engine in ["sympy", "sympy_bela"]:
            selected = [r for r in values if r["engine"] == engine]
            result[engine] = {
                "attempted": len(selected),
                "returned": sum(bool(r["solve"].get("returned")) for r in selected),
                "counts": dict(Counter(r["status"] for r in selected)),
                "verified": sum(
                    r["status"] == "verified"
                    and r.get("symbolic", {})
                    .get("verification_result", {})
                    .get("complete_family")
                    is True
                    for r in selected
                ),
                "verified_wrong": sum(
                    r["status"] == "verified_wrong" for r in selected
                ),
                "construction_errors": sum(
                    r["solve"].get("error_phase") == "parse" for r in selected
                ),
                "solve_errors": sum(
                    r["solve"].get("error_phase") == "integrate"
                    and r["solve"].get("status") == "error"
                    for r in selected
                ),
                "solve_timeouts": sum(
                    r["solve"].get("status") == "timeout" for r in selected
                ),
                "formal_series_returned": sum(
                    bool(r["solve"].get("formal_series")) for r in selected
                ),
                "symbolic_timeouts": sum(
                    r.get("symbolic", {}).get("verification") == "timeout"
                    for r in selected
                ),
                "numeric_timeouts": sum(
                    r.get("numeric", {}).get("verification") == "timeout"
                    for r in selected
                ),
                "symbolic_attempts": sum("symbolic" in r for r in selected),
                "numeric_attempts": sum("numeric" in r for r in selected),
            }
        originals = {r["id"]: r for r in values}
        result["published"] = {}
        for engine in ["Maple", "Mathematica", "Sympy"]:
            flags = [r["published"].get(engine) for r in originals.values()]
            result["published"][engine] = {
                "population": len(flags),
                "observed": sum(f is not None for f in flags),
                "returned": sum(f == "\x13" for f in flags),
                "glyph_counts": dict(Counter(str(f) for f in flags)),
            }
        return result

    return {
        "all": aggregate(rows),
        **{
            key: {name: aggregate(values) for name, values in sorted(group.items())}
            for key, group in groups.items()
        },
    }


def load_solve_cache(path, meta, problems):
    """Reuse only solve events; always redo both checkers after a verifier fix."""
    previous = json.loads(path.with_suffix(".run.json").read_text())
    if previous.get("native_dsolve"):
        raise ValueError("incompatible native solve cache")
    for key in [
        "report_pdf_sha256",
        "corpus_manifest",
        "timeout",
        "verify_timeout_each",
        "setup_timeout",
        "selected_ids",
        "python",
        "native_extensions_sha256",
    ]:
        if previous[key] != meta[key]:
            raise ValueError(f"incompatible solve cache {key}")
    # The only reviewed migration changes numeric regularity checks and this
    # driver's cache plumbing, never construction, dsolve, or its watchdog.
    reviewed = {
        "just/benchmarks/cas_suite/ode_runner.py": "ac2e9d58b1cd2161356597ee6f636a8c5719b83659955360e8f298b028344588",
        "just/benchmarks/cas_suite/ode_verify.py": "d8b29edbcddb2617c735f28d86c0f66009b125689207d4eb061a8dfda45c5063",
    }
    assert previous["harness_sha256"].keys() == meta["harness_sha256"].keys()
    for name, current in meta["harness_sha256"].items():
        old = previous["harness_sha256"][name]
        if old != current and old != reviewed.get(name):
            raise ValueError(f"unreviewed solve cache code change: {name}")
    raw = path.read_bytes()
    records = [json.loads(line) for line in raw.splitlines()]
    inputs = {p["id"]: p for p in problems}
    solves = {}
    for row in records:
        assert row["engine"] in {"sympy", "sympy_bela"}
        for key in ["source_sha256", "suite", "class", "internal_id", "published"]:
            assert row[key] == inputs[row["id"]][key]
        identity = row["id"], row["engine"]
        assert identity not in solves
        solves[identity] = row["solve"]
    return solves, {
        "path": str(path),
        "raw_sha256": hashlib.sha256(raw).hexdigest(),
        "records": len(records),
        "previous_run": previous,
        "policy": "reuse solve events only; rerun symbolic and numeric verification",
    }


def main(argv=None):
    import slots

    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cache", type=Path, default=CACHE)
    ap.add_argument(
        "--suite", action="append", help="include a book-name glob (repeatable)"
    )
    ap.add_argument(
        "--exclude-suite", action="append", default=[], help="exclude a book-name glob"
    )
    ap.add_argument("--only", help="comma-separated one-based report row IDs")
    ap.add_argument(
        "--engine",
        choices=["both", "sympy", "sympy_bela"],
        default="both",
        help="use one solver or compare both; all checks still use independent SymPy",
    )
    ap.add_argument(
        "--native-dsolve",
        action="store_true",
        help="use the separate native solver for bela rows",
    )
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--verify-timeout", type=float, default=15)
    ap.add_argument("--setup-timeout", type=float, default=60)
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument(
        "--python",
        type=Path,
        default=ROOT
        / ".venv"
        / ("Scripts/python.exe" if os.name == "nt" else "bin/python"),
    )
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--resume", action="store_true")
    ap.add_argument(
        "--verified", action="store_true", help="refuse uncertified candidates"
    )
    ap.add_argument(
        "--solve-cache",
        type=Path,
        help="reuse provenance-compatible solve events, rerun both checkers",
    )
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args(argv)
    engines = ["sympy", "sympy_bela"] if args.engine == "both" else [args.engine]
    if args.native_dsolve and (args.solve_cache or args.engine == "sympy"):
        ap.error("--native-dsolve needs a bela engine and cannot reuse a solve cache")
    os.environ["SYMPY_GROUND_TYPES"] = "flint"
    if min(args.timeout, args.verify_timeout, args.setup_timeout, args.jobs) <= 0:
        ap.error("caps and jobs must be positive")
    with slots.allot(args.jobs, label="CAS ODE suite", elastic=True) as granted:
        problems = load(args.cache)
        if args.suite:
            problems = [
                p
                for p in problems
                if any(
                    fnmatch.fnmatchcase(p["suite"], pattern) for pattern in args.suite
                )
            ]
        problems = [
            p
            for p in problems
            if not any(
                fnmatch.fnmatchcase(p["suite"], pattern)
                for pattern in args.exclude_suite
            )
        ]
        if args.only:
            ids = {int(i) for i in args.only.split(",")}
            problems = [p for p in problems if p["id"] in ids]
            if {p["id"] for p in problems} != ids:
                ap.error("--only contains IDs outside the selected corpus")
        if not problems:
            ap.error("no selected problems")
        if args.list:
            print(json.dumps(dict(Counter(p["suite"] for p in problems)), indent=2))
            return
        files = [
            Path(__file__).with_name(name)
            for name in [
                "ode_corpus.py",
                "ode_runner.py",
                "ode_syntax.py",
                "ode_verify.py",
                "ode_ball.py",
                "ode_series_check.py",
                "ode_family.py",
                "ode_analytic_jet.py",
                "ode_indicial_family.py",
                "ode_irregular_family.py",
                "ode_worker.py",
                "runner.py",
                "worker.py",
                "verify.py",
                "verdicts.py",
            ]
        ]
        files.append(ROOT / "just/benchmarks/cas_ode_run.py")
        hashes = {
            str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in files
        }
        meta = {
            "report": REPORT,
            "report_pdf_sha256": SHA256,
            "corpus_manifest": json.loads((args.cache / "manifest.json").read_text()),
            "git_revision": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], text=True, cwd=ROOT
            ).strip(),
            "harness_sha256": hashes,
            "started_utc": datetime.now(UTC).isoformat(),
            "platform": platform.platform(),
            "python": str(args.python),
            "timeout": args.timeout,
            "verify_timeout_each": args.verify_timeout,
            "setup_timeout": args.setup_timeout,
            "verified_mode": args.verified,
            "native_dsolve": args.native_dsolve,
            "timeout_basis": "external elapsed wall clock per phase",
            "jobs_requested": args.jobs,
            "jobs_granted_initial": granted,
            "selected_ids": [p["id"] for p in problems],
            "engines": engines,
            "suite_populations": dict(Counter(p["suite"] for p in problems)),
            "verification_engine": "independent SymPy 1.14.0, both engines; separate symbolic/numeric processes",
            "sympy_ground_types_requested": "flint",
            "native_extensions_sha256": {
                p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in (ROOT / "python/sympy_bela").glob("_sympy_bela*")
                if p.suffix in {".so", ".pyd"}
            },
        }
        solves = {}
        if args.solve_cache:
            solves, meta["solve_cache"] = load_solve_cache(
                args.solve_cache, meta, problems
            )
        args.output.parent.mkdir(parents=True, exist_ok=True)
        metapath = args.output.with_suffix(".run.json")
        rows = []
        if args.resume:
            previous = json.loads(metapath.read_text())
            if bool(previous.get("native_dsolve")) != args.native_dsolve:
                ap.error("cannot resume changed native_dsolve")
            for key in [
                "report_pdf_sha256",
                "corpus_manifest",
                "harness_sha256",
                "timeout",
                "verify_timeout_each",
                "setup_timeout",
                "selected_ids",
                "engines",
                "git_revision",
                "verified_mode",
                "python",
                "native_extensions_sha256",
            ]:
                if meta[key] != previous[key]:
                    ap.error(f"cannot resume changed {key}")
            rows = [json.loads(line) for line in args.output.read_text().splitlines()]
        else:
            with args.output.open("x"):
                pass
            metapath.write_text(json.dumps(meta, indent=2) + "\n")
        completed = {(r["id"], r["engine"]) for r in rows}
        expected_pairs = {(p["id"], engine) for p in problems for engine in engines}
        if len(completed) != len(rows) or not completed <= expected_pairs:
            ap.error("duplicate or unexpected completed records")
        abort = threading.Event()
        command = [str(args.python), "-u", "-m", "just.benchmarks.cas_suite.ode_worker"]

        def run(problem, engine):
            with slots.unit():
                request = {**problem, "engine": engine, "role": "solve"}
                if args.native_dsolve and engine == "sympy_bela":
                    request["native_dsolve"] = True
                reused = (problem["id"], engine) in solves
                solved = (
                    solves[(problem["id"], engine)]
                    if reused
                    else supervise(
                        command,
                        request,
                        timeout=args.timeout,
                        verify_timeout=args.verify_timeout,
                        setup_timeout=args.setup_timeout,
                        abort=abort,
                    )
                )
                row = {
                    "id": problem["id"],
                    "internal_id": problem["internal_id"],
                    "suite": problem["suite"],
                    "class": problem["class"],
                    "published": problem["published"],
                    "source_sha256": problem["source_sha256"],
                    "engine": engine,
                    "solve": solved,
                    "solve_reused": reused,
                }
                if args.native_dsolve and engine == "sympy_bela":
                    row["mode"] = "native"
                checks = {}
                if solved.get("returned"):
                    roles = (
                        ("series",)
                        if solved.get("formal_series")
                        else ("symbolic", "numeric")
                    )
                    for role in roles:
                        checks[role] = supervise(
                            command,
                            {
                                **request,
                                "role": role,
                                "candidate_srepr": solved["candidate_srepr"],
                            },
                            timeout=args.timeout,
                            verify_timeout=args.verify_timeout,
                            setup_timeout=args.setup_timeout,
                            abort=abort,
                        )
                if "series" in checks:
                    status = (
                        checks["series"]
                        .get("verification_result", {})
                        .get("verdict", "unknown")
                    )
                else:
                    status = classify(
                        solved, checks.get("symbolic", {}), checks.get("numeric", {})
                    )
                row.update(evidence_row(solved, checks, status, verified=args.verified))
                return row

        with (
            args.output.open("a", encoding="utf-8") as out,
            ThreadPoolExecutor(max_workers=args.jobs) as pool,
        ):
            futures = []
            for i, problem in enumerate(problems):
                for engine in engines if i % 2 == 0 else reversed(engines):
                    if (problem["id"], engine) not in completed:
                        futures.append(pool.submit(run, problem, engine))
            try:
                for future in as_completed(futures):
                    row = future.result()
                    rows.append(row)
                    out.write(json.dumps(row) + "\n")
                    out.flush()
                    print(
                        f"{len(rows)}/{len(expected_pairs)} id={row['id']} {row['engine']} {row['status']}",
                        flush=True,
                    )
            except BaseException:
                abort.set()
                for future in futures:
                    future.cancel()
                raise
        assert len(rows) == len(expected_pairs)
        assert {(r["id"], r["engine"]) for r in rows} == expected_pairs
        args.output.with_suffix(".summary.json").write_text(
            json.dumps(summarize(rows), indent=2) + "\n"
        )
