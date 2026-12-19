"""Build the kinematic-chain workload on each backend and report size and time.

Usage: uv run bench/kinematic.py [--joints N ...] [--backends sympy_bela,sympy]
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from workloads import backends, kinematic_chain


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--joints", type=int, nargs="+", default=[11])
    ap.add_argument("--backends", default="sympy_bela,sympy")
    args = ap.parse_args()

    from sympy_bela._sympy import from_sympy
    from sympy_bela._engine import stats

    for joints in args.joints:
        for name in args.backends.split(","):
            bk = backends.ALL[name]()
            t = time.perf_counter()
            inputs, outputs = kinematic_chain.build(bk, joints)
            dt = time.perf_counter() - t
            # Measure size with sympy_bela's DAG-aware stats on every backend.
            sym_out = (
                outputs
                if name == "sympy_bela"
                else from_sympy(outputs)
                if name == "sympy"
                else None
            )
            size = ""
            if sym_out is not None:
                st = stats(sym_out)
                by_op: dict[str, int] = {}
                for (op, _arity), (_dag, tree) in st["ops"].items():
                    by_op[op] = by_op.get(op, 0) + tree
                size = (
                    f"dag nodes {st['dag_nodes']:>8,}  dag ops {st['dag_ops']:>8,}  "
                    f"tree ops {st['tree_ops']:>14,}  tree nodes by op {by_op}"
                )
            print(
                f"{name:9} joints={joints:3}  inputs={len(inputs)}  build {dt * 1e3:10.2f} ms  {size}"
            )


if __name__ == "__main__":
    main()
