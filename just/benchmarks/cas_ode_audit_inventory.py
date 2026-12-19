# /// script
# requires-python = ">=3.12"
# dependencies = ["psutil>=7,<8", "mpmath>=1.1.0,<1.4"]
# ///
"""Reconcile the complete cached-candidate ODE audit by report class."""

import argparse
import hashlib
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from just.benchmarks.cas_ode_class_delta import panel, summarize
from just.benchmarks.cas_suite.ode_report import (
    has_verified_branch,
    has_verified_family,
    verified_wrong,
)
from just.benchmarks.cas_suite.ode_runner import classify


def read(path):
    with path.open(encoding="utf-8") as stream:
        yield from map(json.loads, stream)


def audit_index(path, inputs, *, exact):
    meta = json.loads(path.with_suffix(".run.json").read_text(encoding="utf-8"))
    hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p in inputs]
    if (
        sorted(meta["inputs_sha256"].values()) != sorted(hashes)
        or meta["solve_replay"]
        or meta.get("exact_unresolved", False) != exact
    ):
        raise ValueError(f"{path}: mismatched audit provenance")
    rows = list(read(path))
    if [r["id"] for r in rows] != meta["rows"] or len(set(meta["rows"])) != len(rows):
        raise ValueError(f"{path}: missing or duplicate audit rows")
    return {r["id"]: r for r in rows}


def bucket(baseline, recheck):
    if baseline["solve"].get("formal_series"):
        proof = recheck["series"].get("verification_result", {})
        if proof.get("verdict") == "wrong":
            return "Wrong"
        return (
            "Jet certified"
            if proof.get("verdict") == "checked_jet" and proof.get("certificate")
            else "Unknown"
        )
    if recheck is not None:
        recheck["status"] = classify(
            recheck["solve"], recheck["symbolic"], recheck["numeric"]
        )
        # An already verified sibling does not clear an earlier refutation.
        if verified_wrong(recheck) or verified_wrong(baseline):
            return "Wrong"
        baseline = recheck
    return "Exact certified" if has_verified_family(baseline) else "Unknown"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inputs", nargs="+", type=Path, required=True)
    parser.add_argument("--exact", type=Path, required=True)
    parser.add_argument("--jets", type=Path, required=True)
    parser.add_argument(
        "--fresh",
        nargs="*",
        type=Path,
        default=[],
        help="fresh paired replays, reported separately by class",
    )
    args = parser.parse_args()
    exact = audit_index(args.exact, args.inputs, exact=True)
    jets = audit_index(args.jets, args.inputs, exact=False)
    fields = ["N", "Returned", "Exact certified", "Jet certified", "Wrong", "Unknown"]
    for path in args.inputs:
        pairs = defaultdict(dict)
        for row in read(path):
            record = pairs[row["id"]]
            if row["engine"] in record:
                raise ValueError(f"{path}: duplicate engine row {row['id']}")
            record[row["engine"]] = row
        counts = defaultdict(Counter)
        excluded = []
        for i, pair in pairs.items():
            row = pair.get("sympy_bela")
            if row is None:
                excluded.append(i)
                continue
            trial = None
            if row["solve"].get("returned"):
                if row["solve"].get("formal_series"):
                    trial = jets.pop(i)
                elif verified_wrong(row) or not has_verified_branch(row):
                    trial = exact.pop(i)
            if trial is not None and any(
                trial[k] != row[k] for k in ("solve", "class")
            ):
                raise ValueError(
                    f"row {i}: audit does not reuse the original candidate"
                )
            if pair.keys() != {"sympy_bela", "sympy"}:
                excluded.append(i)
                continue
            c = counts[row["class"]]
            c["N"] += 1
            if row["solve"].get("returned"):
                c["Returned"] += 1
                c[bucket(row, trial)] += 1
        print(f"### {path.stem}\n")
        if excluded:
            print(f"Excluded unpaired rows: {', '.join(map(str, excluded))}.\n")
        print("| Class | " + " | ".join(fields) + " |")
        print("| --- | " + " | ".join(["---:"] * len(fields)) + " |")
        total = Counter()
        for name, c in sorted(
            counts.items(), key=lambda p: (-p[1]["Wrong"], -p[1]["N"], p[0])
        ):
            assert sum(c[f] for f in fields[2:]) == c["Returned"]
            total.update(c)
            print(
                f"| `{name.replace('|', '/')}` | "
                + " | ".join(str(c[f]) for f in fields)
                + " |"
            )
        print("| **Total** | " + " | ".join(str(total[f]) for f in fields) + " |\n")
    if exact or jets:
        raise ValueError(
            f"unexpected unjoined audit rows: {sorted(exact.keys() | jets.keys())}"
        )

    if args.fresh:
        sources = {
            hashlib.sha256(path.read_bytes()).hexdigest(): {
                r["id"]: r["class"] for r in read(path) if r["engine"] == "sympy_bela"
            }
            for path in args.inputs
        }
        for path in args.fresh:
            meta = json.loads(path.with_suffix(".run.json").read_text(encoding="utf-8"))
            source_sha = meta["source_sha256"]
            if source_sha not in sources:
                raise ValueError(
                    f"{path}: fresh replay source is not a provided audit input"
                )
            modes, _ = panel(path, source_sha)
            print(f"### Fresh replay: {path.name}\n")
            print(
                "| Class | Mode | Attempted | Returned | Exact certified | Jet certified | Wrong | Unknown |"
            )
            print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |")
            for mode, records in modes.items():
                classes = defaultdict(dict)
                for i, result in records.items():
                    classes[sources[source_sha][i]][i] = result
                for name, subset in sorted(classes.items()):
                    c = summarize(subset)
                    print(
                        f"| `{name.replace('|', '/')}` | {mode} | {c['attempted']} | {c['returned']} | "
                        f"{c.get('verified_exact', 0)} | {c.get('checked_jet', 0)} | "
                        f"{c.get('wrong_exact', 0) + c.get('wrong_jet', 0)} | "
                        f"{c.get('unknown_exact', 0) + c.get('unknown_jet', 0)} |"
                    )
            print()


if __name__ == "__main__":
    main()
