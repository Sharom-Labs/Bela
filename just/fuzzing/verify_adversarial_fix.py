"""Verify that a replay has exact post-fix proofs for each original bad case."""

import argparse
import json
from pathlib import Path


def ledger(path):
    out = {}
    with path.open(encoding="utf-8") as rows:
        for line in rows:
            row = json.loads(line)
            c = row["case"]
            key = json.dumps(c, sort_keys=True)
            if key in out:
                raise ValueError(f"duplicate case in {path}: {key}")
            out[key] = row["backends"]
    return out


def kind(row):
    proof = row.get("proof")
    return proof.get("kind") if isinstance(proof, dict) else None


def verify(before, after):
    required = 0
    for key, backends in ledger(before).items():
        if not any(kind(backends[b]) == "refuted" for b in ("native", "dialect")):
            continue
        required += 1
        result = after.get(key)
        if result is None or not all(
            result[b]["value"][0] == "ok" and kind(result[b]) == "proven-by-exact-check"
            for b in ("native", "dialect")
        ):
            raise ValueError(f"post-fix value not proved: {key}")
    if not required:
        raise ValueError("no bela refutation to verify")
    return required


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    print(
        f"Proved both bela interfaces on {verify(args.before, ledger(args.after))} formerly refuted cases."
    )


if __name__ == "__main__":
    main()
