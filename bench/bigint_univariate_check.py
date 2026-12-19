"""Check that bela and SymPy agree on the inputs of bigint_univariate.py
and on random univariate products: factor_list, factorial, isprime,
nextprime.

Usage: python bench/bigint_univariate_check.py sympy|sympy_bela > out.txt, then
diff the two outputs.
"""

import random
import sys

which = sys.argv[1]
sp = __import__("sympy" if which == "sympy" else "sympy_bela")
x = sp.symbols("x")
rng = random.Random(1234)
out = []


def poly(coeffs):
    return sp.Poly(coeffs, x)


for trial in range(120):
    k = rng.randint(1, 6)
    p = sp.Poly(1, x)
    for _ in range(k):
        d = rng.randint(1, 9)
        c = [rng.randint(-50, 50) for _ in range(d + 1)]
        if c[0] == 0:
            c[0] = 1
        q = poly(c)
        p = p * q ** rng.choice([1, 1, 1, 2])
    out.append(str(sp.factor_list(p)))
    out.append(str(sp.factor_list(p.as_expr())))
for n in [0, 1, 5, 20, 21, 25, 33, 100, 255, 1000, 4097, 20000, 100003]:
    out.append(str(sp.factorial(n) % 1000000007))
    out.append(str(sp.factorial2(n) % 1000000007))
for n in [
    2**89 - 1,
    2**127 - 1,
    2**521 - 1,
    2**523 - 1,
    10**100 + 267,
    10**100 + 1,
    2**4423 - 1,
    2**4421 - 1,
    (2**61 - 1) * (2**89 - 1),
    3825123056546413051,
    318665857834031151167461,
    3317044064679887385961981,
    2**64 + 13,
]:
    out.append(str(sp.isprime(n)))
out.append(str(sp.nextprime(10**300)))
out.append(str(sp.nextprime(2**256)))
out.append(str(sp.prevprime(10**200)))
print("\n".join(out))
