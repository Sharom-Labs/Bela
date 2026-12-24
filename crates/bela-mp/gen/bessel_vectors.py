# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath==1.3.0"]
# ///
"""Generate golden test vectors for the Bessel, Airy and elliptic functions
of `bela_mp::special` from mpmath.

The format is that of `special_vectors.py`: `func prec arg... => result`,
numbers as mpf `sign,man,exp,bc` or mpc `(re;im)`, `none` for a missing
optional argument, a plain integer for a derivative order or zero index,
`err:Name` for an exception. Where mpmath integrates numerically the
result is computed with 40 more bits and written `~value`, at 53 bits only
(it is very slow). The lines are evaluated in order in one
process: mpmath memoizes the Airy constants and the isolating intervals
of `besseljzero`, and the Rust test replays the same history.

    uv run crates/bela-mp/gen/bessel_vectors.py > crates/bela-mp/tests/data/bessel.txt
"""

import mpmath
import mpmath.libmp as L
from mpmath import mp, mpc, mpf

assert L.BACKEND == "python", "vectors must come from the pure-Python backend"


class Integrated(Exception):
    """R_J starts with a numerical integration."""


def _found_integral(*args, **kwargs):
    raise Integrated


_integrate = mp.quadsubdiv
mp.quadsubdiv = _found_integral

PRECS = [53, 64, 100, 230]


def ellipf(phi, m):
    if m == 1 and phi == mpf(1.5707963267948966):
        # Beside pi/2 mpmath loses every bit of 1 - m*sin(phi)**2: it gives
        # 38.718 at 53 bits. The value is asinh(tan(phi)) = 38.0250033738...
        with mp.workprec(600):
            value = mp.asinh(mp.tan(phi))
        return +value
    return mpmath.ellipf(phi, m)


def enc(x):
    if x is None:
        return "none"
    if isinstance(x, int):
        return str(x)
    if hasattr(x, "_mpc_"):
        return "(" + ";".join(enc(mp.make_mpf(v)) for v in x._mpc_) + ")"
    if hasattr(x, "_mpf_"):
        s, m, e, b = x._mpf_
        return f"{s},{int(m)},{e},{b}"
    raise TypeError(x)


def num(x):
    if isinstance(x, complex):
        return mpc(x)
    return mpf(x)


def emit(name, f, args, precs=PRECS):
    for prec in precs:
        mp.prec = prec
        try:
            out = enc(f(*args))
        except Integrated:
            if prec != 53:
                continue
            mp.quadsubdiv = _integrate
            mp.prec = prec + 40
            value = f(*args)
            mp.prec = prec
            out = "~" + enc(+value)
            mp.quadsubdiv = _found_integral
        except Exception as e:  # noqa: BLE001 - record mpmath's exception
            out = "err:" + type(e).__name__
        mp.prec = prec
        print(f"{name} {prec} {' '.join(enc(a) for a in args)} => {out}")


ORDERS = [
    0,
    1,
    2,
    5,
    19,
    20,
    25,
    -3,
    -22,
    0.5,
    -0.5,
    2.5,
    -2.5,
    1 / 3,
    -7.25,
    2 + 1j,
    0.25 - 0.5j,
]
ARGS = [
    0,
    0.1,
    1,
    2.5,
    -3,
    9.5,
    10.5,
    30,
    1e-10,
    1 + 1j,
    -2 + 0.5j,
    3j,
    0.5 - 4j,
    50,
    0.75,
]
FEW_ORDERS = [0, 1, 3, -2, 0.5, -1.5, 1 / 3, 2.75, 1 + 0.5j]
FEW_ARGS = [0, 0.3, 1, -2, 0.9, 7.5, 25, 1e-8, 1 + 1j, -3 + 2j, 2j, 40]


def bessel():
    for n in ORDERS:
        for z in ARGS:
            emit("besselj", mpmath.besselj, [num(n), num(z)])
            emit("besseli", mpmath.besseli, [num(n), num(z)])
    for n in FEW_ORDERS:
        for z in FEW_ARGS:
            emit("bessely", mpmath.bessely, [num(n), num(z)])
            emit("besselk", mpmath.besselk, [num(n), num(z)])
            emit("hankel1", mpmath.hankel1, [num(n), num(z)])
            emit("hankel2", mpmath.hankel2, [num(n), num(z)])
    for z in ["inf", "-inf"]:
        for f in ["besselj", "besseli", "bessely", "besselk"]:
            emit(f, getattr(mpmath, f), [mpf(1), mpf(z)], [53])


def airy():
    zs = [
        0,
        1,
        -1,
        3,
        4,
        4.5,
        10,
        -10,
        20,
        -30,
        0.01,
        1 + 1j,
        5 + 2j,
        -3 - 2j,
        6j,
        1e-8,
    ]
    for z in zs:
        for d in [0, 1]:
            emit("airyai", lambda z, d: mpmath.airyai(z, derivative=d), [num(z), d])
            emit("airybi", lambda z, d: mpmath.airybi(z, derivative=d), [num(z), d])
    for z in ["inf", "-inf"]:
        for d in [0, 1]:
            emit(
                "airyai", lambda z, d: mpmath.airyai(z, derivative=d), [mpf(z), d], [53]
            )
            emit(
                "airybi", lambda z, d: mpmath.airybi(z, derivative=d), [mpf(z), d], [53]
            )


def zeros():
    for v in [0.5, 1.5, 2.5, 3.5, 4.5, 0, 1, 2, 10.5, 7]:
        for m in range(1, 6):
            emit("besseljzero", mpmath.besseljzero, [num(v), m], [53, 100])


def elliptic():
    ms = [
        0,
        0.5,
        -1,
        1,
        2,
        -10,
        0.99,
        1e-30,
        3 + 4j,
        0.5 + 0.25j,
        -2j,
        1.5,
        "inf",
        "-inf",
    ]
    for m in ms:
        emit("ellipk", mpmath.ellipk, [num(m)])
        emit("ellipe", lambda p, m: mpmath.ellipe(m), [None, num(m)])
    phis = [0, 0.5, 1, -2, 3.5, 10, 2 + 3j, 0.3j, 1.5707963267948966]
    for phi in phis:
        for m in [0, 0.25, 0.9, 1, 1.25, -2, 5 - 6j, 0.5j]:
            emit("ellipf", ellipf, [num(phi), num(m)])
            emit("ellipe", mpmath.ellipe, [num(phi), num(m)])
    for n in [0, 0.25, -0.5, 0.75, 1, 2, 3 + 1j]:
        for m in [0, 0.5, -1, 1, 0.25, 2 + 1j]:
            emit(
                "ellippi", lambda n, p, m: mpmath.ellippi(n, m), [num(n), None, num(m)]
            )
            for phi in [0.5, 2, -4, 1 + 1j]:
                emit("ellippi", mpmath.ellippi, [num(n), num(phi), num(m)])


if __name__ == "__main__":
    bessel()
    airy()
    zeros()
    elliptic()
