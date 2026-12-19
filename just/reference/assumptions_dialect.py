# /// script
# requires-python = ">=3.11"
# dependencies = ["sympy==1.14.0"]
# ///
"""Compare every ask row of the Rust shadow report with pinned SymPy."""

import argparse
import json
from collections import Counter
from pathlib import Path

from sympy import And, Q, Symbol, __version__, ask
from sympy.assumptions.assume import global_assumptions

PROPERTIES = {
    "FiniteComplex": "complex",
    "FiniteReal": "real",
    "FiniteRealNonzero": "nonzero",
    "Zero": "zero",
    "PositiveFiniteReal": "positive",
    "NegativeFiniteReal": "negative",
    "Infinite": "infinite",
}


def replay(row):
    inputs = row["input"]
    x = Symbol(
        "shadow_x",
        **{PROPERTIES[f["property"]]: f["positive"] for f in inputs["symbol"]},
    )

    def facts(scope):
        for fact in inputs[scope]:
            atom = getattr(Q, PROPERTIES[fact["property"]])(x)
            yield atom if fact["positive"] else ~atom

    # The Rust corpus passes these same facts to the explicit context and to
    # nested queries. A standalone AssumptionsContext would only do the former.
    previous = global_assumptions.copy()
    global_assumptions.clear()
    try:
        global_assumptions.update(facts("global"))
        result = ask(getattr(Q, PROPERTIES[row["query"]])(x), And(*facts("local")))
    except ValueError as error:
        return "Error(" + json.dumps(str(error), ensure_ascii=False) + ")"
    finally:
        global_assumptions.clear()
        global_assumptions.update(previous)
    return "Unknown" if result is None else f"Truth({str(result).lower()})"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    if __version__ != "1.14.0":
        raise RuntimeError(f"expected SymPy 1.14.0, got {__version__}")
    counts = Counter()
    for line in args.report.read_text(encoding="utf-8").splitlines():
        row = json.loads(line)
        if row["path"] != "ask":
            continue
        expected = replay(row)
        actual = row["dialect"]
        expected_kind = "Value" if expected.startswith("Error(") else None
        if expected == actual and expected_kind == row["dialect_exception"]:
            counts["Agreement"] += 1
        else:
            both_errors = all(
                value.startswith("Error(") for value in (expected, actual)
            )
            counts["ExceptionMismatch" if both_errors else "OutcomeMismatch"] += 1
            print(json.dumps({"upstream": expected, **row}))
    print(f"SymPy {__version__} dialect comparison: {dict(sorted(counts.items()))}")
    return int(counts != Counter(Agreement=3682))


if __name__ == "__main__":
    raise SystemExit(main())
