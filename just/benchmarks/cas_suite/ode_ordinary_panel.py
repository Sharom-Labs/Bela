"""Select baseline jet refutations for the polynomial replay panels."""

import argparse
from pathlib import Path

from .ode_corpus import CACHE, load
from .ode_replay_matrix import indexed
from .ode_syntax import Constructor


def verify_panel(expected, evidence):
    """Demand an independent zero residual for every selected occurrence."""
    if not expected or expected.keys() != evidence.keys():
        raise ValueError("independent evidence does not cover the selected panel")
    failed = []
    for i, digest in sorted(expected.items()):
        row = evidence[i]
        if (
            row["source_sha256"] != digest
            or row["engine"] != "sympy_bela"
            or row.get("mode") == "native"
        ):
            raise ValueError(f"compatibility evidence identity mismatch: {i}")
        if row["verdict"] != "residual-zero":
            failed.append(f"{i}: {row['verdict']}")
    if failed:
        raise ValueError("polynomial panel failures: " + ", ".join(failed))


def main():
    import sympy as s

    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("baseline_matrix", type=Path)
    p.add_argument("baseline_compat", type=Path)
    p.add_argument("--cache", type=Path, default=CACHE)
    p.add_argument(
        "--group",
        choices=("unanchored-six", "unanchored-other", "explicit-anchor"),
        default="unanchored-six",
    )
    p.add_argument(
        "--check",
        type=Path,
        help="require a zero residual from each independent replay row",
    )
    args = p.parse_args()
    if s.__version__ != "1.14.0":
        p.error("requires SymPy 1.14.0")
    corpus = {row["id"]: row for row in load(args.cache)}
    candidates = indexed(args.baseline_compat, lambda row: (row["id"], row["engine"]))
    expected = {}
    for i, row in indexed(args.baseline_matrix, lambda row: row["id"]).items():
        if row["compat_form"] != "jet" or row["compat"]["verdict"] != "refuted":
            continue
        problem, answer = corpus[i], candidates[i, "sympy_bela"]
        if len({record["source_sha256"] for record in (row, problem, answer)}) != 1:
            p.error(f"source digest mismatch: {i}")
        operands, kwargs = Constructor(s).program(problem["source"])
        f = kwargs.get("func", operands[1] if len(operands) > 1 else None)
        if not getattr(f, "is_Function", False) or len(f.args) != 1:
            continue
        (x,) = f.args
        e = operands[0]
        e = e.lhs - e.rhs if isinstance(e, s.Equality) else e
        if e.free_symbols != {x} or not e.is_polynomial(x, f, f.diff(x), f.diff(x, 2)):
            continue
        eq = Constructor(s).candidate(answer["solve"]["candidate_srepr"])
        tail = eq.rhs.getO() if isinstance(eq, s.Equality) else None
        if tail is None or tail.point != (0,):
            continue
        depth = tail.getn()
        ics = kwargs.get("ics") or {}
        if args.group == "explicit-anchor":
            if kwargs.get("hint") != "2nd_power_series_ordinary" or depth not in (6, 8):
                continue
            if set(ics) != {f.subs(x, 0), f.diff(x).subs(x, 0)} or not all(
                v.is_Rational for v in ics.values()
            ):
                continue
        elif ics or (depth == 6) != (args.group == "unanchored-six"):
            continue
        expected[i] = row["source_sha256"]
    if args.check is None:
        print(",".join(map(str, sorted(expected))))
    else:
        try:
            verify_panel(expected, indexed(args.check, lambda row: row["id"]))
        except ValueError as exc:
            p.error(str(exc))
        print(f"{len(expected)} independently verified polynomial jets")


if __name__ == "__main__":
    main()
