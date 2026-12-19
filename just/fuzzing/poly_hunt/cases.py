"""Paired polynomial probes, with constructive ground truth where useful."""

from dataclasses import dataclass
from random import Random


@dataclass(frozen=True)
class Case:
    op: str
    f: str
    g: str = ""
    domain: str = "ZZ"
    gens: str = "x"
    extra: tuple = ()

    def inputs(self, m):
        gens = tuple(m.Symbol(v) for v in self.gens.split())
        env = {v: x for v, x in zip(self.gens.split(), gens, strict=True)}
        env.update({k: getattr(m, k) for k in ("I", "Rational", "sqrt")})
        opts = {"domain": self.domain}
        if self.domain == "sqrt2":
            opts = {"extension": m.sqrt(2)}
        elif self.domain == "gaussian":
            opts = {"gaussian": True}
        elif self.domain.startswith("GF"):
            opts = {"modulus": int(self.domain[3:])}

        def read(s):
            return eval(s, env)  # generated expressions or trusted local replay

        return gens, opts, read, read(self.f), read(self.g) if self.g else None

    def produce(self, m):
        gens, opts, read, f, g = self.inputs(m)
        if self.op == "groebner":
            return list(m.groebner([f, g], *gens, **opts))
        if self.op == "roots":
            return list(m.roots(f, gens[0]).items())
        if self.op == "CRootOf":
            return m.CRootOf(f, self.extra[0])
        if self.op == "real_roots":
            return m.real_roots(f)
        p = m.Poly(f, *gens, **opts)
        if self.op == "nroots":
            return p.nroots(n=20, maxsteps=100)
        if self.op == "count_roots":
            return p.count_roots(*(read(s) for s in self.extra))
        if g is None:
            return getattr(m, self.op)(f, *gens, **opts)
        q = m.Poly(g, *gens, **opts)
        if self.op in ("div", "rem"):
            # Exercise ring division, not auto-promotion to QQ.
            return getattr(p, self.op)(q, auto=False)
        return getattr(p, self.op)(q)


def controls():
    yield Case("count_roots", "(x-1)*(x-9)", extra=("Rational(1,2)", "Rational(3,2)"))
    yield Case(
        "count_roots",
        "(2*x-1)**2*(x+4)*(x-9)",
        extra=("Rational(1,2)", "Rational(3,2)"),
    )


def historical_adoptions():
    yield Case("resultant", "x", "x**3+1")
    for op in ("sqf", "sqf_list"):
        yield Case(op, "(x-1)*(x+2)", domain="GF 3")


def generate(seed=8819, repeats=12):
    for domain in ("ZZ", "QQ", "GF 3"):
        for op in ("factor", "factor_list"):
            yield Case(op, "(x**2+1)**2*(x-1)", domain=domain)
    rng = Random(seed)
    for i in range(repeats):
        a, b, c = rng.sample(range(1, 7), 3)
        for domain in ("ZZ", "QQ", "GF 7", "GF 3", "sqrt2", "gaussian"):
            w = {"QQ": "Rational(1,2)", "sqrt2": "sqrt(2)", "gaussian": "I"}.get(
                domain, "1"
            )
            for gens in ("x", "x y"):
                z = "y" if gens == "x y" else "1"
                h = f"(x+({w})*{z}+{a})"
                j = f"(x-({w})*{z}-{b})"
                # Second factor monic in x and degree one: irreducible in K[x,y].
                # Multiplicity can be inseparable in characteristic 3.
                f = f"-2*{h}**{i % 3 + 1}*{j}"
                g = f"{h}*({c}*x+{z}+1)"
                for op in ("factor", "factor_list", "sqf", "sqf_list"):
                    # Pinned does not implement multivariate GF factoring.
                    if gens != "x" and domain.startswith("GF"):
                        continue
                    yield Case(op, f, domain=domain, gens=gens)
                for op in ("gcd", "lcm", "cofactors", "div", "rem", "pdiv", "prem"):
                    if gens != "x" and op in ("pdiv", "prem"):
                        continue
                    if domain.startswith("GF") and c % int(domain[3:]) == 0:
                        continue
                    yield Case(op, f, g, domain, gens, (h, f"({c}*x+{z}+1)"))
                f = f"x**{1 + 2 * (i % 2)}+{a}*({w})*{z}"
                g = f"x**{3 + 2 * (i % 2)}+{b}*x+{c}*{z}"
                for lhs, rhs in ((f, g), (g, f)):
                    for op in ("resultant", "subresultants"):
                        yield Case(op, lhs, rhs, domain, gens)
                yield Case("discriminant", g, domain=domain, gens=gens)
                if gens != "x" and domain != "ZZ":
                    g0 = f"x-{a}*y+({w})"
                    g1 = f"y**2+{b}*y+{c}"
                    yield Case(
                        "groebner", f"({g0})+x*y*({g1})", g1, domain, gens, (g0, g1)
                    )
        f = f"(x-{a})**2*(x+{b})*(x**2-{c + 6})*(x**2+{c})"
        for op in ("roots", "real_roots", "count_roots"):
            extra = (
                ("Rational(-3,2)", f"Rational({2 * a + 1},2)")
                if op == "count_roots"
                else ()
            )
            yield Case(op, f, extra=extra)
        f = f"x**5-x-{a}"
        yield Case("nroots", f)
        # Irreducible examples with one real root; certify index 0 by Sturm.
        yield Case("CRootOf", f, extra=(0,))
        yield Case("real_roots", f)
