"""Summarize a fresh MR !11 replay without crediting non-returns as repairs."""

import argparse
from collections import Counter
from pathlib import Path

from .ode_replay_matrix import candidate_digest, indexed


def compare(baseline, solves, checks, *, native=False):
    if not baseline or not baseline.keys() == solves.keys() == checks.keys():
        raise ValueError("follow-up does not cover the baseline cohort")
    mode = "native" if native else None
    column = "native" if native else "compat"
    summary = Counter()
    for i, before in baseline.items():
        after, check = solves[i], checks[i]
        if len(
            {before["source_sha256"], after["source_sha256"], check["source_sha256"]}
        ) != 1 or any(
            row["engine"] != "sympy_bela" or row.get("mode") != mode
            for row in (after, check)
        ):
            raise ValueError(f"follow-up identity mismatch on row {i}")
        digest = candidate_digest(after)
        if "candidate_sha256" not in check or check["candidate_sha256"] != digest:
            raise ValueError(f"follow-up candidate mismatch on row {i}")
        verdict = check["verdict"]
        if verdict not in {
            "refuted",
            "residual-zero",
            "unsupported",
            "not-returned",
        } or ((digest is None) != (verdict == "not-returned")):
            raise ValueError(f"invalid follow-up verdict on row {i}")
        summary[before["compat_form"], before[column]["verdict"], verdict] += 1
    return summary


SINGULAR_ANCHORS = frozenset({10344, 15551, 22978, 22979, 23140})


def unverified_occurrences(solves, checks):
    """List failures of the repair gate after ``compare`` validates the join."""
    failures = {}
    for i, check in sorted(checks.items()):
        verdict = check["verdict"]
        solve = solves[i]["solve"]
        if i in SINGULAR_ANCHORS:
            expected = "ValueError: Initial data are inconsistent with the original ODE at the singular anchor"
        elif i == 20749:
            expected = (
                "NotImplementedError: No verified branches from the factorable method"
            )
            if verdict == "residual-zero":
                continue  # A future verified solution is also a repair here.
        else:
            if verdict != "residual-zero":
                failures[i] = verdict
            continue
        if (verdict, solve.get("status"), solve.get("error")) != (
            "not-returned",
            "error",
            expected,
        ):
            failures[i] = f"{verdict}; expected {expected}"
    return failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for word in ("baseline", "solves", "checks"):
        parser.add_argument(word, type=Path)
    parser.add_argument("--native", action="store_true")
    parser.add_argument(
        "--require-verified",
        action="store_true",
        help="fail on any unverified occurrence except the six documented rejections",
    )
    args = parser.parse_args()

    def key(row):
        return row["id"]

    baseline, solves, checks = (
        indexed(p, key) for p in (args.baseline, args.solves, args.checks)
    )
    counts = compare(baseline, solves, checks, native=args.native)
    for (form, before, after), count in sorted(counts.items()):
        print(f"{form}\t{before}\t{after}\t{count}")
    if args.require_verified and (failures := unverified_occurrences(solves, checks)):
        rows = "\n".join(f"{i}: {reason}" for i, reason in failures.items())
        parser.exit(1, f"{len(failures)} unverified occurrence(s):\n{rows}\n")


if __name__ == "__main__":
    main()
