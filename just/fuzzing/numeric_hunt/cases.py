"""Paired expression and independent Arb recipes at exact input points."""

from dataclasses import dataclass
from random import Random

from flint import acb


@dataclass(frozen=True)
class Case:
    family: str
    regime: str
    digits: int
    api: str
    j: int

    def point(self, q, i):
        eps = q(1, 10 ** (8 + self.j % 45))
        return {
            "regular": q(11 + self.j % 19, 17) + i * q(3, 11),
            "above": -q(13 + self.j % 17, 8) + i * eps,
            "below": -q(13 + self.j % 17, 8) - i * eps,
            "cut_above": q(13 + self.j % 17, 8) + i * eps,
            "cut_below": q(13 + self.j % 17, 8) - i * eps,
            "pole": -q(1 + self.j % 6, 1) + eps,
            "large": q(30 + self.j % 200, 1) + i * q(1, 7),
            "cancel": eps,
        }[self.regime]

    def produce(self, m):
        f = self.family
        z = self.point(m.Rational, m.I)
        q = m.Rational
        order = 1 + self.j % 3
        branch = self.j % 5 - 2
        if f == "cancel":
            e = m.Add(m.exp(z), -1, evaluate=False)
        elif f == "log1p":
            e = m.log(1 + z, evaluate=False)
        elif f == "nearw":
            e = m.LambertW(-1 / m.E + z, -1 if self.j % 2 else 0, evaluate=False)
        elif f == "zetapole":
            e = m.zeta(1 + z, evaluate=False)
        elif f == "hypsum30591":
            k = m.Symbol("k", integer=True, positive=True)
            e = m.Sum(m.Float(1.9) ** k / m.factorial(k), (k, 0, m.oo))
        elif f == "airyrange":
            e = m.airyai(2**64 + 1)
        elif f == "meijerg":
            e = m.meijerg([], [], [q(1, 3), q(2, 3)], [], z)
        elif f == "hyper":
            e = m.hyper([q(2, 7), q(3, 5)], [q(8, 7)], z)
        elif f in ("besselj", "bessely", "besseli", "besselk"):
            e = getattr(m, f)(q(2, 7), z)
        elif f in ("polygamma", "LambertW", "polylog", "lerchphi", "elliptic_pi"):
            args = {
                "polygamma": (order, z),
                "LambertW": (z, branch),
                "polylog": (q(7, 3), z),
                "lerchphi": (z, q(7, 3), q(5, 4)),
                "elliptic_pi": (q(2, 7), z),
            }[f]
            e = getattr(m, f)(*args)
        else:
            e = getattr(m, f)(z, evaluate=False)
        return str(e), (
            m.N(e, self.digits) if self.api == "N" else e.evalf(self.digits)
        )

    def oracle(self):
        from flint import fmpq

        def q(a, b):
            return acb(fmpq(a, b))

        z = self.point(q, acb(0, 1))
        f = self.family
        if f == "cancel":
            return z.expm1()
        if f == "log1p":
            return z.log1p()
        if f == "nearw":
            return (z - 1 / acb(1).exp()).lambertw(-1 if self.j % 2 else 0)
        if f == "zetapole":
            return (1 + z).zeta()
        if f == "hypsum30591":
            return q(*(1.9).as_integer_ratio()).exp()
        if f == "airyrange":
            return acb(2**64 + 1).airy_ai()
        if f == "meijerg":
            # G^{2,0}_{0,2}(z | a,b) = 2 z^((a+b)/2) K_(a-b)(2 sqrt(z)).
            root = z.sqrt()
            return 2 * root * (2 * root).bessel_k(q(1, 3))
        if f == "hyper":
            return z.hypgeom([q(2, 7), q(3, 5)], [q(8, 7)])
        if f in ("besselj", "bessely", "besseli", "besselk"):
            return getattr(z, "bessel_" + f[-1])(q(2, 7))
        if f == "polygamma":
            value = z.polygamma(1 + self.j % 3)
            return acb(value.real) if z.imag.is_zero() else value
        if f == "LambertW":
            return z.lambertw(self.j % 5 - 2)
        if f == "polylog":
            return z.polylog(q(7, 3))
        if f == "lerchphi":
            return z.lerch_phi(q(7, 3), q(5, 4))
        if f == "elliptic_pi":
            return acb.elliptic_pi(q(2, 7), z)
        if f == "erf" and self.regime == "large":
            return 1 - z.erfc()
        return getattr(
            z,
            {"loggamma": "lgamma", "airyai": "airy_ai", "airybi": "airy_bi"}.get(f, f),
        )()


FAMILIES = {
    **dict.fromkeys(
        ("sin", "cos", "exp", "log", "sqrt", "atan"),
        ("regular", "above", "below", "large"),
    ),
    **dict.fromkeys(
        ("gamma", "loggamma", "polygamma"),
        ("regular", "pole", "above", "below", "large"),
    ),
    **dict.fromkeys(
        (
            "erf",
            "erfc",
            "erfi",
            "airyai",
            "airybi",
            "besselj",
            "bessely",
            "besseli",
            "besselk",
        ),
        ("regular", "above", "below", "large"),
    ),
    **dict.fromkeys(
        (
            "hyper",
            "meijerg",
            "elliptic_e",
            "elliptic_k",
            "elliptic_pi",
            "LambertW",
            "polylog",
            "lerchphi",
            "zeta",
        ),
        ("regular", "above", "below", "large"),
    ),
    **dict.fromkeys(("cancel", "log1p", "nearw", "zetapole"), ("cancel",)),
}


for family in (
    "hyper",
    "elliptic_e",
    "elliptic_k",
    "elliptic_pi",
    "polylog",
    "lerchphi",
):
    FAMILIES[family] += ("cut_above", "cut_below")


def generate(seed, repeats):
    r = Random(seed)
    for f, regimes in FAMILIES.items():
        for regime in regimes:
            for k in range(repeats):
                yield Case(
                    f,
                    regime,
                    (15, 30, 50, 80)[k % 4],
                    ("N", "evalf")[k % 2],
                    r.randrange(1000),
                )


def controls():
    yield Case("hypsum30591", "regular", 15, "evalf", 0)
    yield Case("airyrange", "regular", 15, "evalf", 0)
    for j in (22, 42):
        yield Case("log1p", "cancel", 30, "evalf", j)
