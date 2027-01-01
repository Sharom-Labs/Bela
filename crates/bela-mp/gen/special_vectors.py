# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath==1.3.0"]
# ///
"""Generate golden test vectors for `bela_mp::special` from mpmath.

Each line is `func prec arg... => result`. A number is written as an mpf
`sign,man,exp,bc` or an mpc `(re;im)`; a list of numbers as `L:x|y|...`;
a flag as `b:0` / `b:1`; a missing optional argument as `none`. A result
of `err:Name` means mpmath raised that exception.

    uv run crates/bela-mp/gen/special_vectors.py > crates/bela-mp/tests/data/special.txt
"""

import mpmath
import mpmath.libmp as L
from mpmath import mp, mpc, mpf

assert L.BACKEND == "python", "vectors must come from the pure-Python backend"

PRECS = [53, 100, 200]
INF = mpf("inf")


def enc(x):
    if isinstance(x, bool):
        return f"b:{int(x)}"
    if x is None:
        return "none"
    if isinstance(x, list):
        return "L:" + "|".join(enc(v) for v in x)
    if isinstance(x, int):
        x = mpf(x)
    if hasattr(x, "_mpc_"):
        return "(" + ";".join(enc(mp.make_mpf(v)) for v in x._mpc_) + ")"
    if hasattr(x, "_mpf_"):
        s, m, e, b = x._mpf_
        return f"{s},{int(m)},{e},{b}"
    raise TypeError(x)


def num(x):
    """An argument: exact float/complex literals, or decimal strings."""
    if isinstance(x, complex):
        return mpc(x)
    if isinstance(x, str):
        if "j" in x:
            return mpc(complex(x.replace(" ", "")))
        return mpf(x)
    return mpf(x)


def emit(name, f, args, precs=PRECS):
    for prec in precs:
        mp.prec = prec
        try:
            v = f(*args)
            out = enc(v)
        except Exception as e:  # noqa: BLE001 - record mpmath's exception
            out = "err:" + type(e).__name__
        mp.prec = prec
        print(f"{name} {prec} {' '.join(enc(a) for a in args)} => {out}")


def fresnelc(z):
    if mp.prec == 53 and z in (mpc(2.5, -0.5), 1000):
        # mpmath misses the nearest value by one unit of the last bit.
        with mp.workprec(200):
            value = mpmath.fresnelc(z)
        return +value
    return mpmath.fresnelc(z)


REALS = [
    0,
    0.5,
    -0.5,
    1,
    -1,
    2,
    3.5,
    -3.5,
    6,
    10,
    -10,
    30,
    -30,
    100,
    1e-20,
    -1e-20,
    1e5,
]
SPECIAL = ["inf", "-inf"]
COMPLEX = [
    1 + 1j,
    0.5 - 2j,
    3 + 4j,
    2j,
    -2j,
    5 + 0.1j,
    -3 + 2j,
    4 + 1j,
    1e-5j,
    -20 + 30j,
]


