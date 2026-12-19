"""Independent bounded certificates using integer enumeration and recurrences."""

from fractions import Fraction as Q
from functools import lru_cache
from itertools import combinations
from math import comb, gcd, isqrt, lcm, prod


class Wrong(Exception):
    pass


def wire(x):
    if x is None or type(x) in (str, bool):
        return x
    if isinstance(x, dict):
        return sorted([[wire(k), wire(v)] for k, v in x.items()])
    if isinstance(x, (list, tuple, set)) or getattr(x, "is_Tuple", False):
        return [wire(v) for v in x]
    if getattr(x, "is_Rational", False):
        p, q = map(int, x.as_numer_denom())
        return p if q == 1 else {"q": [p, q]}
    if type(x) is int:
        return x
    return str(x)


@lru_cache(maxsize=8192)
def prime_trial(n):
    return n >= 2 and (
        n == 2 or n % 2 != 0 and all(n % d for d in range(3, isqrt(n) + 1, 2))
    )


def factors(n):
    if n in (0, 1):
        return [[0, 1]] if n == 0 else []
    result = []
    if n < 0:
        result.append([-1, 1])
        n = -n
    d = 2
    while d * d <= n:
        k = 0
        while n % d == 0:
            n //= d
            k += 1
        if k:
            result.append([d, k])
        d += 1
    if n > 1:
        result.append([n, 1])
    return result


def order(a, m):
    return next(i for i in range(1, m) if pow(a, i, m) == 1)


def logarithms(n, a, b):
    return [i for i in range(order(b, n)) if pow(b, i, n) == a % n]


def expected_error(c, name):
    op, a = c.op, c.args
    return name == "ValueError" and (
        op == "prime"
        and a[0] < 1
        or op == "prevprime"
        and a[0] <= 2
        or op == "discrete_log"
        and not logarithms(*a)
    )


def legendre(a, p):
    return 0 if a % p == 0 else 1 if a % p in {i * i % p for i in range(1, p)} else -1


def symbol(a, n):
    if n == 0:
        return int(abs(a) == 1)
    v = -1 if n < 0 and a < 0 else 1
    for p, e in factors(abs(n)):
        v *= (
            (0 if a % 2 == 0 else 1 if a % 8 in (1, 7) else -1)
            if p == 2
            else legendre(a, p)
        ) ** e
    return v


def compose(p, q):
    return tuple(q[x] for x in p)


def group(p, q):
    ident = tuple(range(len(p)))
    seen = {ident}
    todo = [ident]
    for g in todo:
        for s in (p, q):
            h = compose(g, s)
            if h not in seen:
                seen.add(h)
                todo.append(h)
    return seen


