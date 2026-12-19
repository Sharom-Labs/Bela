"""Render campaign summaries without counting dispatch failures as wrong values."""

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from just.fuzzing.hunt_adversarial import classify, concrete

# The original seed-863 run predates the general Piecewise limit checker.
# Recognize only its exact, rational, two-sided-germ grammar in saved rows.
_ORDERED_LIMIT = re.compile(
    r"Piecewise\(\(x,x<(-?\d+)\),\(1,Eq\(x,\1\)\),\(x\+(\d+),True\)\)"
)


def saved_ordered_limit(case):
    match case["desc"]:
        case [
            "table",
            "limit",
            _,
            [["$s", "E", expr], ["$s", "E", "x"], ["$s", "E", center]],
            {"dir": ["$s", "T", direction]},
        ]:
            shape = _ORDERED_LIMIT.fullmatch(expr)
            if shape and shape[1] == center and direction in ("-", "+"):
                return int(center) + (int(shape[2]) if direction == "+" else 0)
    return None


def verdicts(row, *, legacy_nsimplify=False):
    """Return a per-interface set of exact refutations for this case."""
    expected = saved_ordered_limit(row["case"])
    wrong = set()
    known = set()
    for side, backend in row["backends"].items():
        value = backend["value"]
        if value[0] != "ok":
            continue
        if expected is not None and (
            match := re.fullmatch(r"Integer\((-?\d+)\)", value[1])
        ):
            known.add(side)
            if int(match[1]) != expected:
                wrong.add(side)
            continue
        proof = backend["proof"]
        if isinstance(proof, dict):
            if proof["kind"] == "refuted":
                # Before 853c38e63 the obligation rejected allowed rational
                # approximations even without an explicit tolerance.
                if (
                    legacy_nsimplify
                    and row["case"]["op"] == "@nsimplify"
                    and proof.get("obligation") == "simplify-equivalence"
                ):
                    continue
                known.add(side)
                wrong.add(side)
            elif proof["kind"] == "proven-by-exact-check":
                known.add(side)
    return known, wrong


def _unresolved(label, row, known, wrong):
    # Exact local certificates are not necessarily proofs of equivalence.
    # Retain a disagreement the operation-specific classifier could not close.
    if label == "unresolved-value-or-form":
        return True
    available = {side for side, backend in row["backends"].items() if concrete(backend)}
    different = len({tuple(row["backends"][b]["value"]) for b in available}) > 1
    return (
        (different or bool(wrong))
        and bool(available - known)
        and label
        not in {
            "same-rendering",
            "proved-equivalent",
            "definition-equivalent",
            "constructor-form-variation",
            "rounding-equivalent",
            "method-list-variation",
            "assumptions-abstention",
            "rendering-disagreement",
            "outside-mathematical-domain",
        }
    )


def _tally(counts, op, row, *, legacy_nsimplify=False):
    known, wrong = verdicts(row, legacy_nsimplify=legacy_nsimplify)
    counts["refuted"] += bool(wrong)
    counts["sympy_bela"] += bool(wrong & {"native", "dialect"})
    counts["sympy"] += "reference" in wrong
    label = classify(op, row["backends"])
    counts["rendering"] += label == "rendering-disagreement"
    counts["abstention"] += label == "assumptions-abstention"
    counts["outside-domain"] += label == "outside-mathematical-domain"
    counts["unresolved"] += _unresolved(label, row, known, wrong)
    counts["dispatch"] += any(not concrete(r) for r in row["backends"].values())


def unresolved_replay_rows(paths):
    from just.fuzzing._fuzz_adversarial_corpus import latest_replay_rows

    for row in latest_replay_rows(paths):
        c = row["case"]
        op = c.get("slice", c["op"].removeprefix("@"))
        if _unresolved(classify(op, row["backends"]), row, *verdicts(row)):
            yield row


def summarize_exact_replays(paths):
    """Use the last whole observation per descriptor, not per operation.

    These are full replay ledgers, not sparse generated ledgers. In
    particular, never mix a certificate from an older result with newer
    renderings or silently substitute an entire operation's subset replay.
    """
    from just.fuzzing._fuzz_adversarial_corpus import latest_replay_rows

    groups = defaultdict(Counter)
    for row in latest_replay_rows(paths):
        c = row["case"]
        op = c.get("slice", c["op"].removeprefix("@"))
        counts = groups[op]
        counts["cases"] += 1
        _tally(counts, op, row)
    return groups


def summarize(
    paths, *, legacy_nsimplify=False, replace_rows=False, portable_rubi=False
):
    if portable_rubi:
        from just.fuzzing._fuzz_saved_rubi import refinements
    groups = defaultdict(Counter)
    snapshots = {p: json.loads(p.read_text(encoding="utf-8")) for p in paths}
    summaries = {p: snapshot["rows"] for p, snapshot in snapshots.items()}
    owners = {}
    for path, rows in summaries.items():
        for key, counts in rows.items():
            if replace_rows and (previous := owners.get(key)) is not None:
                # A subset retry is not a replacement for a complete slice.
                # Different seeds or offsets also select different inputs.
                fields = ("seed", "offset", "per_family")
                old, new = snapshots[previous], snapshots[path]
                if (
                    any(
                        field not in old or old[field] != new.get(field)
                        for field in fields
                    )
                    or sum(counts.values()) != new["per_family"]
                    or sum(summaries[previous][key].values()) != old["per_family"]
                ):
                    raise ValueError(
                        f"cannot replace {key}: {previous} and {path} are not complete matching slices"
                    )
            owners[key] = path
    for path, summary in summaries.items():
        if replace_rows:
            summary = {key: row for key, row in summary.items() if owners[key] == path}
        for key, counts in summary.items():
            groups[key.split("/")[0]]["cases"] += sum(counts.values())
        with path.with_suffix(".jsonl").open(encoding="utf-8") as ledger:
            for line in ledger:
                try:
                    row = json.loads(line)
                except json.JSONDecodeError:
                    # A running writer can expose an incomplete last record.
                    if not line.endswith("\n"):
                        break
                    raise
                case = row["case"]
                op = case.get("slice", case["op"].removeprefix("@"))
                if f"{op}/{case['grammar']}" not in summary:
                    continue
                counts = groups[op]
                if portable_rubi and op == "rubi_integrate":
                    for side, proof in refinements(row).items():
                        row["backends"][side]["proof"] = proof
                _tally(counts, op, row, legacy_nsimplify=legacy_nsimplify)
    return groups


