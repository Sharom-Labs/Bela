# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Run the opt-in Rust shadow references and validate their deterministic JSONL."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
from collections import Counter
from pathlib import Path

EXPECTED_COMPARISONS = (12 + 7 * 7 * 2 + 4 * 8 + 12 * 32) * 7 * 2


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--report", type=Path, default=Path("target/assumptions-shadow.jsonl")
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Fail on any pending review/cutover blocker",
    )
    parser.add_argument(
        "--strict-dialect",
        action="store_true",
        help="Require all ask rows to match the legacy reference",
    )
    parser.add_argument(
        "--check-existing",
        action="store_true",
        help="Validate an existing artifact without rerunning Rust",
    )
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    report = args.report.resolve()
    report.parent.mkdir(parents=True, exist_ok=True)
    if not args.check_existing:
        report.unlink(missing_ok=True)  # Never accept a stale success artifact.
        result = run_rust(root, report)
        if result:
            return result
    return validate(report, args.strict, strict_dialect=args.strict_dialect)


def run_rust(root: Path, report: Path) -> int:
    env = dict(os.environ, BELA_ASSUMPTIONS_SHADOW_REPORT=str(report))
    result = subprocess.run(
        [
            "uv",
            "run",
            "just/slots.py",
            "--build",
            "-n",
            "2",
            "--",
            "cargo",
            "test",
            "-p",
            "bela-assumptions-checked",
            "--features",
            "shadow-reference",
            "--lib",
            "checked_kernel::shadow::",
            "--",
            "--ignored",
            "--skip",
            "dialect_timings",
            "--nocapture",
        ],
        cwd=root,
        env=env,
        check=False,
    )
    return result.returncode


def validate(report: Path, strict: bool, *, strict_dialect: bool = False) -> int:
    records = [
        json.loads(line) for line in report.read_text(encoding="utf-8").splitlines()
    ]
    expected = EXPECTED_COMPARISONS
    if len(records) != expected:
        raise RuntimeError(f"expected {expected} records, got {len(records)}")
    keys = {(r["case"], r["path"], r["query"]) for r in records}
    if len(keys) != len(records):
        raise RuntimeError("duplicate replay keys")
    classes = {
        "Agreement",
        "CoverageGap",
        "CheckedStronger",
        "InconsistencyPolicy",
        "LegacyException",
        "ConflictingDefinitives",
        "InconsistencyMismatch",
        "ReferencePanic",
        "NativeValidationFailure",
    }
    fatal_classes = {
        "ConflictingDefinitives",
        "ReferencePanic",
        "NativeValidationFailure",
    }
    for record in records:
        classification = record["classification"]
        if classification not in classes or not record["reason"]:
            raise RuntimeError(f"unclassified result: {record}")
        if classification in fatal_classes or record["fatal"] is not False:
            raise RuntimeError(f"fatal result: {record}")
        needs_review = classification not in {"Agreement", "InconsistencyPolicy"}
        if record["review_required"] is not needs_review or record["blocker"] is not (
            classification == "InconsistencyMismatch"
        ):
            raise RuntimeError(f"inconsistent classification flags: {record}")
        native, steps = record["native"], record["proof_steps"]
        if (
            native not in {"unknown", "true", "false", "inconsistent"}
            or type(steps) is not int
            or (steps != 0 if native == "unknown" else steps <= 0)
        ):
            raise RuntimeError(f"invalid native result or proof-step count: {record}")
    counts = Counter(r["classification"] for r in records)
    print(f"shadow: {len(records)} records; {dict(sorted(counts.items()))}")
    pending = sum(r["review_required"] for r in records)
    blockers = sum(r["blocker"] for r in records)
    print(
        f"review required: {pending}; cutover blockers: {blockers} (not parity approval)"
    )
    print(f"report: {report}")
    print(f"sha256: {hashlib.sha256(report.read_bytes()).hexdigest()}")
    dialect = Counter(
        r.get("dialect_classification") for r in records if r["path"] == "ask"
    )
    if strict_dialect and dialect != Counter(Agreement=expected // 2):
        print(f"dialect parity failed: {dialect}")
        return 1
    if strict_dialect:
        if any(
            r.get("dialect") != r.get("legacy")
            or r.get("dialect") in {None, "Panic"}
            or r.get("dialect_exception") != r.get("legacy_exception")
            for r in records
            if r["path"] == "ask"
        ):
            raise RuntimeError("dialect agreement contradicts the recorded outcomes")
        print(f"dialect: {dialect['Agreement']} agreements; zero differences")
    return 1 if strict and (pending or blockers) else 0


if __name__ == "__main__":
    sys.exit(main())