def primitive(g, n):
    if len({p[0] for p in g}) != n:
        return False
    for size in range(2, n // 2 + 1):
        for rest in combinations(range(1, n), size - 1):
            block = {0, *rest}
            if all(
                len(block.intersection(p[i] for i in block)) in (0, size) for p in g
            ):
                return False
    return True


def fraction_wire(x):
    return x.numerator if x.denominator == 1 else {"q": [x.numerator, x.denominator]}


def continued(p, q, d=0):
    """Complete quotients (p + sqrt(d))/q, scaled to preserve integrality."""
    if isqrt(d) ** 2 == d:
        x = Q(p + isqrt(d), q)
        out = []
        while True:
            a = x.numerator // x.denominator
            out.append(a)
            if x == a:
                return out
            x = 1 / (x - a)
    assert q > 0
    if (d - p * p) % q:
        p, q, d = p * q, q * q, d * q * q
    out, seen = [], {}
    while (p, q) not in seen:
        seen[p, q] = len(out)
        a = (p + isqrt(d) + int(q < 0)) // q
        out.append(a)
        p = a * q - p
        q = (d - p * p) // q
    i = seen[p, q]
    return [*out[:i], out[i:]]


def partition(n):
    if n < 0:
        return 0
    dp = [1] + [0] * n
    for k in range(1, n + 1):
        for i in range(k, n + 1):
            dp[i] += dp[i - k]
    return dp[n]


def equality(c):
    """Canonical output for operations with a unique mathematical answer."""
    op, a = c.op, c.args
    n = a[0]
    if op == "factorint":
        return factors(n)
    if op == "primefactors":
        return [p for p, _ in factors(n) if p > 1]
    if op in ("divisors", "divisor_sigma"):
        ds = [d for d in range(1, abs(n) + 1) if n % d == 0]
        return ds if op == "divisors" else sum(d ** a[1] for d in ds)
    if op in ("totient", "reduced_totient"):
        units = [i for i in range(1, n + 1) if gcd(i, n) == 1]
        return (
            len(units)
            if op == "totient"
            else 1
            if n == 1
            else lcm(*(order(i, n) for i in units))
        )
    if op == "mobius":
        f = factors(n)
        return 0 if any(e > 1 for _, e in f) else (-1) ** len(f)
    if op == "isprime":
        return prime_trial(n)
    if op == "primepi":
        return sum(prime_trial(i) for i in range(2, n + 1))
    if op == "prime":
        if n < 1:
            raise Wrong("invalid prime index accepted")
        k = 1
        for _ in range(n):
            k += 1
            while not prime_trial(k):
                k += 1
        return k
    if op == "prevprime":
        if n <= 2:
            raise Wrong("no preceding prime")
        return next(i for i in range(n - 1, 1, -1) if prime_trial(i))
    if op == "nextprime":
        for _ in range(a[1]):
            n += 1
            while not prime_trial(n):
                n += 1
        return n
    if op == "n_order":
        return order(*a)
    if op == "primitive_root":
        phi = sum(gcd(i, n) == 1 for i in range(1, n))
        return next(
            (i for i in range(1, n) if gcd(i, n) == 1 and order(i, n) == phi), None
        )
    if op in ("sqrt_mod", "nthroot_mod"):
        k, m = (2, a[1]) if op == "sqrt_mod" else a[1:]
        return [i for i in range(m) if pow(i, k, m) == n % m]
    if op.endswith("_symbol"):
        return symbol(*a)
    if op in ("crt", "solve_congruence"):
        m = lcm(*n)
        return next(
            (
                [i, m]
                for i in range(m)
                if all((i - v) % d == 0 for d, v in zip(*a, strict=True))
            ),
            None,
        )
    if op in ("continued_fraction", "continued_fraction_periodic"):
        return continued(*a)
    if op == "continued_fraction_reduce":
        x = Q(n[-1])
        for t in reversed(n[:-1]):
            x = t + 1 / x
        return fraction_wire(x)
    if op == "pell":
        for y in range(1, 250000):
            x = isqrt(1 + n * y * y)
            if x * x == 1 + n * y * y:
                return [[x, y]]
        raise ArithmeticError("Pell trial bound exhausted")
    if op in ("partition", "npartitions"):
        return partition(n)
    if op == "binomial":
        k = a[1]
        return 0 if k < 0 else (-1) ** k * comb(k - n - 1, k) if n < 0 else comb(n, k)
    if op == "factorial":
        return "zoo" if n < 0 else prod(range(1, n + 1))
    if op == "multinomial_coefficients":
        m = a[1]
        out = []

        def visit(prefix, left, k, coeff):
            if k == 1:
                out.append([prefix + [left], coeff])
                return
            for i in range(left + 1):
                visit(prefix + [i], left - i, k - 1, coeff * comb(left, i))

        if n:
            visit([], m, n, 1)
        elif m == 0:
            out = [[[], 1]]
        return out
    if op == "stirling":
        k, kind = a[1:]
        row = [1] + [0] * k
        for i in range(n):
            row = [0] + [
                row[j - 1] + (i if kind == 1 else j) * row[j] for j in range(1, k + 1)
            ]
        return row[k]
    if op == "bell":
        row = [1]
        for i in range(1, n + 1):
            nxt = [row[-1]]
            for v in row:
                nxt.append(nxt[-1] + v)
            row = nxt
        return row[0]
    if op == "catalan":
        return (
            fraction_wire(Q(-1, 2))
            if n == -1
            else 0
            if n < 0
            else comb(2 * n, n) // (n + 1)
        )
    if op in ("fibonacci", "lucas"):
        x, y = (0, 1) if op == "fibonacci" else (2, 1)
        for _ in range(abs(n)):
            x, y = y, x + y
        return -x if n < 0 and (n % 2 == (op == "lucas")) else x
    if op == "harmonic":
        return fraction_wire(sum((Q(1, i ** a[1]) for i in range(1, n + 1)), Q(0)))
    if op == "permutation":
        p, q = a
        size = len(p)
        ident = tuple(range(size))
        after, k = tuple(p), 1
        while after != ident:
            after = compose(after, p)
            k += 1
        return [list(compose(p, q)), [p.index(i) for i in range(size)], k]
    if op in ("group_order", "is_primitive"):
        g = group(*a)
        return len(g) if op == "group_order" else primitive(g, len(n))
    raise AssertionError(op)


def check(c, value):
    if c.op == "linear":
        u, v, c0 = c.args
        g = gcd(u, v)
        if c0 % g:
            if value != []:
                raise Wrong("integer gcd obstruction")
        elif (
            not isinstance(value, list)
            or len(value) != 1
            or not all(
                isinstance(x, list) and len(x) == 2 and all(type(t) is int for t in x)
                for x in value[0]
            )
        ):
            raise Wrong("one integral affine lattice required")
        else:
            (x, y), (dx, dy) = value[0]
            if u * x + v * y != c0 or (dx, dy) not in (
                (v // g, -u // g),
                (-v // g, u // g),
            ):
                raise Wrong(
                    "not a particular solution plus a primitive kernel generator"
                )
    elif c.op == "discrete_log":
        if type(value) is not int or value not in logarithms(*c.args):
            raise Wrong("not a least nonnegative logarithm in the subgroup")
    else:
        target = equality(c)
        if value != target or type(value) is not type(target):
            raise Wrong("disagrees with independent certificate")
    return c.op
