"""Deterministic case descriptors; no engine is consulted to generate them."""

from dataclasses import dataclass
from math import gcd
from random import Random


@dataclass
class Case:
    op: str
    args: list

    def produce(self, m):
        a = self.args
        if self.op in {"crt", "solve_congruence"}:
            from importlib import import_module

            modular = import_module(m.__name__ + ".ntheory.modular")
            if self.op == "crt":
                return modular.crt(*a)
            return modular.solve_congruence(*zip(a[1], a[0], strict=True))
        if self.op in {"stirling", "multinomial_coefficients"}:
            from importlib import import_module

            module = (
                ".functions.combinatorial.numbers"
                if self.op == "stirling"
                else ".ntheory.multinomial"
            )
            f = getattr(import_module(m.__name__ + module), self.op)
            return f(*a[:2], kind=a[2]) if self.op == "stirling" else f(*a)
        if self.op in {"permutation", "group_order", "is_primitive"}:
            from importlib import import_module

            cb = import_module(m.__name__ + ".combinatorics")
            p, q = (cb.Permutation(x) for x in a)
            if self.op == "permutation":
                return [(p * q).array_form, (~p).array_form, p.order()]
            g = cb.PermutationGroup(p, q)
            return g.order() if self.op == "group_order" else g.is_primitive()
        if self.op == "linear":
            x, y = m.symbols("x y", integer=True)
            u, v, c = a
            result = m.diophantine(u * x + v * y - c)
            # Decode affine coefficients and retain a check that every expression
            # is exactly affine in a common single parameter.
            if not result:
                return []
            out = []
            for pair in result:
                params = set().union(*(e.free_symbols for e in pair))
                if len(params) != 1 or len(pair) != 2:
                    return ["bad parameterization"]
                (t,) = params
                b = [e.subs(t, 0) for e in pair]
                d = [e.subs(t, 1) - v for e, v in zip(pair, b, strict=True)]
                if any(
                    m.expand(e - u - v * t) != 0
                    for e, u, v in zip(pair, b, d, strict=True)
                ):
                    return ["not affine"]
                out.append([b, d])
            return out
        if self.op == "pell":
            from importlib import import_module

            dio = import_module(m.__name__ + ".solvers.diophantine.diophantine")
            return dio.diop_DN(a[0], 1)
        if self.op == "continued_fraction":
            return m.continued_fraction(m.Rational(*a))
        if self.op == "continued_fraction_periodic":
            return m.continued_fraction_periodic(*a)
        if self.op == "continued_fraction_reduce":
            return m.continued_fraction_reduce(a[0])
        if self.op in {"sqrt_mod", "nthroot_mod"}:
            return getattr(m, self.op)(*a, all_roots=True)
        if self.op == "npartitions":
            from importlib import import_module

            return import_module(m.__name__ + ".ntheory").npartitions(*a)
        if self.op == "primitive_root":
            return m.primitive_root(*a, smallest=True)
        return getattr(m, self.op)(*a)


def controls():
    for n in (-1, 0, 1, 2, 3, 4, 561, 1105, 1729, 3215031751, 4294967291):
        yield Case("isprime", [n])
    for n in (-1, 0, 1, -360, 2**24 * 3**12 * 17, 3215031751):
        yield Case("factorint", [n])
    for op, args in [
        ("prime", [0]),
        ("prevprime", [2]),
        ("primepi", [-4]),
        ("crt", [[6, 8], [1, 2]]),
        ("solve_congruence", [[6, 8], [1, 2]]),
        ("continued_fraction_periodic", [0, 1, 0]),
        ("binomial", [-10, 101]),
        ("binomial", [200, -1]),
        ("factorial", [0]),
        ("factorial", [-1]),
        ("catalan", [-1]),
        ("fibonacci", [-200]),
        ("lucas", [-200]),
        ("harmonic", [0, 0]),
        ("partition", [0]),
        ("partition", [-1]),
        ("npartitions", [0]),
        ("stirling", [0, 0, 2]),
        ("bell", [0]),
        ("multinomial_coefficients", [0, 0]),
    ]:
        yield Case(op, args)


