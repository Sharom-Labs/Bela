"""A blocking budget for the Jacobian of a chain of planar ray bounces.

The same exact rational unit normals and symbolic initial direction go to
both engines. Compare all entries against an independent rational matrix
product before timing can count. Report medians of fresh symbolic inputs,
using CPU time so an unrelated gate does not inflate the ratio.
"""

import argparse
import statistics
import time
from fractions import Fraction

NORMALS = ((1, 2, 2), (2, -1, 2), (-2, 2, 1), (2, 2, -1))


def expected(n):
    matrix = [[Fraction(i == j) for j in range(3)] for i in range(3)]
    for step in range(n):
        direction = [Fraction(x, 3) for x in NORMALS[step % len(NORMALS)]]
        projection = [
            sum(direction[k] * matrix[k][j] for k in range(3)) for j in range(3)
        ]
        matrix = [
            [matrix[i][j] - 2 * direction[i] * projection[j] for j in range(3)]
            for i in range(3)
        ]
    return tuple(x for row in matrix for x in row)


def bela_workload(n):
    import sympy_bela as v
    import sympy_bela.sympy as s

    normals = [v.Vector(*(s.Rational(x, 3) for x in row)) for row in NORMALS]
    domain = s.Reals**3

    def run(key):
        initial = v.Symbol(f"ray{key}", domain=domain)
        direction = initial
        for i in range(n):
            normal = normals[i % len(normals)]
            direction = direction - 2 * normal.dot(direction) * normal
        entries = direction.expand("components").components()
        return s.Matrix(entries).jacobian(initial.components()).applyfunc(s.expand)

    return run


def sympy_workload(n):
    import sympy as s

    normals = [s.Matrix([s.Rational(x, 3) for x in row]) for row in NORMALS]

    def run(key):
        initial = s.symbols(f"ray{key}_0:3", real=True)
        direction = s.Matrix(initial)
        for i in range(n):
            normal = normals[i % len(normals)]
            direction = direction - 2 * normal.dot(direction) * normal
        return direction.jacobian(initial).applyfunc(s.expand)

    return run


def measure(run, answer, repeat):
    def one(key):
        start = time.process_time_ns()
        result = run(key)
        elapsed = time.process_time_ns() - start
        values = tuple(Fraction(str(x)) for x in result)
        if values != answer:
            raise AssertionError(f"wrong ray-bounce Jacobian: {values!r}")
        return elapsed

    one("warmup")
    return statistics.median(one(i) for i in range(repeat))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bounces", type=int, default=8)
    parser.add_argument("--repeat", type=int, default=7)
    args = parser.parse_args()
    if min(args.bounces, args.repeat) < 1:
        parser.error("--bounces and --repeat must be positive")
    answer = expected(args.bounces)
    native = measure(bela_workload(args.bounces), answer, args.repeat)
    sympy = measure(sympy_workload(args.bounces), answer, args.repeat)
    print(
        f"{args.bounces} bounces: bela {native / 1e6:.2f} ms; SymPy {sympy / 1e6:.2f} ms ({native / sympy:.3f}×)"
    )
    if native >= sympy:
        raise SystemExit(
            "vector budget exceeded: the native Jacobian must beat the SymPy matrix Jacobian"
        )


if __name__ == "__main__":
    main()
