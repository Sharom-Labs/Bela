# /// script
# requires-python = ">=3.12"
# dependencies = ["mpmath==1.3.0"]
# ///
"""Generate the `lambertw` test vectors for `bela_mp::special` from mpmath.

Each line is `prec k z => result`, numbers written as an mpf
`sign,man,exp,bc` or an mpc `(re;im)`.

    uv run crates/bela-mp/gen/lambertw_vectors.py > crates/bela-mp/src/special/lambertw/vectors.txt
"""

import mpmath
import mpmath.libmp as L
from mpmath import mp, mpc, mpf

assert L.BACKEND == "python"


def enc1(x):
    s, m, e, b = x._mpf_
    return f"{s},{int(m)},{e},{b}"


def enc(x):
    if hasattr(x, "_mpc_"):
        return "(" + ";".join(enc1(mp.make_mpf(v)) for v in x._mpc_) + ")"
    return enc1(x)


def mk(spec):
    if callable(spec):
        return spec()
    if isinstance(spec, complex):
        return mpc(spec)
    if isinstance(spec, str) and "j" in spec:
        return mpc(complex(spec))
    return mpf(spec)


R = [
    "2",
    "0.5",
    "1",
    "10",
    "1e-5",
    "1e-3",
    "0.1",
    "2.5",
    "3",
    "1e10",
    "1e300",
    "1e100",
    2.0**1000,
]
NEG = [
    "-0.1",
    "-0.2",
    "-0.3",
    "-0.36",
    "-0.3678",
    "-0.5",
    "-0.6",
    "-1",
    "-2",
    "-10",
    "-1e100",
    "-1e-5",
    -0.367879441171442,
]
C = [
    "1+2j",
    "-1+0.5j",
    "3-4j",
    "0.1j",
    "-0.3+0.01j",
    "-0.3-0.01j",
    "1e-12+1e-12j",
    "1e5+1e5j",
    "1e100j",
    "-0.5+0.3j",
    "-0.5-0.3j",
    "0.75+2.5j",
    "-2-1e-20j",
    "-2+1e-20j",
    "-0.36788-0.0001j",
    "-0.36788+0.0001j",
    "2+3j",
    "-0.1-0.1j",
    "-0.9+0j",
]
SPECIAL = [
    lambda: mpf(0),
    lambda: mpc(0),
    lambda: mpf("inf"),
    lambda: mpf("-inf"),
    lambda: mpf("nan"),
    lambda: mpc("inf", 1),
    lambda: mpc(1, "inf"),
    lambda: mpc("inf", 0),
]
BRANCH = [
    lambda: -mp.exp(-1),
    lambda: -mp.exp(-1) + mpf(2) ** (-mp.prec + 3),
    lambda: -mp.exp(-1) - mpf(2) ** (-mp.prec + 3),
    lambda: -mp.exp(-1) + mpf("1e-10"),
    lambda: -mp.exp(-1) - mpf("1e-10"),
    lambda: mpc(-mp.exp(-1), mpf("1e-12")),
    lambda: mpc(-mp.exp(-1), -mpf("1e-12")),
]

cases = []
for z in R:
    cases += [(z, k) for k in (0, -1, 1)]
for z in NEG:
    cases += [(z, k) for k in (0, -1, 1)]
for z in C:
    cases += [(z, k) for k in (0, -1, 1, 2, -2)]
for z in SPECIAL:
    cases += [(z, k) for k in (0, 1, -1, 2)]
for z in BRANCH:
    cases += [(z, k) for k in (0, -1, 1)]
cases += [
    ("2", 1000),
    ("2", -1000),
    ("1+1j", 10**6),
    ("-0.5", 3),
    ("1e-20", 0),
    ("1e-20", -1),
    ("-1e-20", -1),
    ("-1e-20", 0),
]

for prec in (53, 100):
    for z, k in cases:
        mp.prec = prec
        zz = mk(z)
        try:
            out = enc(mpmath.lambertw(zz, k))
        except Exception as e:  # noqa: BLE001 - record the error
            out = "err:" + type(e).__name__
        print(f"{prec} {k} {enc(zz)} => {out}")