def generate(seed, repeats):
    yield from controls()
    r = Random(seed)
    for i in range(repeats):
        n, k = r.randint(1, 2500), r.randint(0, 4)
        a, b = r.randint(-100, 100), r.randint(1, 80)
        m = r.randint(2, 150)
        unit = r.choice([j for j in range(1, m) if gcd(j, m) == 1])
        p = r.choice([3, 5, 7, 11, 17, 31, 73, 97, 257])
        mods = [r.randint(2, 19) for _ in range(3)]
        res = [b % j for j in mods] if i % 2 else [r.randrange(j) for j in mods]
        d = r.choice([2, 3, 5, 6, 7, 10, 11, 13, 17, 19, 23, 29, 31, 46])
        degree = r.randint(2, 6)
        x, y = list(range(degree)), list(range(degree))
        r.shuffle(x)
        r.shuffle(y)
        if i % 4 == 0:
            x = [(j + 1) % degree for j in range(degree)]
            y = list(range(degree))
        size = r.randint(100, 360)
        for op, args in [
            ("factorint", [n * (-1 if i % 2 else 1)]),
            ("primefactors", [-n]),
            ("divisors", [-n]),
            ("divisor_sigma", [n, k]),
            ("totient", [n]),
            ("reduced_totient", [n]),
            ("mobius", [n]),
            ("primepi", [n]),
            ("prime", [b * 7]),
            ("nextprime", [n, k + 1]),
            ("prevprime", [n + 3]),
            ("isprime", [n]),
            ("n_order", [unit, m]),
            ("primitive_root", [m]),
            ("discrete_log", [m, pow(unit, b, m) if i % 3 else a % m, unit]),
            ("sqrt_mod", [a, m]),
            ("nthroot_mod", [a if i % 2 else pow(unit, k + 1, m), k + 1, m]),
            ("legendre_symbol", [a, p]),
            ("jacobi_symbol", [a, 2 * b + 1]),
            ("kronecker_symbol", [a, b * (-1) ** i if i % 5 else 0]),
            ("crt", [mods, res]),
            ("solve_congruence", [mods, res]),
            ("continued_fraction", [a, b]),
            ("continued_fraction_periodic", [a, b, d]),
            ("continued_fraction_reduce", [[a, b, k + 1, d]]),
            ("linear", [b, -(k + 1), a]),
            ("pell", [d]),
            ("partition", [size]),
            ("npartitions", [n % 300]),
            ("binomial", [size * (-1) ** i, b]),
            ("factorial", [size]),
            ("multinomial_coefficients", [k + 1, b % 9]),
            ("stirling", [size, b, 1 + i % 2]),
            ("bell", [size]),
            ("catalan", [size]),
            ("fibonacci", [size * (-1) ** i]),
            ("lucas", [size * (-1) ** i]),
            ("harmonic", [size, k]),
            ("permutation", [x, y]),
            ("group_order", [x, y]),
            ("is_primitive", [x, y]),
        ]:
            yield Case(op, args)


def adversarial():
    for mods, residues in (
        ([4, 6], [0, 0]),
        ([6, 8], [4, 4]),
        ([7, 7], [0, 0]),
        ([4, 6, 9], [0, 0, 0]),
        ([4, 6], [2, 4]),
        ([4, 6], [1, 0]),
    ):
        yield Case("crt", [mods, residues])
        yield Case("solve_congruence", [mods, residues])
    r = Random(811)
    for m in (
        2,
        3,
        4,
        8,
        16,
        32,
        64,
        128,
        256,
        512,
        729,
        81,
        27,
        25,
        125,
        343,
        49,
        72,
        144,
        360,
    ):
        for k in (1, 2, 3, 4, 6, 8, 9, 17, 24):
            for a in (0, 1, -1, pow(2, k, m), pow(3, k, m), r.randrange(m)):
                yield Case("nthroot_mod", [a, k, m])
        for a in range(min(50, m)):
            yield Case("sqrt_mod", [a, m])
    for m in (1009, 2017, 4096, 65537):
        for b in range(2, 10):
            if gcd(m, b) == 1:
                yield Case("discrete_log", [m, pow(b, 789, m), b])
    for q in (2, 4, 6, 9, 11):
        for d in (2, 3, 4, 5, 23, 99):
            for p in (-50, -7, -2, 0, 3, 7, 50):
                yield Case("continued_fraction_periodic", [p, q, d])