def audit_distinct(path):
    """Regenerate complete seeded slices and count exact input descriptors."""
    from just.fuzzing._fuzz_adversarial import FAMILIES, FOCUSED_FAMILIES, OPS, case

    snapshot = json.loads(path.read_text(encoding="utf-8"))
    seed, start, size = (snapshot[k] for k in ("seed", "offset", "per_family"))
    for key, counts in sorted(snapshot["rows"].items()):
        op, family = key.rsplit("/", 1)
        if (
            op not in OPS
            or family not in (*FAMILIES, *FOCUSED_FAMILIES)
            or sum(counts.values()) != size
        ):
            raise ValueError(f"{path}: not a complete generated slice: {key}")
        distinct = set()
        for i in range(start, start + size):
            c = case(seed, i, op, family)
            distinct.add(
                json.dumps(
                    [c[k] for k in ("kind", "op", "desc", "arg")], sort_keys=True
                )
            )
        yield op, family, seed, size, len(distinct)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summaries", type=Path, nargs="+")
    parser.add_argument("--verified-fix", action="append", default=[], metavar="OP")
    parser.add_argument(
        "--legacy-nsimplify",
        action="store_true",
        help="discard withdrawn exact-identity refutations from runs before 853c38e63",
    )
    parser.add_argument(
        "--replace-rows",
        action="store_true",
        help="take the last complete replay of each operation/family row",
    )
    parser.add_argument(
        "--portable-rubi",
        action="store_true",
        help="check saved formal polynomial primitives with pinned constructors",
    )
    parser.add_argument(
        "--exact-replays",
        action="store_true",
        help="read full replay JSONL ledgers in chronological order, retaining the newest row per input",
    )
    parser.add_argument(
        "--audit-distinct",
        action="store_true",
        help="regenerate complete generated slices and count distinct descriptors, without dispatching them",
    )
    parser.add_argument(
        "--emit-unresolved",
        action="store_true",
        help="emit the unresolved rows from the exact replay table as JSONL",
    )
    parser.add_argument("--show-rendering-disagreements", action="store_true")
    parser.add_argument("--show-abstentions", action="store_true")
    parser.add_argument("--show-outside-domain", action="store_true")
    args = parser.parse_args()
    if args.emit_unresolved and not args.exact_replays:
        parser.error("--emit-unresolved requires --exact-replays")
    if args.audit_distinct:
        if (
            args.exact_replays
            or args.replace_rows
            or args.portable_rubi
            or args.legacy_nsimplify
        ):
            parser.error("--audit-distinct requires unmodified generated summaries")
        print("| Operation | Family | Seed | Draws | Distinct descriptors |")
        print("|---|---|---:|---:|---:|")
        for path in args.summaries:
            for op, family, seed, draws, distinct in audit_distinct(path):
                print(f"| `{op}` | `{family}` | {seed} | {draws:,} | {distinct:,} |")
        return
    if args.exact_replays and (
        args.replace_rows or args.portable_rubi or args.legacy_nsimplify
    ):
        parser.error("--exact-replays cannot use campaign snapshot options")
    if args.emit_unresolved:
        for row in unresolved_replay_rows(args.summaries):
            print(json.dumps(row))
        return
    columns = []
    if args.show_rendering_disagreements:
        columns.append(("Rendering disagreements", "rendering"))
    if args.show_abstentions:
        columns.append(("Abstentions", "abstention"))
    if args.show_outside_domain:
        columns.append(("Outside mathematical domain", "outside-domain"))
    extra = "".join(f" {label} |" for label, _ in columns)
    print(
        "| Operation | Cases | Refuted | bela wrong | SymPy wrong | Verified fixes | Unresolved | Dispatch/unavailable |"
        + extra
    )
    print("|---|---:|---:|---:|---:|---:|---:|---:|" + ("---:|" * len(columns)))
    groups = (
        summarize_exact_replays(args.summaries)
        if args.exact_replays
        else summarize(
            args.summaries,
            legacy_nsimplify=args.legacy_nsimplify,
            replace_rows=args.replace_rows,
            portable_rubi=args.portable_rubi,
        )
    )
    for op, counts in sorted(groups.items()):
        fields = [counts[k] for k in ("cases", "refuted", "sympy_bela", "sympy")]
        fields.extend(
            (args.verified_fix.count(op), counts["unresolved"], counts["dispatch"])
        )
        fields.extend(counts[key] for _, key in columns)
        print(f"| `{op}` | " + " | ".join(f"{n:,}" for n in fields) + " |")


if __name__ == "__main__":
    main()
