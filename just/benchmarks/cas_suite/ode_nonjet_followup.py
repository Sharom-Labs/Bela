"""Summarize a digest-matched follow-up of the refuted non-jet cohort."""

import argparse
from collections import Counter
from pathlib import Path

from .ode_replay_matrix import indexed


def compare(baseline, replay, *, native=False):
    expected = {
        i: row
        for i, row in baseline.items()
        if row["compat_form"] == "non-jet" and row["compat"]["verdict"] == "refuted"
    }
    if not expected or expected.keys() != replay.keys():
        raise ValueError("follow-up does not cover the non-jet cohort")
    column = "native" if native else "compat"
    result = Counter()
    for i, row in replay.items():
        before = expected[i]
        if (
            row["source_sha256"] != before["source_sha256"]
            or row["engine"] != "sympy_bela"
            or row.get("mode") != ("native" if native else None)
        ):
            raise ValueError(f"follow-up identity mismatch on row {i}")
        result[before[column]["verdict"], row["verdict"]] += 1
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("followup", type=Path)
    parser.add_argument("--native", action="store_true")
    args = parser.parse_args()

    def key(row):
        return row["id"]

    transitions = compare(
        indexed(args.baseline, key), indexed(args.followup, key), native=args.native
    )
    for (before, after), count in sorted(transitions.items()):
        print(f"{before}\t{after}\t{count}")


if __name__ == "__main__":
    main()
