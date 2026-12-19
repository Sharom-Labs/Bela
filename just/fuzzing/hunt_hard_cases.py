"""Seeded branch-sensitive and test-grammar inputs for the audited hunts."""

import ast
import random
from dataclasses import replace


def affine(text, variables):
    """Rewrite free names in fixture expressions (not strings/function names)."""

    class Substitute(ast.NodeTransformer):
        def visit_Name(self, node):
            if node.id in variables:
                return ast.parse(variables[node.id], mode="eval").body
            return node

    return ast.unparse(Substitute().visit(ast.parse(text, mode="eval")))


def cases(m, family, seed, size, ordinary):
    rng = random.Random(seed)
    if family == "solve":
        upstream = [
            c
            for c in m.upstream()
            if c.id
            not in {
                "up-linsolve-1659",
                "up-nonlinsolve-1834",
                "up-nonlinsolve-1922",
                "up-nonlinsolve-1941",
            }
        ]
    else:
        upstream = [
            c
            for c in m.corpus(877)
            if c.source.startswith(
                ("test_limits.py", "test_nseries.py", "test_series.py")
            )
        ]
    # The last three modulo slots alone would exclude linsolve from
    # the legacy-control mixture (the older generator has period ten).
    linear = (c for c in ordinary(m, family, seed, size) if c.fn == "linsolve")
    for i, base in enumerate(ordinary(m, family, seed, size)):
        k = i % 20
        key = f"hard-{family}-{seed}-{i:04}"
        b = rng.randint(1, 7)
        a = rng.randint(-12, 12)
        d = rng.choice(("+", "-"))
        n = rng.randint(2, 5)
        c = rng.randint(1, 8)
        if k >= 17:
            if family == "solve" and k == 17:
                base = next(linear)
            yield replace(base, id=key, source="control:scale-template")
        elif k >= 10:
            fixture = rng.choice(upstream)
            if family == "solve":
                v = fixture.vars.split()
                transforms = {
                    name: f"({rng.choice((1, 1, 2, -1))}*{name}-({rng.randint(-3, 3)}))"
                    for name in v
                }
                eq = fixture.eq
                eq = (
                    affine(eq, transforms)
                    if isinstance(eq, str)
                    else tuple(affine(e, transforms) for e in eq)
                )
                yield replace(
                    fixture, id=key, eq=eq, source=f"grammar:{fixture.source}"
                )
            else:
                # Keep the singularity and its direction under a positive affine
                # change of variable. Mutate the requested jet order separately.
                shift = a if fixture.point in ("0", "1", "5") else 0
                point = str(int(fixture.point) + shift) if shift else fixture.point
                scale = rng.randint(1, 3)
                transform = (
                    f"({scale}*x)"
                    if fixture.point in ("oo", "-oo")
                    else f"(({fixture.point})+{scale}*(x-({point})))"
                )
                f = affine(fixture.f, {"x": transform})
                yield replace(
                    fixture,
                    id=key,
                    f=f,
                    point=point,
                    n=n,
                    source=f"grammar:{fixture.source}",
                )
        elif family == "solve":
            u = f"(x-({a}))"
            if k < 6:
                text = (
                    f"log({u})+log({u}+{b})",
                    f"log(x-{b})+log(x+{b})",
                    f"log({u})+log({u}+{b})",
                    f"log(x-{b})+log(x+{b})",
                    f"{u}**Rational(1,3)+{c}",
                    f"{u}**Rational(2,3)-{c * c}",
                )[k]
                yield m.Case(
                    key, "solveset", text, real=k >= 2, source="stress:principal"
                )
            elif k == 6:
                yield m.Case(
                    key,
                    "solve",
                    f"sqrt(sqrt({u}+{b})+{c})-{b + c}",
                    source="stress:nested-radical",
                )
            elif k == 7:
                yield m.Case(
                    key,
                    "solveset",
                    f"sin({b}*{u})",
                    real=True,
                    source="stress:periodic-inverse",
                )
            elif k == 8:
                yield m.Case(
                    key,
                    "solve",
                    f"{u}**2-{b * b}",
                    facts={"x": {"positive": True}},
                    source="stress:assumptions",
                )
            else:
                yield m.Case(
                    key,
                    "solveset",
                    f"Piecewise(({u}-{b},x>={a}),({u}+{b},True))",
                    real=True,
                    source="stress:piecewise",
                )
        else:
            if k < 4:
                point = "0" if k < 3 else "oo"
                arg = f"({b}/x+{a})" if k < 3 else f"({b}*x+{a})"
                yield m.Case(
                    key,
                    f"sin({arg})**2+cos({arg})**2",
                    point=point,
                    side=("+", "-", "+-", "+")[k],
                    proof="unit-circle",
                    source="stress:correlation",
                )
            elif k == 4:
                yield m.Case(
                    key,
                    f"log(x-{b})",
                    point=str(b - 1),
                    side=d,
                    source="stress:branch-cut",
                )
            elif k == 5:
                yield m.Case(
                    key,
                    f"{b}/(x-({a}))",
                    point=str(a),
                    side="+-",
                    source="stress:sphere-endpoint",
                )
            elif k == 6:
                yield m.Case(
                    key,
                    f"Piecewise(({b}+x,x<a),({c}+x,True))",
                    side=d,
                    positive_a=True,
                    source="stress:piecewise",
                )
            elif k == 7:
                yield m.Case(
                    key,
                    f"sqrt(1+sqrt(1+{b}*a*x))",
                    "nseries",
                    side=d,
                    n=n,
                    positive_a=True,
                    source="stress:nested-radical",
                )
            elif k == 8:
                yield m.Case(
                    key,
                    f"(exp({b}*x)-1-{b}*x)/x**2",
                    side=d,
                    source="stress:cancellation",
                )
            else:
                yield m.Case(
                    key,
                    f"atan({b}*x+{a})",
                    point=rng.choice(("oo", "-oo")),
                    source="stress:inverse-endpoint",
                )
