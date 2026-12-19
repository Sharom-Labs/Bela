# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Compare a fixed native ODE sample, with optional disjoint parser recoveries."""

import argparse
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from just.benchmarks.cas_suite.ode_report import has_verified_family, verified_wrong

CLASS = "[[_2nd_order, _linear, _nonhomogeneous]]"
COMMERCIAL = ("Maple", "Mathematica")


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def index(records):
    result = {}
    for row in records:
        key = row["id"]
        if key in result:
            raise ValueError(f"duplicate row {key}")
        result[key] = row
    return result


def panel(path, prefix_sha):
    sidecar = json.loads(path.with_suffix(".run.json").read_text(encoding="utf-8"))
    if prefix_sha != sidecar["source_sha256"]:
        raise ValueError(f"{path}: source digest mismatch")
    records = rows(path)
    result = {
        mode: index(row for row in records if row["mode"] == mode)
        for mode in ("compat", "native")
    }
    ids = sidecar["ids"]
    if len(records) != 2 * len(ids) or any(sorted(r) != ids for r in result.values()):
        raise ValueError(f"{path}: incomplete or unexpected panel")
    return result, {
        key: sidecar[key] for key in ("timeout", "verify_timeout", "setup_timeout")
    }


def evidence(row):
    if not row["solve"].get("returned"):
        return "no_return"
    distribution = (
        row.get("distribution", {}).get("verification_result", {}).get("verdict")
    )
    if distribution == "checked_distribution":
        return "checked_distribution"
    if distribution == "wrong_distribution":
        return "wrong_exact"
    if row["solve"].get("formal_series"):
        proof = row.get("series", {}).get("verification_result", {})
        if proof.get("verdict") == "wrong":
            return "wrong_jet"
        if proof.get("verdict") == "checked_jet" and proof.get("certificate"):
            return "checked_jet"
        return "unknown_jet"
    if verified_wrong(row):
        return "wrong_exact"
    if has_verified_family(row):
        return "verified_exact"
    return "unknown_exact"


def summarize(records):
    counts = Counter(map(evidence, records.values()))
    return {
        "attempted": len(records),
        "returned": len(records) - counts["no_return"],
        **counts,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", type=Path, required=True)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--parser-replay", type=Path)
    parser.add_argument(
        "--gap-class", help="require coverage of all commercial misses in this class"
    )
    args = parser.parse_args()
    class_name = args.gap_class or CLASS
    data = args.prefix.read_bytes()
    prefix_sha = hashlib.sha256(data).hexdigest()
    baseline = index(
        row
        for row in map(json.loads, data.splitlines())
        if row["engine"] == "sympy_bela" and row["class"] == class_name
    )
    gaps = {
        i
        for i, row in baseline.items()
        if not row["solve"].get("returned")
        and any(row["published"][engine] == "\x13" for engine in COMMERCIAL)
    }
    before, caps = panel(args.before, prefix_sha)
    after, after_caps = panel(args.after, prefix_sha)
    if caps != after_caps or before["native"].keys() != after["native"].keys():
        raise ValueError("sample IDs or per-phase caps changed")
    if not before["native"].keys() <= baseline.keys():
        raise ValueError("panel includes non-class rows")
    parser_rows = (
        index(row for row in rows(args.parser_replay) if row["engine"] == "sympy_bela")
        if args.parser_replay
        else {}
    )
    if args.gap_class:
        for path in (args.before, args.after):
            meta = json.loads(path.with_suffix(".run.json").read_text(encoding="utf-8"))
            if (
                meta.get("class") != class_name
                or meta.get("gaps") != sorted(gaps)
                or meta.get("controls") != sorted(before["native"].keys() - gaps)
                or not gaps <= before["native"].keys()
            ):
                raise ValueError(f"{path}: incorrect gap panel or control strata")
    if parser_rows.keys() & after["native"].keys():
        raise ValueError("parser and solver panels overlap")
    for i, row in parser_rows.items():
        original = baseline[i]
        if (
            original["solve"].get("error_phase") != "parse"
            or row["source_sha256"] != original["source_sha256"]
        ):
            raise ValueError(f"parser row {i} is not an unchanged original parse miss")
    event = {
        "class": class_name,
        "original_gap": len(gaps),
        "caps": caps,
        "before": {mode: summarize(records) for mode, records in before.items()},
        "after": {mode: summarize(records) for mode, records in after.items()},
        "native_gap_panel": summarize(
            {i: row for i, row in after["native"].items() if i in gaps}
        ),
        "parser_gap_panel": summarize(
            {i: row for i, row in parser_rows.items() if i in gaps}
        ),
    }
    if args.gap_class:
        event["panels"] = {
            moment: {
                mode: {
                    "gaps": summarize(
                        {i: row for i, row in records.items() if i in gaps}
                    ),
                    "controls": summarize(
                        {i: row for i, row in records.items() if i not in gaps}
                    ),
                }
                for mode, records in modes.items()
            }
            for moment, modes in (("before", before), ("after", after))
        }
    print(json.dumps(event, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
