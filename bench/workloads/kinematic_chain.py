"""Synthetic stand-in for the robotics workload in sympy#28095.

A floating base (position and roll/pitch/yaw) carries a serial chain of
revolute joints. A target point is transformed into the end-effector frame and
projected: outputs are ``u = x/z``, ``v = y/z`` and the range ``sqrt(x²+y²+z²)``.

With the default 11 joints there are 20 inputs (3 base position, 3 base
angles, 11 joints, 3 target) and 3 outputs, the shape of the original
problem. Each rotation multiplies the written-out tree size by about 3, so the
tree grows exponentially with the number of joints while the DAG grows
linearly, which is the blowup the original problem hits.
"""

from __future__ import annotations

from workloads.backends import Backend


def _matmul(a, b):
    return [
        [a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] for j in range(3)]
        for i in range(3)
    ]


def _matvec(a, v):
    return [a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2] for i in range(3)]


def _rot(bk: Backend, axis: int, q):
    c, s = bk.cos(q), bk.sin(q)
    if axis == 0:
        return [[1, 0, 0], [0, c, -s], [0, s, c]]
    if axis == 1:
        return [[c, 0, s], [0, 1, 0], [-s, 0, c]]
    return [[c, -s, 0], [s, c, 0], [0, 0, 1]]


# Constant twist between joints, like a Denavit-Hartenberg alpha: a rotation by
# atan(4/3) about x, scaled by 5 so its entries are integers. It makes the
# rotation matrices dense, as in real arms.
_TWIST = [[5, 0, 0], [0, 3, -4], [0, 4, 3]]


def build(bk: Backend, joints: int = 11, twist_every: int = 2):
    """Return ``(inputs, outputs)`` for a chain with ``joints`` revolute joints.

    A twist follows every ``twist_every``-th joint (0 for none). The defaults
    give 20 inputs and about 5M tree operations, close to the original problem.
    """
    base = [bk.sym(f"p{i}") for i in range(3)]
    roll, pitch, yaw = (bk.sym(n) for n in ("roll", "pitch", "yaw"))
    qs = [bk.sym(f"q{i}") for i in range(joints)]
    target = [bk.sym(f"t{i}") for i in range(3)]

    r = _matmul(_matmul(_rot(bk, 2, yaw), _rot(bk, 1, pitch)), _rot(bk, 0, roll))
    p = list(base)
    for i, q in enumerate(qs):
        r = _matmul(r, _rot(bk, (i + 1) % 3, q))
        if twist_every and i % twist_every == 0:
            r = _matmul(r, _TWIST)
        link = [1 + i % 2, 0, i % 3]  # link offset in the joint frame
        p = [pi + di for pi, di in zip(p, _matvec(r, link))]

    # Target in the end-effector frame: R^T (t - p).
    rel = [ti - pi for ti, pi in zip(target, p)]
    rt = [[r[j][i] for j in range(3)] for i in range(3)]
    x, y, z = _matvec(rt, rel)
    inv_z = 1 / z
    outputs = [x * inv_z, y * inv_z, bk.sqrt(x * x + y * y + z * z)]
    return [*base, roll, pitch, yaw, *qs, *target], outputs
