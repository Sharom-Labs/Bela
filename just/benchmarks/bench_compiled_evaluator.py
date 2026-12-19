# /// script
# dependencies = ["numpy==2.5.4", "sympy==1.14.0"]
# ///
"""Python baselines for the compiled residual + Jacobian benchmark."""

import math
import platform
import statistics
import timeit

import numpy as np
import sympy as sp

N = 16_384


def hand(x, y):
    u = x + y
    ey = math.exp(y)
    d = 2.0 * u + math.cos(u)
    return u * u + math.sin(u), x * u + ey, d, d, u + x, x + ey


def hand_batch(xs, ys):
    a, b, c, d, e, f = [], [], [], [], [], []
    for x, y in zip(xs, ys, strict=True):
        aa, bb, cc, dd, ee, ff = hand(x, y)
        a.append(aa)
        b.append(bb)
        c.append(cc)
        d.append(dd)
        e.append(ee)
        f.append(ff)
    return a, b, c, d, e, f


def sample(run, reps):
    timeit.timeit(run, number=reps)  # warm a full sample
    return statistics.median(timeit.repeat(run, number=reps, repeat=9)) / reps


def main():
    x, y = sp.symbols("x y")
    u = x + y
    residuals = sp.Matrix([u**2 + sp.sin(u), x * u + sp.exp(y)])
    roots = list(residuals) + list(residuals.jacobian([x, y]))

    def build():
        return sp.lambdify((x, y), roots, modules="numpy", cse=True)

    compiled = build()
    xs = [i % 127 / 64.0 - 1.0 for i in range(N)]
    ys = [i % 109 / 64.0 - 0.75 for i in range(N)]
    xarr, yarr = np.array(xs), np.array(ys)
    np.testing.assert_allclose(
        compiled(xarr, yarr), hand_batch(xs, ys), rtol=2e-12, atol=2e-12
    )
    np.testing.assert_allclose(
        compiled(0.25, 0.375), hand(0.25, 0.375), rtol=2e-12, atol=2e-12
    )
    print(
        f"{platform.python_implementation()} {platform.python_version()}, NumPy {np.__version__}, SymPy {sp.__version__}"
    )
    print(f"NumPy lambdify setup: {sample(build, 60) * 1e3:.3f} ms")
    print(f"NumPy scalar: {sample(lambda: compiled(0.25, 0.375), 30_000) * 1e9:.1f} ns")
    print(f"Python scalar: {sample(lambda: hand(0.25, 0.375), 150_000) * 1e9:.1f} ns")
    print(f"NumPy batch: {sample(lambda: compiled(xarr, yarr), 256) * 1e6:.1f} us")
    print(f"Python batch: {sample(lambda: hand_batch(xs, ys), 12) * 1e6:.1f} us")


JOINTS = 12
ROBOT_POINTS = 1024


def robot_point(i, j):
    return ((i * (2 * j + 1) + 7 * j) % 127) / 128.0 - 0.5


def robot_hand(q):
    xs, ys = [], []
    angle = 0.0
    for j, value in enumerate(q):
        angle += value
        length = (8 + j) / 16.0
        xs.append(length * math.cos(angle))
        ys.append(length * math.sin(angle))
    out = [0.0] * (JOINTS * (JOINTS + 1))
    for k in range(2, JOINTS + 1, 2):
        cx = cy = 0.0
        for j in range(k - 1, -1, -1):
            cx += xs[j]
            cy += ys[j]
            out[JOINTS + (k - 2) * JOINTS + j] = -cy
            out[JOINTS + (k - 1) * JOINTS + j] = cx
        out[k - 2], out[k - 1] = cx, cy
    return out


def robot():
    q = sp.symbols(f"q:{JOINTS}")
    angles = [sp.Add(*q[: j + 1]) for j in range(JOINTS)]
    xs = [sp.Rational(8 + j, 16) * sp.cos(angle) for j, angle in enumerate(angles)]
    ys = [sp.Rational(8 + j, 16) * sp.sin(angle) for j, angle in enumerate(angles)]
    markers = sp.Matrix(
        [sp.Add(*col[:k]) for k in range(2, JOINTS + 1, 2) for col in (xs, ys)]
    )
    roots = list(markers) + list(markers.jacobian(q))
    compiled = sp.lambdify(q, roots, modules="numpy", cse=True)
    points = [
        tuple(robot_point(i, j) for j in range(JOINTS)) for i in range(ROBOT_POINTS)
    ]
    cols = np.array(points).T.copy()

    def numpy_batch():
        # Materialize all output columns, including scalar structural zeros.
        # The Rust and Python loops also write the full dense result.
        out = np.empty((len(roots), ROBOT_POINTS))
        for row, value in zip(out, compiled(*cols), strict=True):
            row[:] = value
        return out

    def python_batch():
        return list(zip(*(robot_hand(p) for p in points), strict=True))

    np.testing.assert_allclose(numpy_batch(), python_batch(), atol=2e-12, rtol=2e-12)
    for point in points:
        np.testing.assert_allclose(
            compiled(*point), robot_hand(point), atol=2e-12, rtol=2e-12
        )
    point = points[5]
    print(f"robot NumPy scalar: {sample(lambda: compiled(*point), 2000) * 1e9:.1f} ns")
    print(
        f"robot Python scalar: {sample(lambda: robot_hand(point), 3000) * 1e9:.1f} ns"
    )
    print(f"robot NumPy batch: {sample(numpy_batch, 64) * 1e6:.1f} us")
    print(f"robot Python batch: {sample(python_batch, 12) * 1e6:.1f} us")


if __name__ == "__main__":
    main()
    robot()
