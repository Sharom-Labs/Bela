# /// script
# requires-python = ">=3.12"
# dependencies = ["python-flint==0.9.0", "mpmath==1.3.0"]
# ///
"""Check finite rectangles against public python-flint and mpmath APIs only."""

import argparse
import subprocess
from fractions import Fraction
from pathlib import Path

import mpmath as mp
from flint import acb, arb, ctx

NAMES = [
    "exp",
    "log",
    "sqrt",
    "sin",
    "cos",
    "asin",
    "acos",
    "atan",
    "gamma",
    "loggamma",
    "zeta",
    "erf",
    "erfc",
    "erfi",
    "si",
    "ci",
    "ei",
    "li",
    "ellipk",
    "ellipe",
    "polylog",
    "besselj",
    "besseli",
    "bessely",
    "besselk",
    "besselj2",
    "besseli2",
    "bessely2",
    "besselk2",
    "hyp1f1",
    "hyp2f1",
    "euler",
    "asinh",
    "acosh",
    "atanh",
    "acot",
    "acoth",
    "asec",
    "acsc",
    "chi",
    "shi",
    "fresnelc",
    "fresnels",
    "lowergamma",
    "uppergamma",
    "beta",
]
ARB = {
    "loggamma": lambda z: z.lgamma(),
    "ellipk": lambda z: z.elliptic_k(),
    "ellipe": lambda z: z.elliptic_e(),
    "polylog": lambda z: z.polylog(2),
    "hyp1f1": lambda z: z.hypgeom_1f1(acb(3) / 4, acb(5) / 4),
    "hyp2f1": lambda z: z.hypgeom_2f1(acb(3) / 4, acb(1) / 4, acb(5) / 4),
    "fresnelc": lambda z: z.fresnel_c(),
    "fresnels": lambda z: z.fresnel_s(),
    "lowergamma": lambda z: z.gamma_lower(acb(3) / 4),
    "uppergamma": lambda z: z.gamma_upper(acb(3) / 4),
    "beta": lambda z: z.gamma() * (acb(3) / 4).gamma() / (z + acb(3) / 4).gamma(),
    "acot": lambda z: (1 / z).atan(),
    "acoth": lambda z: (1 / z).atanh(),
    "asec": lambda z: (1 / z).acos(),
    "acsc": lambda z: (1 / z).asin(),
    "euler": lambda z: acb(arb.const_euler()),
}


def refs(name, x, y):
    z = acb(arb(x) / 8, arb(y) / 8)
    r = mp.mpc(mp.mpf(x) / 8, mp.mpf(y) / 8)
    if name.startswith("bessel"):
        order = 2 if name.endswith("2") else 0.5
        family = name.rstrip("2")
        return getattr(z, "bessel_" + family[-1])(acb(order)), getattr(mp, family)(
            order, r
        )
    if name == "li" and y == 0:
        return acb(z.real.li()), mp.li(r.real)
    if name == "acoth" and y == 0:
        aa = acb(((z.real + 1) / (z.real - 1)).log() / 2)
    else:
        aa = ARB[name](z) if name in ARB else getattr(z, name)()
    if name == "polylog":
        mm = mp.polylog(2, r)
    elif name == "hyp1f1":
        mm = mp.hyp1f1(mp.mpf(3) / 4, mp.mpf(5) / 4, r)
    elif name == "hyp2f1":
        mm = mp.hyp2f1(mp.mpf(3) / 4, mp.mpf(1) / 4, mp.mpf(5) / 4, r)
    elif name == "lowergamma":
        mm = mp.gammainc(mp.mpf(3) / 4, 0, r)
    elif name == "uppergamma":
        mm = mp.gammainc(mp.mpf(3) / 4, r, mp.inf)
    elif name == "beta":
        mm = mp.beta(r, mp.mpf(3) / 4)
    elif name in ("acot", "acoth", "asec", "acsc"):
        mm = getattr(
            mp, {"acot": "atan", "acoth": "atanh", "asec": "acos", "acsc": "asin"}[name]
        )(1 / r)
    elif name == "euler":
        mm = mp.euler
    else:
        mm = getattr(mp, name)(r)
    return aa, mm


def exact_pair(pair):
    n, e = pair
    return arb((n, e)), Fraction(n) * Fraction(2) ** e


def test(binary):
    ctx.prec = 512
    mp.mp.prec = 512
    rows = []
    for name in NAMES:
        points = [(2, 0), (3, 0), (6, 0), (3, 2), (4, -2), (5, 1)]
        if name in ("gamma", "loggamma", "log", "sqrt", "ei", "ci"):
            points += [(-3, 2), (-3, -2)]
        if name in ("gamma", "zeta", "ei", "erfc"):
            points += [(19, 0), (14, 3)]
        if name in ("acosh", "acoth", "asec", "acsc"):
            points = [(x + 12, y) for x, y in points]
        for x, y in points:
            for bits in (64, 120):
                rows.append((name, x, y, 0, bits))
        # Whole input rectangles with both components uncertain. Check all
        # four corners independently, in addition to exact points above.
        rows.append(
            (name, 15 if name in ("acosh", "acoth", "asec", "acsc") else 3, 2, 1, 80)
        )
    data = "".join(f"{n} {b} {x} -3 {r} -3 {y} -3 {r} -3\n" for n, x, y, r, b in rows)
    run = subprocess.run(
        [binary], input=data, capture_output=True, text=True, check=True
    )
    lines = run.stdout.splitlines()
    assert len(lines) == len(rows), (len(lines), len(rows))
    counts = {name: [0, 0] for name in NAMES}
    failures = []
    for (name, x, y, r, bits), line in zip(rows, lines, strict=True):
        if line.startswith("ERR"):
            failures.append((name, x, y, r, bits, line))
            continue
        vals = list(map(int, line.split()))
        bounds = [exact_pair(vals[i : i + 2]) for i in range(0, 8, 2)]
        points = (
            [(x, y)]
            if not r
            else [(x + dx, y + dy) for dx in (-r, r) for dy in (-r, r)]
        )
        for xx, yy in points:
            a, m = refs(name, xx, yy)
            checks = [
                all(
                    lo[0] <= v.lower() and v.upper() <= hi[0]
                    for lo, hi, v in [
                        (bounds[0], bounds[1], a.real),
                        (bounds[2], bounds[3], a.imag),
                    ]
                ),
                all(
                    lo[1] <= Fraction(mp.nstr(v, 155)) <= hi[1]
                    for lo, hi, v in [
                        (bounds[0], bounds[1], m.real),
                        (bounds[2], bounds[3], m.imag),
                    ]
                ),
            ]
            counts[name][0] += 1
            if not all(checks):
                counts[name][1] += 1
                failures.append((name, xx, yy, r, bits, checks, line))
    for name, (cases, failed) in counts.items():
        print(f"{name}: {cases} Arb + {cases} mpmath, {failed} containment failures")
    for failure in failures:
        print("FAIL", failure)
    if failures:
        raise SystemExit(1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    test(parser.parse_args().binary)
