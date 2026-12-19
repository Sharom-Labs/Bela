"""Symbolic producers. Only static expressions are evaluated, not replay text."""

from dataclasses import dataclass
from importlib import import_module
from random import Random

# action, original expression, sampling domain
SPECIAL = {
    "hyper_power": ("hyperexpand", "hyper([a], [], z)", "cut"),
    "hyper_log": ("hyperexpand", "hyper([1,1], [2], z)", "cut"),
    "hyper_elliptic": ("hyperexpand", "hyper([Rational(1,2)]*2, [1], z)", "cut"),
    "hyper_boundary": ("hyperexpand", "hyper([1,1], [3], z)", "one"),
    "hyper_confluent": (
        "hyperexpand",
        "hyper([Rational(1,2)], [Rational(3,2)], -z*z)",
        "cut",
    ),
    "hyper_cancel": ("simplify", "hyper([a, 1], [a], z)", "cut"),
    "meijer_exp": ("hyperexpand", "meijerg([], [], [0], [], z)", "cut"),
    "meijer_log": ("hyperexpand", "meijerg([1,1], [], [1], [0], z)", "cut"),
    "meijer_simplify": ("simplify", "meijerg([], [], [a], [], z)", "cut"),
    "gamma_shift": ("expand_func", "gamma(z+3)", "cut"),
    "beta_shift": ("expand_func", "beta(z+1,a)", "cut"),
    "beta_gamma": ("rewrite:gamma", "beta(z,a)", "cut"),
    "erf_gamma": ("rewrite:uppergamma", "erf(z)", "cut"),
    "ei_li": ("rewrite:li", "Ei(z)", "wide"),
    "ei_gamma": ("rewrite:uppergamma", "Ei(z)", "cut"),
    "si_expint": ("rewrite:expint", "Si(z)", "cut"),
    "ci_expint": ("rewrite:expint", "Ci(z)", "cut"),
    "bessel_ji": ("rewrite:besseli", "besselj(a,z)", "cut"),
    "bessel_ij": ("rewrite:besselj", "besseli(a,z)", "cut"),
    "bessel_ki": ("rewrite:besseli", "besselk(a,z)", "cut"),
    "airy_j": ("rewrite:besselj", "airyai(z)", "cut"),
    "airy_i": ("rewrite:besseli", "airybi(z)", "cut"),
    "legendre_h": ("rewrite:hyper", "legendre(5,z)", "cut"),
    "hermite_h": ("rewrite:hyper", "hermite(6,z)", "cut"),
    "elliptic_h": ("rewrite:hyper", "elliptic_k(z)", "cut"),
    "elliptic_e": ("rewrite:hyper", "elliptic_e(z)", "cut"),
    "elliptic_boundary": ("rewrite:hyper", "elliptic_e(z)", "one"),
    "gammasimp": ("gammasimp", "gamma(z)*gamma(1-z)", "cut"),
    "combsimp": ("combsimp", "binomial(n,k)/binomial(n+1,k)", "count"),
    "poly_shift": ("expand_func", "polygamma(1,z+3)", "cut"),
    "poly_zeta": ("rewrite:zeta", "polygamma(2,z)", "cut"),
    "zeta_even": ("value", "zeta(2*k)", "count"),
    "zeta_hurwitz": ("expand_func", "zeta(3,Rational(1,2))", "count"),
    "zeta_reflect": (
        "value",
        "2**z*pi**(z-1)*sin(pi*z/2)*gamma(1-z)*zeta(1-z)",
        "zeta",
    ),
    "polylog_expand": ("expand_func", "polylog(1,z)", "cut"),
    "polylog_minus": ("value", "polylog(k,-1)", "count"),
}


@dataclass
class Case:
    op: str
    args: list

    def produce(self, m):
        if self.op in SPECIAL:
            action, source, domain = SPECIAL[self.op]
            z = m.Symbol("z") if domain not in ("one", "zeta") else point(m, self.args)
            a = m.Rational(self.args[2], 3)
            n, k = self.args[3:5]
            k = max(2, k) if self.op in ("zeta_even", "polylog_minus") else k
            env = {
                name: getattr(m, name)
                for name in (
                    "Rational",
                    "hyper",
                    "meijerg",
                    "gamma",
                    "beta",
                    "erf",
                    "Ei",
                    "Si",
                    "Ci",
                    "besselj",
                    "besseli",
                    "besselk",
                    "airyai",
                    "airybi",
                    "legendre",
                    "hermite",
                    "elliptic_k",
                    "elliptic_e",
                    "binomial",
                    "polylog",
                    "polygamma",
                    "zeta",
                    "sin",
                    "pi",
                )
            }
            raw = eval(
                source,
                {"__builtins__": {}},
                env | {"z": z, "a": a, "n": m.Integer(n), "k": m.Integer(k)},
            )
            if action == "value":
                return raw
            if action.startswith("rewrite:"):
                return raw.rewrite(getattr(m, action.split(":")[1]))
            return getattr(m, action)(raw)
        return stats(self, m)


