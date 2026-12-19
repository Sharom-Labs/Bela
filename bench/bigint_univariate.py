"""Big-integer and univariate-factoring timings, SymPy (any ground type) or bela.

Usage: python bench/bigint_univariate.py sympy|sympy_bela [name-filter] [--limit=SECONDS]
For SymPy ground types: SYMPY_GROUND_TYPES=gmpy uv run --no-sync --with gmpy2 python ...
or SYMPY_GROUND_TYPES=flint uv run --no-sync --with python-flint python ...
"""

import json
import sys
import time

which = sys.argv[1]
flt = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else ""
if which == "sympy":
    import sympy as sp
    from sympy.external.gmpy import GROUND_TYPES
else:
    import sympy_bela.sympy as sp

    GROUND_TYPES = "sympy_bela"
x = sp.symbols("x")


def t(f, n=3):
    """The best of n runs, or of 5 when one run takes under half a second
    (single runs on a loaded machine vary by 2-3x); n = 0 times one run
    (for calls whose results are cached, like factorint's)."""
    best = 1e9
    i = 0
    while i < max(n, 1) or (n and best < 0.5 and i < 5):
        sp.core.cache.clear_cache()
        s = time.process_time()
        f()
        best = min(best, time.process_time() - s)
        i += 1
    return best


def sd_coeffs(n):
    """The Swinnerton-Dyer polynomial of the first n primes (degree 2**n),
    highest coefficient first, by P(x + sqrt(q)) P(x - sqrt(q)) = A^2 - q B^2
    on plain integer lists (SymPy's own swinnerton_dyer_poly is slow)."""
    primes = [2, 3, 5, 7, 11, 13, 17][:n]
    poly = [1, 0]  # x, low degree first
    for i, q in enumerate(primes):
        if i == 0:
            poly = [-q, 0, 1]
            continue
        d = len(poly) - 1
        # P(x + s) = sum c_k (x + s)^k; split into even/odd powers of s
        from math import comb

        a = [0] * (d + 1)
        b = [0] * (d + 1)
        for k, c in enumerate(poly):
            for j in range(k + 1):
                term = c * comb(k, j)  # x^(k-j) s^j
                if j % 2 == 0:
                    a[k - j] += term * q ** (j // 2)
                else:
                    b[k - j] += term * q ** (j // 2)

        def mul(u, v):
            r = [0] * (len(u) + len(v) - 1)
            for i1, x1 in enumerate(u):
                for i2, x2 in enumerate(v):
                    r[i1 + i2] += x1 * x2
            return r

        aa, bb = mul(a, a), mul(b, b)
        poly = [aa[k] - q * bb[k] for k in range(len(aa))]
    return poly[::-1]


def sd(n):
    return sp.Poly(sd_coeffs(n), x)


cases = {}


def case(name, n=3):
    def deco(f):
        cases[name] = (f, n)
        return f

    return deco


uni = sp.Poly(
    sp.prod([x**k + k for k in range(1, 9)]) * sp.prod([x**3 - k for k in range(2, 7)]),
    x,
)
case("factor_list deg51")(lambda: sp.factor_list(uni))
u20 = sp.Poly(sp.prod([x**2 + k * x - 3 for k in range(1, 11)]), x)
case("factor_list deg20 quadratics")(lambda: sp.factor_list(u20))
u100 = sp.Poly(sp.prod([x**k + 2 * k + 1 for k in range(1, 14)]) * (x**9 - 7), x)
case("factor_list deg100", 1)(lambda: sp.factor_list(u100))
u200 = sp.Poly(
    sp.prod([x ** (2 * k) - k * x + 1 for k in range(1, 14)]) * (x**18 + x + 11), x
)
case("factor_list deg200", 1)(lambda: sp.factor_list(u200))
lin = sp.Poly(sp.prod([x - k for k in range(-30, 31) if k]), x)
case("factor_list 60 linear")(lambda: sp.factor_list(lin))
sd5 = sd(5)
sd6 = sd(6)
case("factor_list SD5 deg32")(lambda: sp.factor_list(sd5))
case("factor_list SD6 deg64", 1)(lambda: sp.factor_list(sd6))
sd4sq = sd(4) * sp.Poly(sd(4).as_expr().subs(x, x + 1), x)
case("factor_list SD4*SD4(x+1) deg32", 1)(lambda: sp.factor_list(sd4sq))
case("factorial(20000)")(lambda: sp.factorial(20000))
case("factorial(100000)")(lambda: sp.factorial(100000))
case("factorial(1000000)", 1)(lambda: sp.factorial(1000000))
case("isprime(2**4423-1)", 1)(lambda: sp.isprime(2**4423 - 1))
case("isprime(10**2000+4561)", 1)(lambda: sp.isprime(10**2000 + 4561))
case("isprime(2**9689-1)", 1)(lambda: sp.isprime(2**9689 - 1))
case("isprime(10**300+331)")(lambda: sp.isprime(10**300 + 331))
case("nextprime(10**500)", 1)(lambda: sp.nextprime(10**500))
case("nextprime(2**256)")(lambda: sp.nextprime(2**256))
case("factorint 40-digit semiprime", 0)(
    lambda: sp.factorint(1000000000000000003 * 10000000000000000051)
)
case("factorint 30-digit semiprime", 0)(
    lambda: sp.factorint(1000000000000037 * 100000000000000003)
)
case("factorint 24-digit semiprime", 0)(
    lambda: sp.factorint(1000000000039 * 100000000003)
)


def main():
    """Each case runs in its own process, so a case past LIMIT seconds (in
    native code, where no Python signal can interrupt it) is killed and
    reported as null."""
    import subprocess

    limit = float(
        next((a.split("=", 1)[1] for a in sys.argv if a.startswith("--limit=")), 120)
    )
    res = {}
    for k in cases:
        if flt and flt not in k:
            continue
        try:
            out = subprocess.run(
                [sys.executable, __file__, which, "--one", k],
                capture_output=True,
                text=True,
                timeout=limit,
                check=True,
                encoding="utf-8",
            ).stdout
            res[k] = json.loads(out)
        except subprocess.TimeoutExpired:
            res[k] = None
        print(f"{k}: {res[k]}", file=sys.stderr, flush=True)
    print(json.dumps({"ground": GROUND_TYPES, **res}))


if "--one" in sys.argv:
    f, n = cases[sys.argv[sys.argv.index("--one") + 1]]
    print(json.dumps(round(t(f, n), 4)))
else:
    main()