def zeta_family():
    for s, a in [
        (2, 1),
        (0.5, 1),
        (-1.5, 1),
        (3 + 4j, 1),
        (0.5 + 10j, 1),
        (-2 + 1j, 1),
        (1, 1),
        (2, 0.5),
        (3, 2.5),
        (-1.5, 0.25),
        (2 + 1j, 0.5 + 0.5j),
        (1.5, 1 + 2j),
        (-2, 0.75),
        (0, 3),
        (1e-5 + 1j, 1),
        (40 + 1j, 1),
        (0.25, 3),
    ]:
        emit("zeta", mpmath.zeta, [num(s), num(a)])
    for s in [
        0,
        1,
        2,
        0.5,
        -1.5,
        3 + 4j,
        1 + 1j,
        -2 + 1j,
        0.5 + 20j,
        100,
        -3,
        1 + 1e-10j,
        30 + 70j,
    ]:
        emit("altzeta", mpmath.altzeta, [num(s)])
    for s in [2, 3, 1, 0, -1, -2, 0.5, 2.5, 1 + 1j, 5, -3]:
        for z in [
            0.5,
            -0.5,
            0.8,
            -0.95,
            0.99,
            1,
            -1,
            2,
            -3,
            1.2,
            10,
            0.5 + 0.5j,
            1j,
            -1 + 0.9j,
            3 + 4j,
            0.9 - 0.3j,
            1.1j,
        ]:
            emit("polylog", mpmath.polylog, [num(s), num(z)])
    for z, s, a in [
        (0.5, 2, 0.5),
        (-1, 2, 0.5),
        (0.3, 1.5, 2),
        (-0.5, 1, 3),
        (2, 2, 1),
        (0, 1, 2),
        (1, 2, 0.5),
        (0.5, 2, -1.5),
        (0.5 + 0.5j, 2, 1.5),
        (-3, 1, 0.5),
        (0.25, 1 + 1j, 2.5),
    ]:
        emit("lerchphi", mpmath.lerchphi, [num(z), num(s), num(a)], precs=[53, 100])
    # mpmath is right for a positive `a` only.
    for n, a in [
        (0, 1),
        (1, 1),
        (2, 1),
        (5, 1),
        (1, 1),
        (1, 0.5),
        (2, 2.5),
        (3, 1.5),
    ]:
        emit("stieltjes", mpmath.stieltjes, [num(n), num(a)], precs=[53, 100])


def odd_precs():
    """A few cases at precisions 30 and 333."""
    P = [30, 333]
    for x in [0.5, -3.5, 1 + 1j, 10]:
        emit("erf", mpmath.erf, [num(x)], P)
        emit("erfc", mpmath.erfc, [num(x)], P)
    for x in [-1, 10, 2 + 3j, -40 + 1j]:
        emit("ei", mpmath.ei, [num(x)], P)
        emit("e1", mpmath.e1, [num(x)], P)
    for x in [-10, 3.7, 1 + 1j]:
        emit("ci", mpmath.ci, [num(x)], P)
        emit("si", mpmath.si, [num(x)], P)
        emit("chi", mpmath.chi, [num(x)], P)
        emit("shi", mpmath.shi, [num(x)], P)
    for x in [1, 100]:
        emit("fresnels", mpmath.fresnels, [num(x)], P)
        emit("fresnelc", mpmath.fresnelc, [num(x)], P)
    emit("expint", mpmath.expint, [num(2.5), num(3)], P)
    emit("li", lambda z: mpmath.li(z), [num(10)], P)
    emit("erfinv", mpmath.erfinv, [num(0.5)], P)
    emit(
        "gammainc",
        lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
        [num(2.5), num(3), INF, False],
        P,
    )
    emit(
        "gammainc",
        lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
        [num(-1.5), mpf(0), num(3), True],
        P,
    )
    emit(
        "hyper",
        lambda a, b, z: mpmath.hyper(a, b, z),
        [[num(0.5), num(0.25)], [num(1.5)], num(-3)],
        P,
    )
    emit(
        "hyper",
        lambda a, b, z: mpmath.hyper(a, b, z),
        [[num(1)], [num(2), num(3)], num(10)],
        P,
    )
    emit("polylog", mpmath.polylog, [num(2), num(-3)], P)
    emit("polylog", mpmath.polylog, [num(2.5), num(0.5 + 0.5j)], P)
    emit("altzeta", mpmath.altzeta, [num(3 + 4j)], P)
    emit(
        "betainc",
        lambda a, b, x1, x2, r: mpmath.betainc(a, b, x1, x2, regularized=r),
        [num(2.5), num(3), num(0.2), num(0.7), True],
        P,
    )
    emit(
        "meijerg",
        lambda an, ap, bm, bq, z, r: mpmath.meijerg([an, ap], [bm, bq], z, r=r),
        [[num(1), num(1)], [], [num(1)], [num(0)], num(3), num(1)],
        P,
    )
    emit("appellf1", mpmath.appellf1, [num(x) for x in (1, 2, 3, 5, 0.5, 0.25)], P)


