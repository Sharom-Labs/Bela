"""Structural class-fact CNF benchmark; invoke through ``just slots -n 1``.

Use the selected interpreter's real package. For 1.14 start with counts 2,4,6:
old eager composite expansion is exponential. Larger counts are opt-in.
Every schema is converted, counted and canonically hashed (no early all()).
"""

import argparse
import hashlib
import importlib
import json
import os
import sys
import time


def measure(library, family, n):
    registry = importlib.import_module(
        library.__name__ + ".assumptions.sathandlers"
    ).class_fact_registry
    cnf = importlib.import_module(library.__name__ + ".assumptions.cnf").CNF
    args = [library.Dummy(f"v{i}") for i in range(n)]
    expr = getattr(library, family)(*args)
    indices = {arg: i for i, arg in enumerate(args)}
    indices[expr] = n
    start = time.perf_counter()
    formulas = registry(expr)
    generated = time.perf_counter() - start
    start = time.perf_counter()
    data = []
    for formula in formulas:
        clauses = cnf.to_CNF(formula).clauses
        data.append(
            sorted(
                sorted(
                    (lit.lit.function.name, indices[lit.lit.arguments[0]], lit.is_Not)
                    for lit in clause
                )
                for clause in clauses
            )
        )
    converted = time.perf_counter() - start
    data.sort()
    return {
        "family": family,
        "n": n,
        "fact_count": len(data),
        "clause_counts": sorted(map(len, data)),
        "literal_count": sum(len(c) for schema in data for c in schema),
        "canonical_sha256": hashlib.sha256(
            json.dumps(data, sort_keys=True).encode()
        ).hexdigest(),
        "generation_seconds": generated,
        "conversion_seconds": converted,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", choices=["sympy_bela", "sympy"], default="sympy_bela")
    parser.add_argument("--add-counts", default="2,4,6")
    parser.add_argument("--mul-counts", default="2,4,6")
    args = parser.parse_args()
    if os.environ.get("BELA_SLOTS") != "1":
        parser.error("run with an actual one-slot reservation: just slots -n 1 -- ...")
    library = importlib.import_module(args.library)
    record = {
        "library": library.__file__,
        "version": library.__version__,
        "python": sys.executable,
        "rows": [],
    }
    for family, counts in [("Add", args.add_counts), ("Mul", args.mul_counts)]:
        for n in map(int, counts.split(",")):
            if n < 2:
                parser.error("independent-argument counts must be >= 2")
            record["rows"].append(measure(library, family, n))
    print(json.dumps(record, indent=2))


if __name__ == "__main__":
    main()
