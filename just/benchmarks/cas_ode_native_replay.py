# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Replay a fixed ODE panel with both bela solver modes, on one CPU slot."""

import argparse
import hashlib
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
import slots

from just.benchmarks.cas_suite.ode_corpus import CACHE, digest, load
from just.benchmarks.cas_suite.ode_reviewed import reconstruct
from just.benchmarks.cas_suite.ode_runner import classify, evidence_row
from just.benchmarks.cas_suite.ode_sample import (
    kamke_chapter,
    kamke_chapter_sample,
    paired,
)
from just.benchmarks.cas_suite.runner import supervise

TOP_CLASS = "[[_2nd_order, _linear, _nonhomogeneous]]"


def sample(pairs, corpus):
    ids = [i for i in pairs if corpus[i]["class"] == TOP_CLASS]
    misses, controls = [], []
    for i in ids:
        solve = pairs[i]["sympy_bela"]["solve"]
        if solve.get("returned"):
            controls.append(i)
        elif solve.get("error_phase") != "parse":
            misses.append(i)
    controls.sort(
        key=lambda i: hashlib.sha256(f"normal-form-control:{i}".encode()).digest()
    )
    return sorted(misses + controls[:16])


def gap_sample(pairs, class_name):
    """All commercial-return misses, plus deterministic clean controls."""
    misses, controls = [], []
    for i, pair in pairs.items():
        row = pair["sympy_bela"]
        if row["class"] != class_name:
            continue
        if not row["solve"].get("returned"):
            if any(row["published"][e] == "\x13" for e in ("Maple", "Mathematica")):
                misses.append(i)
        elif row["status"] == "verified" and not row["solve"].get("formal_series"):
            controls.append(i)
    controls.sort(
        key=lambda i: hashlib.sha256(f"{class_name}:control:{i}".encode()).digest()
    )
    return sorted(misses), sorted(controls[:16])


