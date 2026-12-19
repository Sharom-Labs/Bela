"""Join the archived MR 11 refutation IDs to the new independent evidence."""

import argparse
import json
from collections import Counter
from hashlib import sha256
from pathlib import Path


def indexed(path, key):
    records = {}
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            row = json.loads(line)
            item = key(row)
            if item in records:
                raise ValueError(f"{path}: duplicate row {item}")
            records[item] = row
    return records


def candidate_digest(row):
    """Bind a verdict to the exact returned candidate, not only its input."""
    solve = row["solve"]
    if not solve.get("returned"):
        return None
    return sha256(solve["candidate_srepr"].encode("utf-8")).hexdigest()


def join(review, compat, native, compat_check, native_check):
    ids = {int(row) for row, verdict in review.items() if verdict == "refuted"}
    pairs = {(i, engine) for i in ids for engine in ("sympy_bela", "sympy")}
    key = lambda row: (row["id"], row["engine"])
    compat, compat_check = (indexed(p, key) for p in (compat, compat_check))
    native, native_check = (indexed(p, key) for p in (native, native_check))
    if compat.keys() != pairs or compat_check.keys() != pairs:
        raise ValueError(
            "compatibility or reference replay does not cover the review cohort"
        )
    if native.keys() != native_check.keys() or native.keys() != {
        (i, "sympy_bela") for i in ids
    }:
        raise ValueError("native replay does not cover the review cohort")
    for i in sorted(ids):
        rs, sp, rn = [(i, "sympy_bela"), (i, "sympy"), (i, "sympy_bela")]
        records = [compat[rs], compat[sp], native[rn]]
        checks = [compat_check[rs], compat_check[sp], native_check[rn]]
        if len({r["source_sha256"] for r in records + checks}) != 1:
            raise ValueError(f"source mismatch on row {i}")
        rs, sp, rn = records
        expected_modes = (None, None, "native")
        if any(
            record.get("mode") != mode or check.get("mode") != mode
            for record, check, mode in zip(records, checks, expected_modes, strict=True)
        ):
            raise ValueError(f"solve/check dialect mismatch on row {i}")
        if any(
            "candidate_sha256" not in check
            or check["candidate_sha256"] != candidate_digest(record)
            for record, check in zip(records, checks, strict=True)
        ):
            raise ValueError(f"candidate digest missing or mismatched on row {i}")
        match = (
            rs["solve"]["candidate_srepr"] == sp["solve"]["candidate_srepr"]
            if rs["solve"].get("returned") and sp["solve"].get("returned")
            else None
        )
        form = "jet" if rs["solve"].get("formal_series") else "non-jet"
        yield {
            "id": i,
            "source_sha256": rs["source_sha256"],
            "class": rs["class"],
            "compat_form": form,
            "compat_matches_pinned_srepr": match,
            **dict(zip(("compat", "reference", "native"), checks, strict=True)),
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("review", "compat", "native", "compat_check", "native_check"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    rows = list(
        join(
            json.loads(args.review.read_text()),
            args.compat,
            args.native,
            args.compat_check,
            args.native_check,
        )
    )
    with args.out.open("w", encoding="utf-8") as out:
        for row in rows:
            out.write(json.dumps(row) + "\n")
    for mode in ("compat", "reference", "native"):
        print(mode, sorted(Counter(r[mode]["verdict"] for r in rows).items()))
    print(
        "compatibility strata",
        sorted(
            Counter(
                (
                    r["compat_form"],
                    r["compat"]["verdict"],
                    str(r["compat_matches_pinned_srepr"]),
                )
                for r in rows
            ).items()
        ),
    )


if __name__ == "__main__":
    main()