def point(m, args):
    x, y = args[:2]
    return m.Rational(x, 8) + m.I * m.Rational(y, 16384)


def stats(c, m):
    s = import_module(m.__name__ + ".stats")
    dist, op = c.op.split(":")
    n, p, i, k = c.args
    if dist == "binomial":
        x = s.Binomial("X", n, m.Rational(p, 8))
        t = m.Integer(i)
    elif dist == "die":
        x = s.Die("X", n)
        t = m.Integer(i)
    elif dist == "uniform":
        x = s.Uniform("X", 0, n)
        t = m.Rational(i, 2)
    else:
        x = s.Beta("X", n, p)
        t = m.Rational(i, 8)
    q = x
    if op == "density":
        return s.density(q)(t)
    if op == "cdf":
        result = s.cdf(q)
        if isinstance(result, dict):
            return (
                result[max((v for v in result if v <= t), default=None)]
                if any(v <= t for v in result)
                else m.S.Zero
            )
        return result(t)
    if op == "E":
        return s.E(q)
    if op == "variance":
        return s.variance(q)
    if op == "moment":
        return s.moment(q, k)
    if op == "P":
        return s.P(q <= t)
    if op == "conditional":
        return s.P(q <= t, q > (m.Integer(1) if dist == "die" else m.Rational(1, 4)))
    if op == "transformed":
        return s.E((2 * q - 1) ** 2)
    if op == "transformed_density":
        return s.density(2 * q - 1)(2 * t - 1)
    if op == "given_E":
        return s.E(q, q > (m.Integer(1) if dist == "die" else m.Rational(1, 4)))
    raise AssertionError(op)


def controls():
    for y in (-114688, -65536, -51472, -51471, 0, 51471, 51472, 65536, 114688):
        yield Case("ei_li", [8, y, 2, 8, 3])
    for op, (_, _, domain) in SPECIAL.items():
        yield Case(
            op,
            [
                8 if domain == "one" else -4 if domain == "zeta" else 11,
                0 if domain in ("one", "zeta", "count") else 1,
                2,
                8,
                3,
            ],
        )
    for d, n, p in [
        ("uniform", 4, 3),
        ("beta", 2, 3),
        ("die", 6, 0),
        ("binomial", 7, 0),
        ("binomial", 7, 8),
    ]:
        for op in (
            "density",
            "cdf",
            "P",
            "E",
            "variance",
            "moment",
            "conditional",
            "transformed",
            "transformed_density",
            "given_E",
        ):
            if d == "binomial" and op in ("conditional", "given_E"):
                continue
            for i in (
                [0, n, n + 1]
                if d in ("die", "binomial") and op in ("density", "cdf", "P")
                else [2]
            ):
                yield Case(d + ":" + op, [n, p, i, 2])


def generate(seed, repeats):
    yield from controls()
    r = Random(seed)
    for j in range(repeats):
        for op, (_, _, domain) in SPECIAL.items():
            x, y = (
                (8, 0)
                if domain == "one"
                else (r.choice([-7, -5, -3, -1]), 0)
                if domain == "zeta"
                else (
                    r.choice([-19, -12, -4, 3, 7, 9, 12, 21]),
                    r.choice([-257, -1, 1, 257]),
                )
            )
            yield Case(
                op, [x, y, r.choice([1, 2, 4, 5, 6]), r.randint(6, 16), r.randint(2, 5)]
            )
        for d in ("uniform", "beta", "die", "binomial"):
            n, p = r.randint(2, 6), r.randint(1, 6)
            i = (
                r.randint(-1, 2 * n + 1)
                if d == "uniform"
                else r.randint(-1, 9)
                if d == "beta"
                else r.randint(0, n + 1)
            )
            for op in (
                "density",
                "cdf",
                "P",
                "E",
                "variance",
                "moment",
                "conditional",
                "transformed",
                "transformed_density",
                "given_E",
            ):
                if d == "binomial" and op in ("conditional", "given_E"):
                    continue
                yield Case(d + ":" + op, [n, p, i, 2 + j % 3])