def extension_hashes():
    return {
        p.name: digest(p)
        for p in (ROOT / "python/sympy_bela").glob("_sympy_bela*")
        if p.suffix in {".so", ".pyd"}
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--prefix", type=Path)
    p.add_argument("--output", type=Path, required=True)
    select = p.add_mutually_exclusive_group()
    select.add_argument("--only", help="comma-separated IDs in the paired input")
    select.add_argument(
        "--gap-class", help="commercial misses plus 16 fixed verified controls"
    )
    select.add_argument(
        "--kamke-chapters", action="store_true", help="stratify the pinned Kamke corpus"
    )
    select.add_argument(
        "--kamke-only",
        help="comma-separated pinned Kamke row IDs for counterexample replay",
    )
    p.add_argument(
        "--list-ids",
        action="store_true",
        help="print selection without running workers",
    )
    p.add_argument(
        "--python",
        type=Path,
        default=ROOT
        / ".venv"
        / ("Scripts/python.exe" if os.name == "nt" else "bin/python"),
    )
    p.add_argument(
        "--reviewed-inputs",
        action="store_true",
        help="apply reviewed pinned-source corrections",
    )
    p.add_argument(
        "--verified", action="store_true", help="refuse uncertified candidates"
    )
    p.add_argument(
        "--solve-timeout",
        type=int,
        default=5,
        help="per-solve wall-time cap in seconds (recorded in the sidecar)",
    )
    p.add_argument(
        "--verify-timeout",
        type=int,
        default=5,
        help="per-verifier wall-time cap in seconds (recorded in the sidecar)",
    )
    args = p.parse_args()
    if not 1 <= args.solve_timeout <= 120:
        p.error("--solve-timeout must be between 1 and 120 seconds")
    if not 1 <= args.verify_timeout <= 120:
        p.error("--verify-timeout must be between 1 and 120 seconds")
    os.environ["SYMPY_GROUND_TYPES"] = "flint"
    corpus = {p["id"]: p for p in load()}
    strata = {}
    if args.kamke_chapters:
        if args.prefix is not None:
            p.error("--kamke-chapters uses the pinned corpus, not --prefix")
        strata = {"kamke_chapters": kamke_chapter_sample(corpus.values())}
        ids = sorted(
            i
            for groups in strata["kamke_chapters"].values()
            for group in groups.values()
            for i in group
        )
        source_sha = digest(CACHE / "problems.json")
    elif args.kamke_only is not None:
        if args.prefix is not None:
            p.error("--kamke-only uses the pinned corpus, not --prefix")
        try:
            ids = sorted(int(token) for token in args.kamke_only.split(","))
        except ValueError:
            p.error("--kamke-only requires comma-separated integer IDs")
        if len(ids) != len(set(ids)) or any(
            i not in corpus or kamke_chapter(corpus[i]) is None for i in ids
        ):
            p.error("--kamke-only requires distinct Kamke IDs")
        source_sha = digest(CACHE / "problems.json")
    else:
        if args.prefix is None:
            p.error("--prefix is required outside --kamke-chapters")
        pairs, _, source_sha = paired(args.prefix, corpus)
        if args.gap_class is not None:
            misses, controls = gap_sample(pairs, args.gap_class)
            if not misses:
                p.error("no commercial-return misses for --gap-class")
            ids = sorted(misses + controls)
            strata = {"class": args.gap_class, "gaps": misses, "controls": controls}
        elif args.only is None:
            ids = sample(pairs, corpus)
        else:
            try:
                ids = sorted(int(token) for token in args.only.split(","))
            except ValueError:
                p.error("--only requires comma-separated integer IDs")
            if len(set(ids)) != len(ids) or not set(ids) <= pairs.keys():
                p.error("--only must contain distinct paired input IDs")
    if args.list_ids:
        print(json.dumps({"ids": ids, **strata}, sort_keys=True))
        return
    if args.reviewed_inputs:
        strata["reviewed_inputs"] = {
            i: repair for i in ids if (repair := reconstruct(corpus[i])[1]) is not None
        }
    command = [str(args.python), "-u", "-m", "just.benchmarks.cas_suite.ode_worker"]
    caps = {
        "timeout": args.solve_timeout,
        "verify_timeout": args.verify_timeout,
        "setup_timeout": 30,
    }
    with (
        slots.allot(1, label="native ODE class replay"),
        args.output.open("x", encoding="utf-8") as out,
    ):
        hashes = extension_hashes()
        if not hashes:
            raise ValueError("no native solver extension in this worktree")
        args.output.with_suffix(".run.json").write_text(
            json.dumps(
                {
                    "ids": ids,
                    **strata,
                    "source_sha256": source_sha,
                    "extension_sha256": hashes,
                    **caps,
                    "verified_mode": args.verified,
                },
                indent=2,
            )
            + "\n"
        )
        for i in ids:
            request = {**corpus[i], "engine": "sympy_bela", "role": "solve"}
            if args.reviewed_inputs:
                request["source"], repair = reconstruct(corpus[i])
                request["distributional_ivp"] = (
                    repair is not None and repair["rule"] == "published_dirac_spelling"
                )
            for mode in ("compat", "native") if i % 2 else ("native", "compat"):
                solved = supervise(
                    command, {**request, "native_dsolve": mode == "native"}, **caps
                )
                checks = {}
                if solved.get("returned"):
                    roles = (
                        ("series",)
                        if solved.get("formal_series")
                        else ("distribution",)
                        if request.get("distributional_ivp")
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
                            **caps,
                        )
                status = (
                    checks["series"]
                    .get("verification_result", {})
                    .get("verdict", "unknown")
                    if "series" in checks
                    else checks["distribution"]
                    .get("verification_result", {})
                    .get("verdict", "unknown")
                    if "distribution" in checks
                    else classify(
                        solved, checks.get("symbolic", {}), checks.get("numeric", {})
                    )
                )
                row = {
                    "id": i,
                    "mode": mode,
                    **evidence_row(solved, checks, status, verified=args.verified),
                }
                out.write(json.dumps(row) + "\n")
                out.flush()
                print(i, mode, row["status"], flush=True)
        if hashes != extension_hashes():
            raise ValueError("native solver extension changed during the replay")


if __name__ == "__main__":
    main()
