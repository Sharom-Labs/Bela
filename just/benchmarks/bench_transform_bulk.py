"""Bulk transform application against per-element loops.

Symbolic: `T * points` against `[T(p) for p in points]`, and a chain
`T3 * T2 * T1 * points` against applying the three transforms to each
point. Numeric: one call `f(points=cloud)` of `T.numeric_function()`
against calling it once per point. Results are compared before timing
counts. Medians of CPU time, so an unrelated gate does not inflate them.
Blocking: each bulk path must beat its per-element loop.
"""

import argparse
import statistics
import time

import numpy as np


def median_ms(run, repeat):
    def once():
        start = time.process_time_ns()
        run()
        return time.process_time_ns() - start

    once()
    return statistics.median(once() for _ in range(repeat)) / 1e6


def cases(size, cloud_size):
    import sympy_bela as v
    from sympy_bela.sympy import Symbol, pi

    theta = Symbol("theta")
    z = v.Vector(0, 0, 1)
    turn = v.Rotation.axis_angle(z, theta)
    pose = v.RigidTransform(rotation=turn, translation=v.Vector(1, 2, 3))
    points = [v.Point(i, 2 * i + 1, 3 - i) for i in range(size)]
    t1 = v.RigidTransform.translation(v.Vector(1, 0, 0))
    t2 = v.Rotation.axis_angle(v.Vector(1, 1, 0), pi / 3)
    t3 = v.Scaling((2, 3, 1))
    f = (t3 * t2 * pose).numeric_function(theta)
    cloud = np.random.default_rng(421).random((cloud_size, 3))

    def each_symbolic():
        return [pose(p) for p in points]

    def each_chain():
        return [t3(t2(t1(p))) for p in points]

    def each_numeric():
        return np.array([f(0.3, points=row) for row in cloud])

    assert pose * points == each_symbolic()
    chain = t3 * t2 * t1 * points
    for a, b in zip(chain, each_chain()):
        assert np.allclose(
            [float(x) for x in a.coordinates()], [float(x) for x in b.coordinates()]
        )
    assert np.allclose(f(0.3, points=cloud), each_numeric())
    return [
        ("symbolic pose", lambda: pose * points, each_symbolic, size),
        ("symbolic chain", lambda: t3 * t2 * t1 * points, each_chain, size),
        ("numeric chain", lambda: f(0.3, points=cloud), each_numeric, cloud_size),
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--size", type=int, default=200)
    parser.add_argument("--cloud", type=int, default=2000)
    parser.add_argument("--repeat", type=int, default=5)
    args = parser.parse_args()
    if min(args.size, args.cloud, args.repeat) < 1:
        parser.error("--size, --cloud and --repeat must be positive")
    slower = []
    for name, bulk, each, n in cases(args.size, args.cloud):
        fast, slow = median_ms(bulk, args.repeat), median_ms(each, args.repeat)
        print(
            f"{name} ({n} points): bulk {fast:.2f} ms; per element {slow:.2f} ms "
            f"({slow / fast:.1f}x)"
        )
        if fast >= slow:
            slower.append(name)
    if slower:
        raise SystemExit(f"bulk application not faster: {', '.join(slower)}")


if __name__ == "__main__":
    main()
