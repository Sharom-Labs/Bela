# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Import positively certified historical rows (trusted repository artifacts)."""

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DATA = ROOT / "tests/py/guards/data/hunt"
# Prefer the campaign's final artifacts over intermediate/rollback trials.
HUNTS = {
    "solve": ("hard", "final-solve fixed-solve-controls"),
    "limit": ("hard", "final-limit fixed-limit-controls"),
    "calculus": (2, "hard-fixed fixed-controls"),
    "assumption": (3, "final-baseline final-hard final-controls"),
    "matrix": (4, "fixed-baseline fixed-hard fixed-stress final-qr recheck-controls"),
    "sum": (5, "final-baseline final-hard final-controls"),
    "numeric": (6, "fixed fixed-controls controls-final"),
    "simplify": (7, "fixed controls-fixed"),
    "poly": (8, "fixed controls-fixed adoptions-fixed"),
    "series": (9, "fixed fixed-controls"),
    "exact_matrix": (10, "fixed zero-fixed deadline-recheck"),
    "discrete": (11, "fixed"),
    "special_stats": (12, "fixed"),
    "geometry_physics": (13, "fixed"),
    "recurrence_pde_sets": (14, "fixed"),
}
POSITIVE = {"checked", "exact", "enclosed", "pass", "expected-error"}
LEGACY_BACKEND = "symrs"  # Wire tag in frozen certificate identities.


def dumps(x):
    return json.dumps(x, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def identifier(family, case, backend):
    return hashlib.sha256(dumps([family, case, backend]).encode()).hexdigest()[:20]


def rows(path):
    with path.open(encoding="utf-8") as file:
        for line in file:
            if line.strip():
                yield json.loads(line)


def read_hunt(path, family):
    for row in rows(path):
        for backend in (
            ("sympy_bela", "dialect") if family == "assumption" else ("sympy_bela",)
        ):
            verdict = row.get(
                backend, row.get(LEGACY_BACKEND, {}) if backend == "sympy_bela" else {}
            )
            status = next(
                (verdict[k] for k in ("status", "verdict", "outcome") if k in verdict),
                None,
            )
            if status not in POSITIVE:
                continue
            case = row.get("descriptor", row.get("case"))
            if family == "solve" and case is None:
                # Focused controls have no serialized Case; the id names its constructor.
                case = {"control": row["id"], "fn": row["op"], "eq": row["eq"]}
            if family == "limit" and isinstance(case, str):
                case = {
                    "id": case,
                    "f": row["input"],
                    "op": row["op"],
                    "point": row["point"],
                    "side": row["side"],
                    "n": row["order"],
                    "source": row["source"],
                }
            why = next(
                (
                    verdict[k]
                    for k in ("certificate", "proof", "evidence", "detail")
                    if k in verdict
                ),
                "",
            )
            # Keep the stable certificate ID input. The Python module was
            # renamed, not the backend label in existing certificates.
            yield (
                case,
                LEGACY_BACKEND if backend == "sympy_bela" else backend,
                status,
                why,
            )


def read_adversarial(path):
    for row in rows(path):
        for backend in ("native", "dialect"):
            result = row.get("backends", {}).get(backend, {})
            proof = result.get("proof")
            if (
                isinstance(proof, dict)
                and proof.get("kind") == "proven-by-exact-check"
                and result.get("value", [])[:1] == ["ok"]
            ):
                yield row["case"], backend, proof["kind"], proof.get("obligation", "")


def append(family, sources):
    dest = DATA / f"{family}.jsonl"
    seen = {r["id"] for r in rows(dest)} if dest.exists() else set()
    strata = Counter()
    added = 0
    with dest.open("a", encoding="utf-8", newline="\n") as file:
        for path, records in sources:
            for case, backend, status, why in records:
                key = identifier(family, case, backend)
                if key in seen:
                    continue
                seen.add(key)
                label = [
                    backend,
                    case.get("op", case.get("fn")),
                    case.get("family"),
                    status,
                ]
                stratum = dumps(label)
                gate = (
                    strata[stratum] == 0
                    or "control" in path.stem
                    or "adoption" in path.stem
                )
                strata[stratum] += 1
                file.write(
                    dumps(
                        {
                            "id": key,
                            "case": case,
                            "backend": backend,
                            "status": status,
                            "certificate": why,
                            "gate": gate,
                            "source": f"{path.parent.name}/{path.name}",
                        }
                    )
                    + "\n"
                )
                added += 1
    print(f"{family}: {added} appended")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--target", type=Path, default=ROOT / "target")
    p.add_argument("--adversarial", type=Path, action="append", default=[])
    p.add_argument("--only", choices=(*HUNTS, "adversarial"))
    args = p.parse_args()
    for family, (hunt, names) in HUNTS.items():
        if args.only not in (None, family):
            continue
        root = args.target / ("hunt-hard" if hunt == "hard" else f"hunt-hard-{hunt}")
        paths = [root / f"{name}.jsonl" for name in names.split()]
        append(family, [(path, read_hunt(path, family)) for path in paths])
    if args.adversarial and args.only in (None, "adversarial"):
        paths = [
            path for root in args.adversarial for path in sorted(root.glob("*.jsonl"))
        ]
        append("adversarial", [(path, read_adversarial(path)) for path in paths])


if __name__ == "__main__":
    main()