def main():
    zeta_family()
    # Error functions
    for x in REALS + SPECIAL + COMPLEX:
        a = num(x)
        emit("erf", mpmath.erf, [a])
        emit("erfc", mpmath.erfc, [a])
        emit("erfi", mpmath.erfi, [a])
    for x in [0, 0.5, -0.3, 0.95, -0.999, 1, -1, 2, 1e-10, 0.999999]:
        emit("erfinv", mpmath.erfinv, [num(x)])
    # Exponential integrals
    EI = [
        0,
        1,
        -1,
        0.5,
        -0.5,
        10,
        -10,
        50,
        -50,
        100,
        -100,
        1000,
        -1000,
        1e-10,
        -1e-10,
        1e15,
        "inf",
        "-inf",
        1 + 1j,
        -1 + 1j,
        -1 - 1j,
        3j,
        -3j,
        20 + 20j,
        50j,
        -40 + 1j,
        0.001 + 0.002j,
        200 + 1j,
        -2 - 0j,
    ]
    for x in EI:
        a = num(x)
        emit("ei", mpmath.ei, [a])
        emit("e1", mpmath.e1, [a])
    for n in [0, 1, 2, 3, 5, -1, -2, 0.5, 2.5, 1 + 1j]:
        for x in [0.5, 2, 10, -1, -2.5, 30, 1 + 1j, 0, "inf", 1e-3, 60]:
            emit("expint", mpmath.expint, [num(n), num(x)])
    for x in [0, 1, 2, 0.5, 10, 1000, -1, 2 + 1j, 1e-5, 1e30]:
        emit("li", lambda z: mpmath.li(z), [num(x)])
        emit("li_offset", lambda z: mpmath.li(z, offset=True), [num(x)])
    TRIG = [
        0.5,
        1,
        10,
        100,
        1e5,
        -1,
        -10,
        1e-10,
        -1e-10,
        3.7,
        1 + 1j,
        -2 + 0.5j,
        0.1j,
        5 + 5j,
        -3 - 1j,
        0,
        "inf",
        "-inf",
        2j,
        40 + 1j,
        1e-3 - 2e-3j,
    ]
    for x in TRIG:
        a = num(x)
        emit("ci", mpmath.ci, [a])
        emit("si", mpmath.si, [a])
        emit("chi", mpmath.chi, [a])
        emit("shi", mpmath.shi, [a])
    # Fresnel integrals
    for x in [0, 0.5, 1, 3, 10, 100, -2, 1 + 1j, 1e-5, "inf", "-inf", 2.5 - 0.5j, 1000]:
        a = num(x)
        emit("fresnels", mpmath.fresnels, [a])
        emit("fresnelc", fresnelc, [a])
    # Incomplete gamma
    for z in [0.5, 2, 3, -1.5, 1 + 1j, 5, -2, 0, 10.25]:
        for x in [0.5, 3, 10, -2, 1 + 1j, 0, 40]:
            for reg in [False, True]:
                emit(
                    "gammainc",
                    lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
                    [num(z), num(x), INF, reg],
                )
                if x != -2:  # mpmath recurses without bound here
                    emit(
                        "gammainc",
                        lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
                        [num(z), mpf(0), num(x), reg],
                    )
        emit(
            "gammainc",
            lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
            [num(z), num(1.5), num(4), False],
        )
        emit(
            "gammainc",
            lambda z, a, b, r: mpmath.gammainc(z, a, b, regularized=r),
            [num(z), num(4), num(1.5), True],
        )
    # Generalized hypergeometric functions
    H = [
        ([], [], 2),
        ([], [1.5], 3),
        ([], [1.5], -300),
        ([], [2 + 1j], 1000),
        ([], [-0.5], 2),
        ([1], [2], 0.5),
        ([0.5], [1.5], -100),
        ([0.5], [1.5], 200),
        ([1 + 1j], [3], 5 - 2j),
        ([-3], [2], 7),
        ([2], [-3], 1),
        ([1], [2], 0),
        ([1, 1], [2], 0.5),
        ([1, 1], [2], -0.5),
        ([0.5, 0.25], [1.5], 0.9),
        ([0.5, 0.25], [1.5], -3),
        ([0.5, 0.25], [1.5], 1.2),
        ([0.5, 0.25], [1.5], 0.5 + 0.8j),
        ([0.5, 0.25], [1.5], 1),
        ([0.5, 0.25], [3], 1),
        ([1, 2], [3], -20 + 1j),
        ([1, 2], [3], 0.7 - 0.7j),
        ([-2, 3], [4], 5),
        ([1, 1], [], -0.1),
        ([1, 1], [], 0.1),
        ([0.5, 1], [], -0.01),
        ([1, 2, 3], [4, 5], 0.5),
        ([1, 2, 3], [4, 5], -3),
        ([1, 2, 3], [4, 5], 2 + 1j),
        ([1, 0.5, 0.25], [1.5, 2.5], -0.9),
        ([1], [2, 3], 10),
        ([0.5], [1.5, 1.5], -1000),
        ([0.75], [1.5, 1.75], -1e6),
        ([1, 2], [3, 4], 5),
        ([1, 2], [3, 4], -50),
        ([1, 0.5], [3, 4], 200),
        ([1, 2], [3, 4, 5], 7),
        ([1, 2], [3, 4, 5], -3000),
        ([1, 2, 3], [], -0.00001),
        ([1, 1.5], [], -0.01),
        ([1, 2, 3, 4], [5, 6, 7], 0.25),
    ]
    for a_s, b_s, z in H:
        emit(
            "hyper",
            lambda a, b, z: mpmath.hyper(a, b, z),
            [[num(x) for x in a_s], [num(x) for x in b_s], num(z)],
        )

    # Meijer G
    G = [
        ([[], []], [[0], []], 2, 1),
        ([[], []], [[0.5], [0]], 0.75, 1),
        ([[1, 1], []], [[1], [0]], 0.5, 1),
        ([[1, 1], []], [[1], [0]], 3, 1),
        ([[], [0.5]], [[0, 1], []], 4, 1),
        ([[], []], [[0, 0.5], []], 3, 2),
        ([[1], [2]], [[1.5], [0.25]], 1 + 1j, 1),
        ([[], []], [[1, 1.5, 2], []], 0.3, 1),
        ([[0.5], []], [[0], [-0.5]], 10, 1),
        ([[], [1]], [[0.5, 0], []], 2.5, 1),
    ]
    for (an, ap), (bm, bq), z, r in G:
        emit(
            "meijerg",
            lambda an, ap, bm, bq, z, r: mpmath.meijerg([an, ap], [bm, bq], z, r=r),
            [
                [num(x) for x in an],
                [num(x) for x in ap],
                [num(x) for x in bm],
                [num(x) for x in bq],
                num(z),
                num(r),
            ],
        )
    # Appell F1
    F1 = [
        (1, 2, 3, 5, 0.5, 0.25),
        (0.5, 1, 1.5, 2, 0.1, -0.3),
        (2, -1, 1, 3, 0.9, 0.2),
        (1, 1, 1, 3, 0.995, 0.5),
        (1 + 1j, 0.5, 0.5, 2, 0.3j, 0.4),
        (-2, 1, 2, 3, 0.5, 2),
        (1, 2, 3, 4, 0.3, 0.3),
    ]
    for args in F1:
        emit("appellf1", mpmath.appellf1, [num(x) for x in args])
    # Incomplete beta
    for a, b in [
        (1, 2),
        (0.5, 0.5),
        (2.5, 3),
        (-0.5, 2),
        (1 + 1j, 2),
        (3, -1.5),
        (10, 10),
    ]:
        for x1, x2 in [
            (0, 1),
            (0, 0.5),
            (0.2, 0.7),
            (0.5, 0.5),
            (0.7, 0.2),
            (0, 2),
            (0.1, 1),
        ]:
            for reg in [False, True]:
                emit(
                    "betainc",
                    lambda a, b, x1, x2, r: mpmath.betainc(a, b, x1, x2, regularized=r),
                    [num(a), num(b), num(x1), num(x2), reg],
                )


if __name__ == "__main__":
    main()
    odd_precs()
