"""Independent exact checks for explicit rational ODE answers and jets.

No checkodesol or solver-side certificates. Check every branch of a scalar
answer; a zero residual here does not certify completeness of the family.
"""

import argparse
import json
from pathlib import Path

from .ode_corpus import CACHE, load
from .ode_replay_matrix import candidate_digest
from .ode_syntax import Constructor


def check_scalar(s, ode, func, ics, result, *, requested_centre=None):
    if not isinstance(ode, s.Expr | s.Equality):
        return {"verdict": "unsupported", "reason": "not a scalar equation"}
    if func is None:
        targets = {d.expr for d in ode.atoms(s.Derivative)}
        if len(targets) != 1:
            return {"verdict": "unsupported", "reason": "ambiguous dependent variable"}
        func = targets.pop()
    if not getattr(func, "is_Function", False) or len(func.args) != 1:
        return {"verdict": "unsupported", "reason": "not a scalar dependent variable"}
    branches = result if isinstance(result, (list, tuple)) else [result]
    reports = [check_branch(s, ode, func, ics, eq, requested_centre) for eq in branches]
    verdicts = {r["verdict"] for r in reports}
    verdict = (
        "refuted"
        if "refuted" in verdicts
        else "residual-zero"
        if verdicts == {"residual-zero"}
        else "unsupported"
    )
    return {"verdict": verdict, "branches": reports}


def check_branch(s, ode, func, ics, eq, requested_centre):
    def unsupported(reason):
        return {"verdict": "unsupported", "reason": reason}

    if not isinstance(eq, s.Equality):
        return unsupported("not an equality")
    if not ics and (
        principal_complex_quadrature(s, ode, func, eq)
        or verify_radial_tangent_chart(s, ode, func, eq)
    ):
        return {"verdict": "residual-zero", "scope": "regular principal radical chart"}
    if not ics and verify_principal_atan_drift(s, ode, func, eq):
        return {"verdict": "residual-zero", "scope": "principal arctangent chart"}
    if not ics and verify_symbolic_bernoulli(s, ode, func, eq):
        return {
            "verdict": "residual-zero",
            "scope": "principal Bernoulli parameter regimes",
        }
    if eq.lhs != func:
        if not ics and (
            implicit_linear_slope(s, ode, func, eq)
            or implicit_translated_root(s, ode, func, eq)
            or implicit_trig_drift(s, ode, func, eq)
            or implicit_homogeneous_radius(s, ode, func, eq)
            or implicit_normalized_separation(s, ode, func, eq)
            or implicit_clairaut_slope_root(s, ode, func, eq)
            or implicit_affine_radical_slope(s, ode, func, eq)
            or implicit_reverse_secant(s, ode, func, eq)
            or implicit_rational_slope(s, ode, func, eq)
            or implicit_bernoulli_power(s, ode, func, eq)
        ):
            return {"verdict": "residual-zero", "scope": "regular implicit chart"}
        return unsupported("not an explicit solution")
    if eq.rhs.has(func.func):
        return unsupported("self-referential explicit solution")
    x = func.args[0]
    if not x.is_Symbol:
        return unsupported("non-symbol coordinate")
    rhs = eq.rhs
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivatives = residual.atoms(s.Derivative)
    if any(d.expr != func or any(v != x for v in d.variables) for d in derivatives):
        return unsupported("other derivatives")
    order = rhs.getO() if rhs.has(s.Order) else None
    if order is None and rhs.has(s.Order):
        return unsupported("nested order term")
    if order is not None:
        if order.variables != (x,) or not order.getn().is_Integer:
            return unsupported("order scale")
        centre, depth = order.point[0], int(order.getn())
        if requested_centre is not None and centre != requested_centre:
            return unsupported("different expansion centre")
        if not 1 <= depth <= 32:
            return unsupported("jet depth")
        rhs = rhs.removeO()
    # Keep differentiation in the reference engine, but do not use its ODE
    # solver or verifier. Reject powers/floating coefficients outside the
    # exact polynomial/rational fragment before comparing coefficients.
    symbols = sorted(
        (residual.free_symbols | rhs.free_symbols) - {x}, key=s.default_sort_key
    )
    gens = (x, *symbols)
    if rhs.has(s.Float) or residual.has(s.Float):
        return unsupported("floating coefficient")
    if not rhs.is_rational_function(*gens) and not (
        order is not None and analytic_at(s, rhs, x, centre)
    ):
        if order is None:
            if witness := analytic_ivp_witness(s, residual, func, rhs, ics):
                return {"verdict": "refuted", **witness}
            if explicit_regular_identity(s, residual, func, rhs, ics):
                scope = (
                    "regular explicit chart and IVP"
                    if ics
                    else "regular explicit chart"
                )
                return {"verdict": "residual-zero", "scope": scope}
            if not ics and explicit_real_lambert_identity(s, residual, func, rhs):
                return {
                    "verdict": "residual-zero",
                    "scope": "positive Lambert argument",
                }
            if not ics and explicit_guarded_hyperbola(s, residual, func, rhs):
                return {
                    "verdict": "residual-zero",
                    "scope": "principal hyperbolic charts",
                }
            if not ics and (
                explicit_guarded_sine(s, residual, func, rhs)
                or explicit_guarded_reciprocal(s, residual, func, rhs)
                or explicit_guarded_curvature(s, residual, func, rhs)
                or explicit_guarded_circular_slope(s, residual, func, rhs)
                or explicit_guarded_homogeneous_root(s, residual, func, rhs)
                or explicit_guarded_radical_linear(s, residual, func, rhs)
                or explicit_guarded_derivative_radical(s, residual, func, rhs)
                or explicit_guarded_affine_radical(s, residual, func, rhs)
            ):
                return {
                    "verdict": "residual-zero",
                    "scope": "principal derivative chart",
                }
            if exact_real_junction(s, residual, func, rhs, ics):
                return {"verdict": "residual-zero", "scope": "real junction and IVP"}
        return unsupported("nonrational solution")
    formal = {func: rhs, **{d: rhs.diff(x, d.derivative_count) for d in derivatives}}
    if order is not None:
        unknown = [s.Dummy() for _ in formal]
        linear = residual.xreplace(dict(zip(formal, unknown, strict=True)))
        if not linear.is_polynomial(*unknown):
            return unsupported("nonpolynomial differential equation")
        poly = s.Poly(linear, *unknown)
        if poly.total_degree() != 1:
            return unsupported("nonlinear jet tail")
        t = s.Dummy("t")
        shift = {x: centre + t}
        bounds = []
        for derivative, marker in zip(formal, unknown, strict=True):
            coeff = poly.coeff_monomial(marker)
            if not coeff:
                continue
            if coeff.is_rational_function(*gens):
                valuation = rational_valuation(s, coeff.xreplace(shift), t)
            elif analytic_at(s, coeff, x, centre):
                valuation = 0  # Conservative: a zero only raises the known cutoff.
            else:
                return unsupported("nonrational jet coefficient")
            nderiv = derivative.derivative_count if derivative in derivatives else 0
            bounds.append(depth - nderiv + valuation)
        if not bounds:
            return unsupported("no tail bound")
    r = residual.xreplace(formal)
    evidence = {}
    if r.is_rational_function(*gens):
        r = s.cancel(r)
        if r and order is None:
            evidence = {"residual": str(r)}
        elif r and order is not None:
            numerator, denominator = s.fraction(s.cancel(r.xreplace(shift)))
            p, q = s.Poly(numerator, t), s.Poly(denominator, t)
            a, b = p.monoms()[-1][0], q.monoms()[-1][0]
            if a - b < min(bounds):
                evidence = {
                    "degree": a - b,
                    "coefficient": str(s.cancel(p.nth(a) / q.nth(b))),
                    "cutoff": int(min(bounds)),
                }
    elif order is not None and analytic_at(s, r, x, centre) and min(bounds) > 0:
        # Direct differentiation of the substituted ODE, not a solution
        # recurrence. A known nonzero jet coefficient refutes the answer.
        for degree in range(int(min(bounds))):
            coefficient = s.expand(
                r.diff(x, degree).subs(x, centre) / s.factorial(degree)
            )
            if coefficient == 0:
                continue
            if coefficient.is_zero is not False:
                if not symbols or not coefficient.is_polynomial(*symbols):
                    return unsupported("analytic residual coefficient not decidable")
                terms = [s.simplify(c) for c in s.Poly(coefficient, *symbols).coeffs()]
                if all(c == 0 for c in terms):
                    continue
                if not any(c.is_zero is False for c in terms):
                    return unsupported("analytic residual coefficient not decidable")
            evidence = {
                "degree": degree,
                "coefficient": str(coefficient),
                "cutoff": int(min(bounds)),
            }
            break
    else:
        return unsupported("nonrational residual")
    conditions = []
    unchecked = []
    for condition, value in (ics or {}).items():
        if isinstance(condition, s.Subs):
            derivative = condition.expr
            if (
                not isinstance(derivative, s.Derivative)
                or derivative.expr != func
                or condition.variables != (x,)
            ):
                unchecked.append("unrecognized derivative IC")
                continue
            point, degree = condition.point[0], derivative.derivative_count
        elif condition.func == func.func:
            point, degree = condition.args[0], 0
        else:
            unchecked.append("unrecognized IC")
            continue
        if order is not None and (point != centre or degree >= depth):
            unchecked.append("IC outside known jet")
            continue
        delta = s.cancel(rhs.diff(x, degree).subs(x, point) - value)
        if delta.has(s.zoo, s.nan, s.oo, -s.oo) or not delta.is_rational_function(
            *gens
        ):
            unchecked.append("condition not exact rational")
            continue
        if delta:
            conditions.append(str(delta))
    if evidence or conditions:
        report = {"verdict": "refuted", **evidence, "condition_residuals": conditions}
        if unchecked:
            report["unchecked_conditions"] = unchecked
        return report
    if unchecked:
        return unsupported("; ".join(unchecked))
    return {"verdict": "residual-zero"}


def implicit_linear_slope(s, ode, f, relation):
    """Check an implicit curve without inverting the dependent variable."""
    (x,) = f.args
    if not x.is_Symbol or relation.has(s.Order, s.Float, s.Piecewise):
        return False
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    v = f.diff(x)
    if residual.atoms(s.Derivative) != {v}:
        return False
    u, slope = s.Dummy("u"), s.Dummy("v")
    source = residual.xreplace({f: u, v: slope})
    # Clearing an ODE denominator would admit curves lying entirely on a
    # deleted divisor. Restrict this identity check to polynomial ODEs.
    if not source.is_polynomial(x, u, slope) or s.degree(source, slope) != 1:
        return False
    curve = (relation.lhs - relation.rhs).xreplace({f: u})
    if not curve.has(u) or curve.has(f.func):
        return False
    a, b = curve.diff(x), curve.diff(u)
    gens = (
        x,
        u,
        *sorted(
            (a.free_symbols | b.free_symbols | source.free_symbols) - {x, u, slope},
            key=s.default_sort_key,
        ),
    )
    if (
        not a.is_rational_function(*gens)
        or not b.is_rational_function(*gens)
        or s.cancel(b) == 0
    ):
        return False
    at_slope = source.subs(slope, -a / b)
    return bool(at_slope.is_rational_function(*gens) and s.cancel(at_slope) == 0)


def verify_radial_tangent_chart(s, ode, f, relation):
    """Verify the polar reduction of the audited quadratic slope family."""
    (x,) = f.args
    if not x.is_Symbol or s.count_ops(ode) + s.count_ops(relation) > 130:
        return False
    p = f.diff(x)
    r = s.sqrt(x**2 + f**2)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    params = source.free_symbols - {x}
    if len(params) != 1 or not source.has(r):
        return False
    (a,) = params
    cross, dot = x * p - f, x + f * p
    expected = a**2 * r * (1 + p**2) - cross**2
    if s.expand(source) not in (s.expand(expected), -s.expand(expected)):
        return False
    if relation.lhs == r and relation.rhs == a**2:
        # The circle gives p=-x/y on graph charts. The residual
        # there is (a**2-r)*r**3/y**2, zero on this level set.
        actual = expected.xreplace({p: -x / f})
        return s.cancel(actual - (a**2 - r) * r**3 / f**2) == 0
    if relation.lhs == f:
        if not isinstance(relation.rhs, s.Piecewise) or len(relation.rhs.args) != 1:
            return False
        ((body, guard),) = relation.rhs.args
        if guard != s.Eq(a, 0) or not (body / x).cancel().is_Symbol:
            return False
        return s.expand(expected.xreplace({p: body.diff(x), f: body, a: 0})) == 0
    if not isinstance(relation.lhs, s.Piecewise) or len(relation.lhs.args) != 1:
        return False
    if not relation.rhs.is_Symbol or relation.rhs in (a, x):
        return False
    ((body, guard),) = relation.lhs.args
    gap = r - a**2
    beta = 2 * s.atan(s.sqrt(gap) / a)
    for theta, denominator in ((s.atan(f / x), x), (-s.atan(x / f), f)):
        if guard.func != s.And or set(guard.args) not in (
            {s.Ne(a, 0), s.Ne(denominator, 0), s.Ne(r, 0), s.Ne(gap, 0)},
            {s.Ne(a, 0), s.Ne(denominator, 0), s.Ne(r, 0), s.Ne(-gap, 0)},
        ):
            continue
        if body not in (theta + beta, theta - beta):
            continue
        # On a level set, theta' = +/- beta'. Differentiate the
        # returned expressions before using this squared identity.
        if s.cancel(theta.diff(x) - cross / r**2) != 0:
            return False
        if s.cancel(beta.diff(x) - a * dot / (r**2 * s.sqrt(gap))) != 0:
            return False
        # After clearing the nonzero chart divisors, the squared
        # identity is gap*cross**2=a**2*dot**2. Subtract it from
        # the original squared-slope ODE using the polar identity.
        return s.cancel(r * expected + gap * cross**2 - a**2 * dot**2) == 0
    return False


def principal_complex_quadrature(s, ode, f, relation):
    """Check the complex radical primitive with the source's exact dyadics."""
    if not isinstance(ode, s.Equality) or not ode.has(s.I):
        return False
    (x,) = f.args
    if not x.is_Symbol or s.count_ops(ode) + s.count_ops(relation) > 70:
        return False
    root = s.sqrt(6 * f - x**3)
    p = f.diff(x)
    source = ode.lhs - ode.rhs
    source = source.xreplace({v: s.Rational(v) for v in source.atoms(s.Float)})
    canonical = p + x**2 * (s.I * root + s.S.Half)
    if s.expand(source) not in (s.expand(canonical), -s.expand(canonical)):
        return False
    if relation.lhs == f:
        body = relation.rhs
        # This branch lies on the constant radicand -1: along the
        # entire graph the original principal square root is I.
        return (
            s.expand(body - (x**3 - 1) / 6) == 0
            and s.expand(canonical.xreplace({f: body, p: body.diff(x)})) == 0
        )
    lhs = -s.I * root + s.log(1 + s.I * root)
    constant = relation.rhs + x**3
    if relation.lhs != lhs or not constant.is_Symbol or constant == x:
        return False
    curve = relation.lhs - relation.rhs
    if s.cancel((1 + s.I * root) * curve.diff(x) - 3 * canonical) != 0:
        return False
    y = s.Dummy("y")
    partial = s.simplify(
        curve.xreplace({f: y}).diff(y).subs({x: 0, y: s.Rational(1, 6)})
    )
    return partial.is_finite is True and partial.is_zero is False


def implicit_reverse_secant(s, ode, f, relation):
    """Differentiate the reverse linear potential on the signed secant chart."""
    (x,) = f.args
    if not x.is_Symbol:
        return False
    sine, cosine = s.sin(f), s.cos(f)
    p = f.diff(x)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    expected = (x - sine * cosine) * sine * p + cosine
    if s.expand(source) not in (s.expand(expected), -s.expand(expected)):
        return False
    curve = relation.lhs - relation.rhs
    if curve in (cosine, -cosine):
        # cos(y)=0 has a discrete set of levels. Each local curve is
        # constant and substituting y'=0 reduces the source to cos(y).
        return True
    if (
        not relation.rhs.is_Symbol
        or relation.rhs == x
        or relation.lhs != x / cosine + sine - s.atanh(sine)
    ):
        return False
    # Exact differential identity, not a squared residual. The displayed
    # potential requires cos(y)!=0. At (x,y)=(1,pi/6) it is regular and its
    # y partial is nonzero, giving a regular graph for a level constant.
    delta = s.trigsimp(s.cancel(curve.diff(x) * cosine**2 - expected))
    y = s.Dummy("y")
    partial = s.simplify(curve.xreplace({f: y}).diff(y).subs({x: 1, y: s.pi / 6}))
    return delta == 0 and partial.is_finite is True and partial.is_zero is False


def implicit_rational_slope(s, ode, f, relation):
    """Check a first integral as a differential identity on regular charts.

    Treat principal radicals and transcendental terms as opaque atoms *after*
    differentiating. A rational identity in those atoms holds after replacing
    them with their original values. Express half-integer powers as
    integer powers of the *same* principal square root, on the chart
    where they are defined. Never use a root to infer the sign of its base.
    """
    (x,) = f.args
    if not x.is_Symbol or relation.has(s.Float, s.Order, s.Piecewise):
        return False
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    p = f.diff(x)
    if residual.atoms(s.Derivative) != {p} or residual.has(s.Float, s.Piecewise):
        return False
    curve = relation.lhs - relation.rhs
    if not curve.has(f) or s.count_ops(curve) + s.count_ops(residual) > 120:
        return False
    u, slope = s.Dummy("value"), s.Dummy("slope")
    curve = curve.xreplace({f: u})
    source = residual.xreplace({f: u, p: slope})
    if curve.has(f.func, s.Derivative) or source.has(f.func):
        return False
    affine = source.is_polynomial(slope) and s.degree(source, slope) == 1
    if not affine and not source.is_rational_function(slope):
        return False
    a, b = curve.diff(x), curve.diff(u)
    nonfinite = (s.S.NaN, s.zoo, s.oo, -s.oo)
    if any(term.has(*nonfinite) for term in (a, b, source)):
        return False
    if b.is_zero is not False:
        # A nonzero polynomial in opaque atoms might vanish at their actual
        # values (e.g. sin(u)**2 + cos(u)**2 - 1). Require a concrete point
        # where the original partial derivative is finite and nonzero.
        params = dict.fromkeys(b.free_symbols - {x, u}, s.S.One)
        if not any(
            (
                value := b.xreplace({**params, x: s.Integer(px), u: s.Integer(pu)})
            ).is_finite
            is True
            and value.is_zero is False
            for px, pu in ((1, 1), (2, 1), (1, 2))
        ):
            return False
    inferred_slope = -a / b
    denominator = source.as_numer_denom()[1].xreplace({slope: inferred_slope})
    if denominator == 0 or denominator.has(*nonfinite):
        return False
    if (
        denominator.has(u)
        and curve.is_rational_function(x, u)
        and denominator.is_rational_function(x, u)
    ):
        # The slope identity is checked in the ambient (x, u) plane.
        # Exclude branches on which the source denominator vanishes even
        # though it is nonzero at generic points of that plane.
        level = s.cancel(curve).as_numer_denom()[0]
        divisor = s.cancel(denominator).as_numer_denom()[0]
        if (
            s.gcd(
                s.Poly(level, u, domain="EX"), s.Poly(divisor, u, domain="EX")
            ).degree()
            > 0
        ):
            return False
    if not affine:
        # Do not certify a rational-slope relation on a deleted divisor.
        # Check the original source, not its cleared numerator, at a
        # regular point of the implicit differential chart.
        parameters = (source.free_symbols | a.free_symbols | b.free_symbols) - {
            x,
            u,
            slope,
        }
        if any(p.assumptions0 != {"commutative": True} for p in parameters):
            return False
        params = dict.fromkeys(parameters, s.S.One)
        found = False
        for px, pu in ((1, 1), (2, 1), (1, 2)):
            assigned = {**params, u: s.Integer(pu)}
            point = s.Integer(px)
            partial = b.xreplace(assigned).subs(x, point)
            if partial.is_finite is not True or partial.is_zero is not False:
                continue
            germ = inferred_slope.xreplace(assigned)
            if regular_real_chart(s, germ, x, point, {}) and regular_real_chart(
                s, source.xreplace(assigned), x, point, {slope: germ}
            ):
                found = True
                break
        if not found:
            return False
    at_slope = source.xreplace({slope: inferred_slope})
    opaque = {}
    replacements = {}

    def mark(node):
        if not node.args or node.is_Add or node.is_Mul:
            for arg in node.args:
                mark(arg)
        elif node.is_Pow and node.exp.is_Integer:
            mark(node.base)
        elif node.is_Pow and node.exp.is_Rational and node.exp.q == 2:
            root = s.sqrt(node.base)
            atom = opaque.setdefault(root, s.Dummy("root"))
            replacements[node] = atom**node.exp.p
        else:
            replacements[node] = opaque.setdefault(node, s.Dummy("opaque"))

    mark(b)
    mark(at_slope)
    if len(opaque) > 16:
        return False
    at_slope, b = (node.xreplace(replacements) for node in (at_slope, b))
    if any(node.has(*nonfinite) for node in (at_slope, b)):
        return False
    gens = tuple(at_slope.free_symbols | b.free_symbols)
    return (
        at_slope.is_rational_function(*gens)
        and b.is_rational_function(*gens)
        and s.cancel(b) != 0
        and s.cancel(at_slope) == 0
    )


def verify_symbolic_bernoulli(s, ode, f, relation):
    """Verify each parameter regime without inverting the principal power."""
    (x,) = f.args
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    params = source.free_symbols - {x}
    if len(params) != 2 or not isinstance(relation.rhs, s.Piecewise):
        return False
    p = f.diff(x)
    first, second = sorted(params, key=s.default_sort_key)
    for k, n in ((first, second), (second, first)):
        expected = x * p - x**k * f**n - f
        if source in (expected, -expected):
            break
    else:
        return False
    if relation.lhs == f:
        # At y=0 the original power is zero precisely on this guard.
        return relation.rhs == s.Piecewise((s.S.Zero, s.re(n) > 0))
    ypower = s.Piecewise((f, s.Eq(n, 1)), (f ** (1 - n), s.true))
    if relation.lhs != ypower or len(relation.rhs.args) != 4:
        return False
    phases = (s.And(s.Eq(k, 0), s.Eq(n, 1)), s.Eq(n, 1), s.Eq(k, 1 - n), s.true)
    if tuple(g for _, g in relation.rhs.args) != phases:
        return False
    constants = relation.rhs.free_symbols - {x, k, n}
    if len(constants) != 1:
        return False
    (c,) = constants
    bodies = tuple(b for b, _ in relation.rhs.args)
    expected_bodies = (
        c * x**2,
        c * x * s.exp(x**k / k),
        x ** (1 - n) * (c + (1 - n) * s.log(x)),
        x ** (1 - n) * (c + (1 - n) * x ** (k + n - 1) / (k + n - 1)),
    )
    if bodies != expected_bodies:
        return False
    h0, h1, h2, h3 = bodies
    # Later cases inherit the exclusion of the earlier guards. On a
    # regular chart f != 0, D(f**(1-n))=(1-n)*f'/f**n; the original
    # ODE divided by f**n thus has the following linear residuals.
    checks = (
        x * h0.diff(x) - 2 * h0,
        x * h1.diff(x) - (1 + x**k) * h1,
        x * h2.diff(x) - (1 - n) * (h2 + x ** (1 - n)),
        x * h3.diff(x) - (1 - n) * (h3 + x**k),
    )
    return all(s.powsimp(s.expand(delta), combine="exp") == 0 for delta in checks)


def implicit_bernoulli_power(s, ode, f, relation):
    """Verify y**r = H by substitution into the original Bernoulli equation.

    On a regular chart y != 0, the undifferentiated and differentiated
    relations give y/y**(1-r) = H and y'/y**(1-r) = H'/r. No inverse
    fractional power is needed, even when the solution is complex.
    """
    (x,) = f.args
    lhs, h = relation.lhs, relation.rhs
    if not x.is_Symbol or not lhs.is_Pow or lhs.base != f:
        return False
    r = lhs.exp
    if not r.is_Rational or r in (0, 1) or h.has(f.func, s.Derivative):
        return False
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    p = f.diff(x)
    if (
        source.atoms(s.Derivative) != {p}
        or any(
            term.has(s.Float, s.Order, s.Piecewise, s.oo, -s.oo, s.zoo, s.nan)
            for term in (source, h)
        )
        or s.count_ops(source) + s.count_ops(h) > 120
    ):
        return False
    u, v, w = (s.Dummy(name) for name in ("value", "slope", "power"))
    abstract = source.xreplace({f: u, p: v, f ** (1 - r): w})
    if not abstract.is_polynomial(u, v, w) or abstract.has(f.func):
        return False
    poly = s.Poly(abstract, u, v, w)
    a, b, d = (poly.coeff_monomial(t) for t in (v, u, w))
    if a.is_zero is not False and not a.is_rational_function(*a.free_symbols):
        return False
    if s.cancel(a) == 0 or abstract.expand() != (a * v + b * u + d * w).expand():
        return False
    return s.cancel(a * h.diff(x) / r + b * h + d) == 0


def verify_principal_atan_drift(s, ode, f, relation):
    """Check the translated tangent quadrature and its constant-slope branch."""
    if not ode.has(s.atan):
        return False
    (x,) = f.args
    p = f.diff(x)
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    parameters = residual.free_symbols - {x}
    if len(parameters) != 1:
        return False
    (a,) = parameters
    expected = f - x - a * s.atan(p)
    if residual not in (expected, -expected):
        return False
    if relation.lhs == f:
        body = relation.rhs
        return (
            body == x + a * s.pi / 4
            and expected.xreplace({f: body, p: body.diff(x)}) == 0
        )
    if not isinstance(relation.lhs, s.Piecewise) or len(relation.lhs.args) != 1:
        return False
    if not relation.rhs.is_Symbol or relation.rhs in (a, x):
        return False
    ((body, guard),) = relation.lhs.args
    u = (f - x) / a
    factor = s.sin(u) - s.cos(u)
    if guard != s.And(s.Ne(a, 0), s.Eq(u, s.atan(s.tan(u))), s.Ne(factor, 0)):
        return False
    if body != a * (s.log(factor) - u) / 2 - x:
        return False
    # On the guard tan is defined and atan(tan(u))=u. Differentiating
    # gives D(body)=(p*cos(u)-sin(u))/factor, so a level graph has
    # slope tan(u). At u=pi/3 the log argument and cos(u) are nonzero.
    return s.cancel(body.diff(x) * factor - p * s.cos(u) + s.sin(u)) == 0


def implicit_affine_radical_slope(s, ode, f, relation):
    """Check a potential for y=2*y'+sqrt(1+y'**2) on its original guard."""
    (x,) = f.args
    if not isinstance(relation.lhs, s.Piecewise) or len(relation.lhs.args) != 1:
        return False
    if not relation.rhs.is_Symbol or relation.rhs == x:
        return False
    p = f.diff(x)
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    source = f - 2 * p - s.sqrt(1 + p**2)
    if residual not in (source, -source):
        return False
    ((primitive, guard),) = relation.lhs.args
    if guard.func != s.And or len(guard.args) != 4:
        return False
    discriminant = s.sqrt(f**2 + 3)
    for sign in (-1, 1):
        z = (2 * f + sign * discriminant) / 3
        r = s.sqrt(1 + z**2)
        # SymPy may print asinh(z) as -asinh(-z), and negate the
        # nonzero tests. Neither changes the body or the oriented root.
        if primitive != 2 * s.log(z) + s.asinh(z) - x:
            continue
        nonzero = [g for g in guard.args if isinstance(g, s.Unequality)]
        separator = [g for g in guard.args if isinstance(g, s.Equality)]
        if len(nonzero) != 3 or len(separator) != 1:
            continue
        if not all(
            any(g.lhs - g.rhs in (v, -v) for g in nonzero) for v in (z, r, discriminant)
        ):
            continue
        (orient,) = separator
        if not any(
            right in (r, -r)
            and s.cancel(left - (f - 2 * z) * (1 if right == r else -1)) == 0
            for left, right in (orient.args, orient.args[::-1])
        ):
            continue
        # Differentiate the body before applying the signed substitution.
        # Its x partial with y independent is -1; a regular level
        # therefore has slope z when its differential vanishes.
        differentiated = primitive.diff(x).subs(p, z)
        replacement = {
            power: (f - 2 * z) ** (2 * power.exp)
            for power in differentiated.atoms(s.Pow)
            if power.exp in (s.S.Half, -s.S.Half) and s.cancel(power.base - r.base) == 0
        }
        return s.cancel(differentiated.xreplace(replacement)) == 0
    return False


def implicit_clairaut_slope_root(s, ode, f, relation):
    """Differentiate the Clairaut potential while retaining its signed slope root."""
    (x,) = f.args
    if not isinstance(relation.lhs, s.Piecewise) or len(relation.lhs.args) != 1:
        return False
    if not relation.rhs.is_Symbol or relation.rhs == x:
        return False
    p = f.diff(x)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    expected = x * p + f - 4 * s.sqrt(p)
    if source not in (expected, -expected):
        return False
    ((body, guard),) = relation.lhs.args
    if guard.func != s.And:
        return False
    r = s.sqrt(4 - x * f)
    for z, divisor in (((2 + r) / x, x), (f / (2 + r), 2 + r)):
        if body != x * z - 2 * s.log(z):
            continue
        nonzero = [g for g in guard.args if isinstance(g, s.Unequality)]
        equalities = [g for g in guard.args if isinstance(g, s.Equality)]
        if len(guard.args) != 4 or len(nonzero) != 3 or len(equalities) != 1:
            continue
        if not all(
            any(g.lhs - g.rhs in (value, -value) for g in nonzero)
            for value in (divisor, r, z)
        ):
            continue
        (orientation,) = equalities
        if not isinstance(orientation, s.Equality) or z not in orientation.args:
            continue
        other = next(side for side in orientation.args if side != z)
        if (
            not other.is_Pow
            or other.exp != s.S.Half
            or s.cancel(other.base - z**2) != 0
        ):
            continue
        if s.cancel(x * z**2 + f - 4 * z) != 0:
            continue
        # A level graph has v=-F_x/F_y. Keep an original chart point
        # with nonzero F_y; the symbolic equality alone cannot prove that.
        y = s.Dummy("y")
        curve = body.xreplace({f: y})
        partial = curve.diff(y).subs({x: 1, y: 3})
        if partial.is_finite is not True or partial.is_zero is not False:
            continue
        return s.cancel(body.diff(x).xreplace({p: z**2})) == 0
    return False


def implicit_normalized_separation(s, ode, f, relation):
    """Verify a separated normalized value without taking its inverse."""
    (x,) = f.args
    w = s.sqrt(1 + f**2)
    if relation.lhs != f / w:
        return False
    h = relation.rhs
    if h.has(f.func, s.Float, s.Piecewise, s.Integral) or not h.is_polynomial(x):
        return False
    # The original derivative is affine with nonzero coefficient, and
    # w is nonzero on this implicit chart. At f=0 the y-partial is 1.
    p = f.diff(x)
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    expected = p - w**3 * h.diff(x)
    if residual not in (expected, -expected):
        return False
    return s.cancel(w**3 * (relation.lhs - h).diff(x) - expected) == 0


def implicit_homogeneous_radius(s, ode, f, relation):
    """Substitute the differential of the unsquared homogeneous radius."""
    (x,) = f.args
    if not relation.rhs.is_Symbol or relation.rhs == x:
        return False
    r = s.sqrt(x**4 + x**2 * f**2)
    if relation.lhs != r / x**2 - s.log(x):
        return False
    p = f.diff(x)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    expected = x * f * p - r - f**2
    if source not in (expected, -expected):
        return False
    curve = relation.lhs - relation.rhs
    # The differentiated factor is nonzero on the regular chart
    # (x != 0, r != 0). At (1,1) a level constant gives a graph:
    # log is regular and the partial with respect to the value is nonzero.
    u = s.Dummy("value")
    partial = curve.xreplace({f: u}).diff(u).subs({x: 1, u: 1})
    return (
        partial.is_finite is True
        and partial.is_zero is False
        and s.cancel(x * r * curve.diff(x) - expected) == 0
    )


def implicit_trig_drift(s, ode, f, relation):
    """Check a translated tangent quadrature on its regular chart."""
    (x,) = f.args
    if not x.is_Symbol or relation.has(s.Order, s.Float, s.Piecewise):
        return False
    u, p = x + f, f.diff(x)
    source = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    expected = s.cos(u) * p - s.sin(u)
    if source not in (expected, -expected):
        return False
    q = s.tan(u)
    derivative = (relation.lhs - relation.rhs).diff(x)
    if derivative.has(s.Derivative) and derivative.atoms(s.Derivative) == {p}:
        # Divisors are excluded by the scope of the result. Requiring a
        # nonzero rational multiplier also excludes a constant relation.
        weight = s.cancel(derivative.subs(p, q + 1) * (1 + q))
        if weight.is_Rational and weight != 0:
            return s.cancel((1 + q) * derivative - weight * (p - q)) == 0
    return False


def implicit_translated_root(s, ode, f, relation):
    """Check sqrt(P(x)+b*y)=z on its original regular chart, not the squared one."""
    (x,) = f.args
    root, z = relation.lhs, relation.rhs
    if not x.is_Symbol or not root.is_Pow or root.exp != s.S.Half:
        return False
    if relation.has(s.Order, s.Float, s.Piecewise, s.Integral, s.Derivative) or z.has(
        f.func
    ):
        return False
    u, w, v = (s.Dummy(name) for name in ("y", "root", "slope"))
    p = root.base.xreplace({f: u})
    if not p.is_polynomial(x, u) or s.degree(p, u) != 1:
        return False
    b = p.diff(u)
    if not b.is_Rational or not b:
        return False
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivative = f.diff(x)
    if residual.has(s.Float) or residual.atoms(s.Derivative) != {derivative}:
        return False
    # Replace the principal root before substituting the squared relation.
    # The retained equality, not an assumption about the sign of z, licenses
    # using z in the original ODE. Exclude denominators involving y or y'.
    source = residual.xreplace({root: w, f: u, derivative: v})
    if source.has(f.func) or not source.is_polynomial(u, w, v) or not source.has(w):
        return False
    trial = (z**2 - p.subs(u, 0)) / b
    return s.cancel(source.xreplace({u: trial, w: z, v: trial.diff(x)})) == 0


def analytic_at(s, e, x, centre):
    if e == x or e.is_Symbol:
        return True
    if e.is_number:
        return e.is_finite is True and not e.has(s.Float)
    if e.is_Add or e.is_Mul or e.func in (s.exp, s.sin, s.cos):
        return all(analytic_at(s, a, x, centre) for a in e.args)
    if e.func in (s.tan, s.sec) and analytic_at(s, e.args[0], x, centre):
        return s.cos(e.args[0].subs(x, centre)).is_nonzero is True
    if e.func in (s.cot, s.csc) and analytic_at(s, e.args[0], x, centre):
        return s.sin(e.args[0].subs(x, centre)).is_nonzero is True
    if e.is_Pow and e.exp.is_Rational and analytic_at(s, e.base, x, centre):
        base = e.base.subs(x, centre)
        if e.exp.is_Integer:
            return e.exp >= 0 or base.is_nonzero is True
        return base.is_positive is True
    return False


def regular_real_chart(s, expr, x, a, variable):
    if expr == x or expr in variable:
        return True
    if expr.is_number and expr.is_finite is True and expr.is_real is True:
        return True
    if expr.is_Add or expr.is_Mul:
        return all(regular_real_chart(s, v, x, a, variable) for v in expr.args)
    if expr.is_Pow:
        base, power = expr.args
        if not power.is_Rational or not regular_real_chart(s, base, x, a, variable):
            return False
        value = base.xreplace(variable).subs(x, a)
        if power.is_Integer:
            return power >= 0 or value.is_nonzero is True
        return value.is_positive is True
    if expr.func not in (
        s.sin,
        s.cos,
        s.tan,
        s.cot,
        s.sec,
        s.csc,
        s.exp,
        s.log,
        s.asin,
        s.acos,
        s.atan,
        s.asinh,
    ):
        return False
    arg = expr.args[0]
    if not regular_real_chart(s, arg, x, a, variable):
        return False
    value = arg.xreplace(variable).subs(x, a)
    if expr.func in (s.asin, s.acos):
        return (1 - value**2).is_positive is True
    if expr.func == s.log:
        return value.is_positive is True
    if expr.func in (s.tan, s.sec):
        return s.cos(value).is_nonzero is True
    if expr.func in (s.cot, s.csc):
        return s.sin(value).is_nonzero is True
    return True


def explicit_regular_identity(s, ode, f, rhs, ics=None):
    """Prove an elementary residual identity, not merely a zero sample.

    A separate chart test rules out identities obtained by inserting a trial
    on which an original divisor or radical is undefined. Restrict the
    proof to exact, unguarded expressions and preserve principal powers.
    """
    (x,) = f.args
    if (
        ode.has(s.Piecewise, s.Integral)
        or rhs.has(s.Piecewise, s.Integral)
        or s.count_ops(ode) + s.count_ops(rhs) > 50
    ):
        return False
    derivatives = ode.atoms(s.Derivative)
    trial = {f: rhs, **{d: rhs.diff(x, d.derivative_count) for d in derivatives}}
    r = ode.xreplace(trial)
    if s.count_ops(r) > 140 or r.has(s.nan, s.zoo, s.oo, -s.oo):
        return False
    parameters = (rhs.free_symbols | ode.free_symbols) - {x}

    def regular_at(point, assignment):
        germs = {k: t.xreplace(assignment) for k, t in trial.items()}
        if all(
            regular_real_chart(s, t, x, point, {}) for t in germs.values()
        ) and regular_real_chart(s, ode.xreplace(assignment), x, point, germs):
            return True
        if (
            ics
            or not rhs.has(s.log)
            or not all(
                regular_complex_chart(s, t, x, point, {}) for t in germs.values()
            )
        ):
            return False
        values = {k: s.simplify(t.subs(x, point)) for k, t in germs.items()}
        return regular_complex_chart(s, ode.xreplace(assignment), x, point, values)

    def identity():
        # No forced power denesting or assumptions about radical signs.
        reduced = s.cancel(s.expand_trig(r))
        return reduced == 0 or s.trigsimp(reduced) == 0

    if ics:
        if parameters:
            return False
        for condition, expected in ics.items():
            if condition.func != f.func or len(condition.args) != 1:
                return False
            (point,) = condition.args
            if (
                point.is_number is not True
                or point.is_finite is not True
                or point.is_real is not True
            ):
                return False
            if (
                not regular_at(point, {})
                or s.simplify(rhs.subs(x, point) - expected) != 0
            ):
                return False
        return identity()

    for value in (s.S.One, -s.S.One, s.S.Zero):
        if any(
            any(getattr(value, "is_" + k, None) != b for k, b in p.assumptions0.items())
            for p in parameters
        ):
            continue
        assignment = dict.fromkeys(parameters, value)
        for point in (s.pi / 4, s.pi / 3, s.S.One, s.S(2)):
            if regular_at(point, assignment):
                return identity()
    return False


def explicit_guarded_sine(s, ode, f, rhs):
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 1:
        return False
    ((body, guard),) = rhs.args
    if not isinstance(guard, s.Equality) or body.has(
        s.Piecewise, s.Integral, s.Derivative
    ):
        return False
    cos = next((t for t in guard.args if t.func == s.cos), None)
    if cos is None or set(guard.args) != {cos, s.sqrt(cos**2)}:
        return False
    phase = cos.args[0]
    if phase.diff(x) != 1 or (phase - x).has(x):
        return False
    if not (phase - x).is_Symbol:
        return False
    params = dict.fromkeys(body.free_symbols - {x}, s.S.Zero)
    if guard.xreplace(params).subs(x, 0) is not s.true or not regular_real_chart(
        s, body.xreplace(params), x, s.S.Zero, {}
    ):
        return False
    for n in (2, 3):
        z, dz = f.diff(x, n - 1), f.diff(x, n)
        expected = dz - s.sqrt(1 - z**2)
        if ode not in (expected, -expected):
            continue
        return body.diff(x, n - 1) == s.sin(phase) and body.diff(x, n) == cos
    return False


def explicit_guarded_reciprocal(s, ode, f, rhs):
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 2:
        return False
    (moving, guard), (line, linear_guard) = rhs.args
    if guard.func != s.And or linear_guard.func != s.And:
        return False
    symbols = ode.free_symbols - {x}
    if len(symbols) != 1:
        return False
    (k,) = symbols
    p, a = f.diff(x), f.diff(x, 2)
    expected = k - a / (1 + p) ** s.Rational(3, 2)
    if ode not in (expected, -expected):
        return False
    if any(
        b.has(s.Piecewise, s.Integral, s.Derivative) or s.count_ops(b) > 20
        for b in (moving, line)
    ):
        return False
    for term in guard.args:
        if not isinstance(term, s.Unequality) or term.rhs != 0 or term.lhs == k:
            continue
        b = term.lhs
        if b.diff(x) != k or not (b - k * x).is_Symbol:
            continue
        # w=-2/b must be the principal square root of w**2. Accept
        # equivalent scaling of the equality by the positive constant 2.
        root = s.sqrt(b**-2)
        guards = (
            {-1 / b, root},
            {1 / b, -root},
            {-2 / b, 2 * root},
            {2 / b, -2 * root},
        )
        equality = [g for g in guard.args if isinstance(g, s.Equality)]
        if len(equality) != 1 or set(equality[0].args) not in guards:
            continue
        if set(guard.args) != {s.Ne(k, 0), s.Ne(b, 0), equality[0]}:
            continue
        if s.cancel(moving.diff(x) + 1 - 4 / b**2) != 0:
            continue
        # Differentiation now gives -8*k/b**3, which is k*w**3.
        params = {
            **dict.fromkeys(moving.free_symbols - {x}, s.S.Zero),
            k: s.S.One,
            b - k * x: -s.S.One,
        }
        if guard.xreplace(params).subs(x, 0) is not s.true or not regular_real_chart(
            s, moving.xreplace(params), x, s.S.Zero, {}
        ):
            continue
        if line.diff(x).is_Symbol and set(linear_guard.args) == {
            s.Eq(k, 0),
            s.Ne(line.diff(x), -1),
        }:
            return True
    return False


def explicit_guarded_curvature(s, ode, f, rhs):
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 1:
        return False
    ((body, guard),) = rhs.args
    if guard.func != s.And or s.count_ops(body) > 20:
        return False
    params = ode.free_symbols - {x}
    if len(params) != 1:
        return False
    (m,) = params
    p, a = f.diff(x), f.diff(x, 2)
    source = m * a / s.sqrt(1 + p**2) + 1 + p**2
    if ode not in (source, -source):
        return False
    for centre in body.free_symbols - {m, x}:
        u = (centre - x) / m
        v = s.sqrt(1 - u**2)
        offset = body - m * v
        if not offset.is_Symbol or offset in (x, m, centre):
            continue
        # Differentiate before comparing to the original undivided
        # equation. From the guard sqrt(1+p**2)=1/v; substituting
        # this expression is valid only on that guarded chart.
        slope = body.diff(x)
        if s.cancel(slope - u / v) != 0:
            continue
        orientation = s.Eq(v * s.sqrt(1 + u**2 / v**2), 1)
        if set(guard.args) != {s.Ne(m, 0), s.Ne(v, 0), orientation}:
            continue
        return s.cancel(m * body.diff(x, 2) * v + 1 + slope**2) == 0
    return False


def explicit_guarded_circular_slope(s, ode, f, rhs):
    """Certify the normalized first-order slope on its principal chart."""
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 1:
        return False
    ((body, guard),) = rhs.args
    params = ode.free_symbols - {x}
    if len(params) != 1:
        return False
    (a,) = params
    u = x - a
    p = f.diff(x)
    original = u + p / s.sqrt(1 + p**2)
    if ode not in (original, -original):
        return False
    w = s.sqrt(1 - u**2)
    offset = body - w
    if not offset.is_Symbol or offset in (a, x):
        return False
    re, im = s.re(x) - s.re(a), s.im(x) - s.im(a)
    real_square = re**2 - im**2
    expected = tuple(
        s.Or(s.Ne(re * im, 0), limit < 1) for limit in (real_square, real_square**2)
    )
    if guard not in expected:
        return False
    # The first arm implies Im(1-u**2)!=0. The second implies
    # Re(1-u**2)>0. Thus w and its reciprocal both have positive
    # real part. Since 1+p**2=1/w**2, the original root is 1/w.
    slope = body.diff(x)
    return s.cancel(1 + slope**2 - 1 / w**2) == 0 and s.cancel(u + slope * w) == 0


def explicit_guarded_homogeneous_root(s, ode, f, rhs):
    """Verify the principal square root in the homogeneous slope relation."""
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 1:
        return False
    p = f.diff(x)
    original = f - x * p - x * s.sqrt(1 + p**2)
    if ode not in (original, -original):
        return False
    ((body, guard),) = rhs.args
    params = body.free_symbols - {x}
    if len(params) != 1:
        return False
    (c,) = params
    ratio = c / x
    b = s.sqrt(ratio - 1)
    if body != x * b:
        return False
    real, imag = s.re(ratio) - 1, s.im(ratio)
    projected_real = (real**2 + imag**2) ** s.Rational(1, 4) * s.cos(
        s.atan2(imag, real) / 2
    )
    if guard not in (s.re(b) > 0, projected_real > 0):
        return False
    # Re(b)>0 implies Re(1/b)>0, so the principal root of the
    # squared sum is the sum itself, not its negative.
    slope = body.diff(x)
    principal = (b + 1 / b) / 2
    return (
        s.cancel(1 + slope**2 - principal**2) == 0
        and s.cancel(body - x * slope - x * principal) == 0
    )


def explicit_guarded_radical_linear(s, ode, f, rhs):
    """Verify the two integrating-factor regimes without dividing by the lost factor."""
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 2:
        return False
    params = ode.free_symbols - {x}
    if len(params) != 1:
        return False
    (a,) = params
    r = s.sqrt(x**2 + a**2)
    p = f.diff(x)
    source = x + r * p - r + f
    if ode not in (source, -source):
        return False
    (generic, guard), (exceptional, special_guard) = rhs.args
    if guard != s.And(s.Ne(r, 0), s.Ne(x + r, 0)) or special_guard != s.And(
        s.Ne(x, 0), s.Eq(x + r, 0)
    ):
        return False
    free = rhs.free_symbols - {x, a}
    if len(free) != 1:
        return False
    (c,) = free
    if generic != (c + s.log(x + r)) * (r - x) or exceptional != x * (
        c + 2 * s.log(-x)
    ):
        return False
    generic_residual = source.xreplace({f: generic, p: generic.diff(x)})
    # The special guard sets r=-x, so it is nonzero on this arm.
    special_residual = (x + r * p - r + f).xreplace(
        {r: -x, f: exceptional, p: exceptional.diff(x)}
    )
    return s.cancel(generic_residual) == 0 and s.cancel(special_residual) == 0


def explicit_guarded_derivative_radical(s, ode, f, rhs):
    """Check the third-order radical using the original principal orientation."""
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 1:
        return False
    a, b = f.diff(x, 2), f.diff(x, 3)
    root = s.sqrt(1 + a**2)
    source = (1 - b) * root - a * b
    if ode not in (source, -source):
        return False
    ((body, guard),) = rhs.args
    logs = body.atoms(s.log)
    if len(logs) != 1 or s.count_ops(body) > 25:
        return False
    (log,) = logs
    (t,) = log.args
    centre = x - t
    if not centre.is_Symbol or centre == x:
        return False
    remainder = s.expand(body - t**3 / 12 - t * (1 - log) / 2)
    if not remainder.is_polynomial(x) or s.degree(remainder, x) > 1:
        return False
    re, im = s.re(t), s.im(t)
    real = s.expand(re * (re**2 + im**2 + 1))
    imag = s.expand(im * (re**2 + im**2 - 1))
    normalized = guard.xreplace(
        {
            r: r.func(s.expand(r.lhs - r.rhs), 0)
            for r in guard.atoms(s.StrictGreaterThan, s.Equality)
        }
    )
    if normalized != s.Or(real > 0, s.And(s.Eq(real, 0), imag > 0)):
        return False
    # The guard selects (t+1/t)/2 over its negative, since
    # multiplying by 2*|t|**2 gives the tested complex orientation.
    # It excludes t=0. A nonzero t gives a locally differentiable log
    # off the cut; the identity is on regular graph charts only.
    value, slope = body.diff(x, 2), body.diff(x, 3)
    oriented = (t + 1 / t) / 2
    return (
        s.cancel(1 + value**2 - oriented**2) == 0
        and s.cancel((1 - slope) * oriented - value * slope) == 0
    )


def explicit_guarded_affine_radical(s, ode, f, rhs):
    """Verify every guarded arm of a quadratic slope reduction."""
    (x,) = f.args
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) not in (1, 2):
        return False
    params = ode.free_symbols - {x}
    if len(params) != 1:
        return False
    (a,) = params
    p = f.diff(x)
    source = a * p - x + s.sqrt(1 + p**2)
    if ode not in (source, -source):
        return False

    def matches_orientation(eq, slope, parameter):
        if not isinstance(eq, s.Equality):
            return False
        left, right = eq.args
        # Compare radicands rationally but keep the displayed sign of
        # the outer principal square root.
        for l, r in ((left, right), (right, left)):
            for sign in (-1, 1):
                root = sign * r
                if (
                    root.is_Pow
                    and root.exp == s.S.Half
                    and s.cancel(root.base - 1 - slope**2) == 0
                    and s.cancel(l + sign * (parameter * slope - x)) == 0
                ):
                    return True
        return False

    for body, guard in rhs.args:
        if (
            guard.func != s.And
            or s.count_ops(body) > 35
            or body.has(f.func, s.Float, s.Integral, s.Piecewise)
        ):
            return False
        conditions = set(guard.args)
        slope = body.diff(x)
        special = s.Eq(a**2, 1)
        if special in conditions:
            rest = conditions - {special, s.Ne(x, 0)}
            if s.Ne(x, 0) not in conditions or len(rest) != 1:
                return False
            (eq,) = rest
            if not all(
                matches_orientation(eq.subs(a, sign), slope.subs(a, sign), sign)
                for sign in (-1, 1)
            ):
                return False
        else:
            nondegenerate = s.Ne(a**2, 1)
            rest = conditions - {nondegenerate}
            if nondegenerate not in conditions or len(rest) != 1:
                return False
            (eq,) = rest
            if not matches_orientation(eq, slope, a):
                return False
    return True


def explicit_guarded_hyperbola(s, ode, f, rhs):
    """Check the two orientations of x*y' = sqrt(1 + y'**2)."""
    (x,) = f.args
    p = f.diff(x)
    if not isinstance(rhs, s.Piecewise) or len(rhs.args) != 2:
        return False
    radical = s.sqrt(1 + p**2)
    if ode not in (radical - x * p, x * p - radical, p - radical / x, radical / x - p):
        return False
    root = s.sqrt(x**2 - 1)
    q = x * s.conjugate(root)
    for (body, guard), sign in zip(rhs.args, (1, -1), strict=True):
        # q and x/root differ by the positive factor |root|**2 wherever
        # root != 0. This ordering is precisely the principal sqrt's
        # choice between z and -z when taking sqrt(z**2).
        oriented = sign * q
        expected = s.Or(
            s.re(oriented) > 0, s.And(s.Eq(s.re(oriented), 0), s.im(oriented) > 0)
        )
        # SymPy may spell the negative orientation with flipped inequalities.
        flipped = s.Or(s.re(q) < 0, s.And(s.Eq(s.re(q), 0), s.im(q) < 0))
        if guard != expected and (sign == 1 or guard != flipped):
            return False
        if (
            body.has(s.Piecewise, s.Derivative, s.Float, s.Integral)
            or s.count_ops(body) > 25
        ):
            return False
        point = s.Integer(2 * sign)
        params = dict.fromkeys(body.free_symbols - {x}, s.S.Zero)
        if guard.subs(x, point) is not s.true or not regular_real_chart(
            s, body.xreplace(params), x, point, {}
        ):
            return False
        if s.cancel(body.diff(x) - sign / root) != 0:
            return False
    return True


def explicit_real_lambert_identity(s, ode, f, rhs):
    """Differentiate a principal Lambert curve on its positive-argument chart."""
    (x,) = f.args
    kernels = rhs.atoms(s.LambertW)
    if len(kernels) != 1 or ode.atoms(s.Derivative) != {f.diff(x)}:
        return False
    (kernel,) = kernels
    if len(kernel.args) != 1 or s.count_ops(rhs) + s.count_ops(ode) > 50:
        return False
    if any(term.has(s.Float, s.Piecewise, s.Integral) for term in (ode, rhs)):
        return False
    (argument,) = kernel.args
    w = s.Dummy("principal_w", positive=True)
    trial = rhs.xreplace({kernel: w})
    # A positive argument has W>0. Use W' = W*z'/(z*(1+W)) and keep
    # the original ODE as written, rather than equating inverse powers.
    slope = trial.diff(x) + trial.diff(w) * w * argument.diff(x) / (argument * (1 + w))
    r = ode.xreplace({f: trial, f.diff(x): slope})
    if s.count_ops(r) > 140 or r.has(s.nan, s.zoo, s.oo, -s.oo, s.LambertW):
        return False
    # Exhibit a nonempty regular chart in the original expression, in
    # addition to proving the residual identity below.
    params = (ode.free_symbols | rhs.free_symbols) - {x}
    for value in (s.S.One, s.S.Zero):
        if any(
            any(getattr(value, "is_" + k, None) != b for k, b in p.assumptions0.items())
            for p in params
        ):
            continue
        assigned = dict.fromkeys(params, value)
        for point in (s.S.Zero, s.S.One):
            z = argument.xreplace(assigned)
            if not regular_real_chart(s, z, x, point, {}):
                continue
            if z.subs(x, point).is_positive is not True:
                continue
            w_value = s.LambertW(z.subs(x, point))
            germs = {
                f: trial.xreplace({**assigned, w: w_value}),
                f.diff(x): slope.xreplace({**assigned, w: w_value}),
            }
            if not all(
                regular_real_chart(s, body, x, point, {}) for body in germs.values()
            ):
                continue
            if not regular_real_chart(s, ode.xreplace(assigned), x, point, germs):
                continue
            # W>0 is used only on this real chart. On it log(exp(W+1))
            # is W+1; the remaining exact identity is algebraic.
            normalized = r.replace(s.log, lambda arg: s.log(s.cancel(arg)))
            return s.cancel(s.expand_log(normalized)) == 0
    return False


def regular_principal_residual(s, expr, x, point, germs):
    """Allow a principal power on a negative *real* base, before substitution.

    This is a chart along the real coordinate, not a complex neighborhood.
    The base must be real analytic and strictly negative at the witness;
    the principal phase is then constant in an open real interval.
    """
    if regular_real_chart(s, expr, x, point, germs):
        return True
    if expr.is_Add or expr.is_Mul:
        return all(regular_principal_residual(s, v, x, point, germs) for v in expr.args)
    if expr.is_Pow and expr.exp.is_Rational and not expr.exp.is_Integer:
        base = expr.base
        return (
            regular_real_chart(s, base, x, point, germs)
            and base.xreplace(germs).subs(x, point).is_negative is True
        )
    return False


def regular_complex_chart(s, expr, x, point, germs):
    """Certify an analytic germ along the real coordinate.

    Powers and logs require a point off the cut, except when the base
    is itself certified real analytic and strictly negative locally.
    """
    if expr in germs:
        return germs[expr].is_finite is True
    complex_germs = tuple(k for k, v in germs.items() if v.is_real is not True)
    if not expr.has(*complex_germs) and regular_real_chart(s, expr, x, point, germs):
        return True
    if expr.is_number:
        return expr.is_finite is True
    if expr.is_Add or expr.is_Mul:
        return all(regular_complex_chart(s, t, x, point, germs) for t in expr.args)
    if not (expr.is_Pow and expr.exp.is_Rational or expr.func == s.log):
        return False
    base = expr.args[0]
    if not regular_complex_chart(s, base, x, point, germs):
        return False
    value = s.simplify(base.xreplace(germs).subs(x, point))
    if expr.is_Pow and expr.exp.is_Integer:
        return expr.exp >= 0 or value.is_zero is False
    return (
        value.is_positive is True
        or s.im(value).is_zero is False
        or (
            value.is_negative is True
            and not base.has(*germs)
            and regular_real_chart(s, base, x, point, {})
        )
    )


def analytic_ivp_witness(s, ode, func, trial, ics):
    """An exact point witness on a certified real analytic chart.

    Refuse boundaries of principal branches, unknown parameters and poles
    before differentiating. Do not infer an interval identity from this check.
    """
    x = func.args[0]
    if (ode.free_symbols | trial.free_symbols) - {x}:
        return None
    derivatives = ode.atoms(s.Derivative)
    for condition, target in (ics or {}).items():
        if condition.func != func.func or len(condition.args) != 1:
            continue
        a = condition.args[0]
        if a.free_symbols or a.is_real is not True or a.is_finite is not True:
            continue

        if not regular_real_chart(s, trial, x, a, {}):
            continue
        values = {func: trial.subs(x, a)}
        values.update(
            {d: trial.diff(x, d.derivative_count).subs(x, a) for d in derivatives}
        )
        if not all(v.is_real is True and v.is_finite is True for v in values.values()):
            continue
        delta = s.simplify(values[func] - target)
        if delta.is_number and delta.is_real is True and delta.is_nonzero is True:
            return {"point": str(a), "condition_residuals": [str(delta)]}
        if regular_real_chart(s, ode, x, a, values):
            value = s.simplify(ode.xreplace(values).subs(x, a))
            if value.is_number and value.is_finite is True and value.is_nonzero is True:
                return {"point": str(a), "residual": str(value)}
    return None


def exact_real_junction(s, ode, f, trial, ics):
    """Check both sides and the differentiable join of a real polynomial IVP."""
    if (
        not isinstance(trial, s.Piecewise)
        or len(trial.args) != 2
        or len(ics or {}) != 1
    ):
        return False
    (x,) = f.args
    ((condition, target),) = ics.items()
    if condition.func != f.func or len(condition.args) != 1:
        return False
    (anchor,) = condition.args
    if not anchor.is_Rational or (ode.free_symbols | trial.free_symbols) - {x}:
        return False
    p = f.diff(x)
    if ode.atoms(s.Derivative) != {p}:
        return False
    # No poles or branch cuts are silently removed by the substitution.
    if any(
        node.args
        and node.func not in (s.Add, s.Mul, s.Pow, f.func, s.Derivative, s.Tuple)
        or node.is_Pow
        and (not node.exp.is_Rational or node.exp < 0)
        for node in s.preorder_traversal(ode)
    ):
        return False
    step = s.Dummy("step", positive=True)
    left_right = []
    for direction in (-1, 1):
        coordinate = anchor + direction * step
        decisions = [test.subs(x, coordinate) for _, test in trial.args]
        if (
            any(test not in (s.true, s.false) for test in decisions)
            or s.true not in decisions
        ):
            return False
        body = trial.args[decisions.index(s.true)].expr
        # Use the arm before substituting x so its ordinary derivative
        # is taken with the correct orientation on the left chart.
        if not body.is_polynomial(x) or not all(
            coefficient.is_Rational for coefficient in s.Poly(body, x).all_coeffs()
        ):
            return False
        velocity = body.diff(x)
        substituted = ode.xreplace({f: body, p: velocity}).subs(x, coordinate)
        for power in substituted.atoms(s.Pow):
            if not power.exp.is_Integer and power.base.is_nonnegative is not True:
                return False
        if s.simplify(substituted) != 0:
            return False
        left_right.append((body.subs(x, anchor), velocity.subs(x, anchor)))
    (left, right) = left_right
    if left != right or left[0] != target or trial.subs(x, anchor) != target:
        return False
    return s.simplify(ode.xreplace({f: target, p: left[1]}).subs(x, anchor)) == 0


# Reviewed, exact points from MR 11; never choose a point from the tested result.
REAL_CHART_POINTS = {
    4201: ("2*pi/3", {"C1": 0}),
    4202: ("2*pi/3", {"C1": 0}),
    4204: ("2*pi/3", {"C1": 0}),
    4952: ("2*pi/3", {"C1": 0}),
    5015: ("0", {"a": 1, "C1": 0}),
    5283: ("1", {"C1": 0}),
    5689: ("1", {"a": 2, "C1": 0}),
    5691: ("5/4", {"C1": 0}),
    6821: ("0", {"C1": 0, "C2": 0, "C3": 2}),
    6892: ("1", {"a": 2, "C1": 0}),
    6893: ("5/4", {"C1": 0}),
    6898: ("1", {"C1": 2}),
    6981: ("0", {"C1": 1}),
    7254: ("1", {"C1": 0}),
    7326: ("0", {"k": 1, "C1": 0, "C2": 1}),
    7403: ("1/2", {"C1": 0}),
    7423: ("0", {"C1": -3}),
    7506: ("0", {"C1": 0}),
    7578: ("0", {}),
    7941: ("2*pi/3", {"C1": 0}),
    7943: ("3*pi/4 - 1", {"C1": 0}),
    8675: ("1", {}),
    8684: ("1", {"C1": 0}),
    8685: ("0", {"C1": "pi"}),
    8699: ("0", {"C1": 0}),
    9171: ("0", {"C1": 0}),
    11503: ("0", {"a": 1, "C1": 0}),
    11812: ("5/4", {"a": 1, "C1": 0}),
    11929: ("1", {"C1": 0}),
    11944: ("0", {"C1": 1}),
    11978: ("0", {"C1": 1}),
    14023: ("1", {"C1": 0}),
    14042: ("2", {"C1": "(24-3*log(3))/32"}),
    15389: ("1/4", {"m": 1, "C1": -2}),
    15390: ("1", {"C1": 0}),
    15597: ("5", {}),
    16323: ("0", {"C1": 0}),
    16354: ("1", {"C1": "5/4"}),
    17058: ("0", {}),
    17108: ("sqrt(pi/2)", {"C1": "1/2"}),
    17272: ("0", {"C1": 29}),
    17277: ("1", {"C1": 0}),
    18006: ("1", {"C1": "-3/2"}),
    18117: ("pi", {"C1": 0, "C2": 0, "C3": 0}),
    18121: ("pi", {"C1": 0, "C2": 0}),
    18575: ("1", {}),
    18628: ("1", {"C1": 0}),
    19150: ("0", {"C1": 1}),
    19309: ("0", {"C1": 0}),
    19789: ("0", {"m": 1, "C1": 0, "C2": 0}),
    19950: ("3*pi/4 - 1", {"C1": 0}),
    19978: ("0", {"a": 1, "C1": 0}),
    20026: ("3/5", {"a": 0, "C1": 0}),
    20296: ("3*pi/4 - 1", {"C1": 0}),
    20444: ("3/5", {"a": 0, "C1": 0}),
    20446: ("1", {"C1": 2}),
    22421: ("0", {"C1": 8}),
    22523: ("0", {"C1": 1}),
    23881: ("1", {"C1": 3}),
    24355: ("14/11", {"C1": "8/11", "k": "12/11", "n": "21/11"}),
}


# Exact principal Lambert W values at the documented witness points.
LAMBERT_POINTS = {
    **{i: ("0", {"C1": "6*log(2)"}, "log(2)") for i in (4420, 8743)},
    **{
        i: ("1", {"C1": "-2*log(4*log(2))"}, "log(2)")
        for i in (5339, 6841, 8723, 14093)
    },
    17295: ("1", {"C1": "-2*log(3/(2*sqrt(E)))"}, "-1/2"),
}


def lambert_germs(s, trial, x, point, w):
    """Certify W(arg) = w at a real point, not as an identity in x."""
    if w.is_real is not True or (w + 1).is_positive is not True:
        return None
    atoms = trial.atoms(s.LambertW)
    if not atoms:
        return None
    for term in atoms:
        if len(term.args) != 1:
            return None
        arg = term.args[0]
        if not regular_real_chart(s, arg, x, point, {}):
            return None
        if s.simplify(arg.subs(x, point) - w * s.exp(w)) != 0:
            return None
    return dict.fromkeys(atoms, w)


def explicit_chart_witness(
    s, ode, f, result, a, parameters, *, lambert_value=None, complex_chart=False
):
    """Refute a regular explicit branch at a fixed, independently chosen point."""
    if not isinstance(ode, s.Expr | s.Equality) or not getattr(f, "is_Function", False):
        return None
    (x,) = f.args
    value = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivatives = value.atoms(s.Derivative)
    if any(d.expr != f or any(v != x for v in d.variables) for d in derivatives):
        return None
    for index, eq in enumerate(
        result if isinstance(result, (list, tuple)) else [result]
    ):
        if not isinstance(eq, s.Equality) or eq.lhs != f or eq.rhs.has(f.func, s.Order):
            continue
        params = (value.free_symbols | eq.rhs.free_symbols) - {x}
        if any(p.name not in parameters or not p.is_Symbol for p in params):
            continue
        assignment = {p: s.sympify(parameters[p.name]) for p in params}
        if any(
            any(getattr(v, "is_" + k, None) != b for k, b in p.assumptions0.items())
            for p, v in assignment.items()
        ):
            continue
        trial = eq.rhs.xreplace(assignment)
        # Unwrap a one-arm interval chart only at a strictly interior point.
        # Specializing x before differentiation would instead erase the slope.
        replacements = {}
        for piece in trial.atoms(s.Piecewise):
            if len(piece.args) != 1:
                continue
            branch, guard = piece.args[0]
            if not isinstance(guard, (s.StrictGreaterThan, s.StrictLessThan)):
                continue
            if (
                guard.lhs == x
                and guard.rhs.is_number
                and guard.rhs.is_real is True
                and guard.rhs.is_finite is True
                and guard.subs(x, a) is s.true
            ):
                replacements[piece] = branch
        trial = trial.xreplace(replacements)
        known = (
            {}
            if lambert_value is None
            else lambert_germs(s, trial, x, a, lambert_value)
        )
        chart = regular_complex_chart if complex_chart else regular_real_chart
        if (
            known is None
            or trial.has(s.Piecewise, s.Float)
            or not chart(s, trial, x, a, known)
        ):
            continue

        def germ(term, known=known):
            return (
                s.simplify(term.xreplace(known).subs(x, a))
                if known
                else term.subs(x, a)
            )

        germs = {
            f: germ(trial),
            **{d: germ(trial.diff(x, d.derivative_count)) for d in derivatives},
        }
        if not all(
            v.is_finite is True and (complex_chart or v.is_real is True)
            for v in germs.values()
        ):
            continue
        instantiated = value.xreplace(assignment)
        residual_chart = (
            regular_complex_chart if complex_chart else regular_principal_residual
        )
        if not residual_chart(s, instantiated, x, a, germs):
            continue
        delta = s.simplify(instantiated.xreplace(germs).subs(x, a))
        if complex_chart and delta.is_number and delta.is_zero is None:
            delta = s.simplify(s.expand_complex(delta))
        if delta.is_number and delta.is_finite is True and delta.is_zero is False:
            return {
                "verdict": "refuted",
                "branch": index,
                "point": str(a),
                "parameters": parameters,
                "residual": str(delta),
            }
    return None


def implicit_point_witness(s, ode, f, result, point, value, parameters):
    """Check a local slope only after proving membership and a simple chart."""
    (x,) = f.args
    u = s.Dummy("u", real=True)
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    slope = f.diff(x)
    if residual.atoms(s.Derivative) != {slope}:
        return None
    for i, eq in enumerate(result if isinstance(result, (list, tuple)) else [result]):
        if not isinstance(eq, s.Equality) or eq.lhs == f:
            continue
        params = (eq.free_symbols | residual.free_symbols) - {x}
        if any(p.name not in parameters for p in params):
            continue
        assignment = {p: s.sympify(parameters[p.name]) for p in params}
        if any(
            any(getattr(v, "is_" + k, None) != b for k, b in p.assumptions0.items())
            for p, v in assignment.items()
        ):
            continue
        relation = (eq.lhs - eq.rhs).xreplace({**assignment, f: u})
        if not regular_real_chart(s, relation, x, point, {u: value}):
            continue
        at = {x: point, u: value}
        if s.simplify(relation.xreplace(at)) != 0:
            continue
        dy = s.simplify(relation.diff(u).xreplace(at))
        if dy.is_nonzero is not True or dy.is_finite is not True:
            continue
        d = s.simplify(-relation.diff(x).xreplace(at) / dy)
        ode = residual.xreplace(assignment)
        germs = {f: value, slope: d}
        if not regular_real_chart(s, ode, x, point, germs):
            continue
        delta = s.simplify(ode.xreplace(germs).subs(x, point))
        if delta.is_finite is True and delta.is_zero is False:
            return {
                "verdict": "refuted",
                "branch": i,
                "point": str(point),
                "value": str(value),
                "slope": str(d),
                "residual": str(delta),
                "parameters": parameters,
            }
    return None


IMPLICIT_POINTS = {
    4394: ("1", "-5", {"C1": "3/2"}),
    4418: ("1", "2*pi/3", {"C1": "-1+sqrt(3)/2+log(2-sqrt(3))"}),
    7966: ("1", "0", {"C1": "1-log(3)"}),
    20419: ("0", "-5*pi/4", {"a": 1, "C1": "5*pi/8+log(2)/4"}),
}


def hypergeometric_point_witness(s, ode, f, eq):
    """Certify the phase of the differentiated hypergeometric primitive at 1617."""
    if not isinstance(eq, s.Equality) or not isinstance(ode, s.Equality):
        return None
    (x,) = f.args
    k = s.Symbol("C1")
    q = s.Rational(2, 3)
    u = s.Dummy("u")
    primitive = (
        u * s.exp(-s.I * s.pi * q) * s.hyper((s.S.Half, q), (s.Rational(3, 2),), u**2)
    )
    if eq.lhs - eq.rhs != primitive.xreplace({u: f}) - k - x**2 / 2:
        return None
    if ode.lhs - ode.rhs != f.diff(x) - x * (f**2 - 1) ** q:
        return None
    point, value = s.S.One, (1 - s.I) / 4
    base = s.expand(1 - value**2)
    if not (abs(value**2) < 1 and s.re(base) > 0 and s.im(base) > 0):
        return None
    # The ratio (1/2)_n/(3/2)_n = 1/(2*n+1) cancels after
    # differentiation. Inside the unit disk the binomial sum gives
    # P'(u) = exp(-I*pi*q) * (1-u**2)**(-q), which is nonzero here.
    # C1 = P(value) - point**2/2 gives exact membership. The required
    # principal power has phase exp(-I*pi*q) relative to base**q;
    # implicit differentiation instead gives exp(+I*pi*q).
    delta = s.simplify(2 * s.I * s.sin(s.pi * q)) * base**q
    return {
        "verdict": "refuted",
        "point": str(point),
        "value": str(value),
        "residual": str(delta),
    }


def complex_lambert_point_witness(s, ode, f, eq):
    """Enclose the residual at x=1, C1=-I without rounding stored floats."""
    if not isinstance(eq, s.Equality) or eq.lhs != f or not isinstance(ode, s.Equality):
        return None

    def dyadic(expr):
        return expr.xreplace({v: s.Rational(v) for v in expr.atoms(s.Float)})

    (x,) = f.args
    body = dyadic(eq.rhs)
    k = s.Symbol("C1")
    a = body.coeff(x, 3)
    atoms = body.atoms(s.LambertW)
    if not a.is_Rational or a.is_positive is not True:
        return None
    if len(atoms) != 1:
        return None
    (w,) = atoms
    if len(w.args) != 1:
        return None
    b = -w.args[0].coeff(k) / s.exp(-(x**3))
    if not b.is_Rational or b.is_positive is not True:
        return None
    if body != a * x**3 - a * (1 + s.LambertW(-b * k * s.exp(-(x**3)))) ** 2:
        return None
    expected = f.diff(x) + x**2 * (s.I * s.sqrt(6 * f - x**3) + s.S.Half)
    if s.expand(dyadic(ode.lhs - ode.rhs) - expected) != 0:
        return None
    try:
        from flint import acb, arb, ctx
    except ImportError:
        return None
    with ctx.workprec(192):
        aa, bb = (arb(int(v.p)) / int(v.q) for v in (a, b))
        i = acb(0, 1)
        z = i * bb * arb(-1).exp()
        if not abs(z).upper() < arb(-1).exp().lower():
            return None
        w0 = z.lambertw()
        radicand = 6 * aa * (1 - (1 + w0) ** 2) - 1
        if (1 + w0).contains(0) or radicand.imag.contains(0):
            return None
        delta = 3 * aa + 6 * aa * w0 + arb(1) / 2 + i * radicand.sqrt()
        if not delta.is_finite() or delta.contains(0):
            return None
        return {
            "verdict": "refuted",
            "point": "1",
            "parameters": {"C1": "-I"},
            "residual_ball": str(delta),
        }


def verify_principal_sine_system(s, odes, funcs, result):
    """Check all components of a two-function system on a shared sine chart."""
    if not all(isinstance(value, (list, tuple)) for value in (odes, funcs, result)):
        return False
    if len(odes) != 2 or len(funcs) != 2 or not 1 <= len(result) <= 4:
        return False
    if not all(getattr(f, "is_Function", False) and len(f.args) == 1 for f in funcs):
        return False
    (t,) = funcs[0].args
    if not t.is_Symbol or funcs[1].args != (t,) or funcs[0] == funcs[1]:
        return False
    derivatives = {f.diff(t) for f in funcs}
    if not all(
        isinstance(e, s.Equality) and e.atoms(s.Derivative) <= derivatives for e in odes
    ):
        return False
    sources = {eq.lhs - eq.rhs for eq in odes}
    if not any(
        sources == {y.diff(t) + s.sqrt(1 - y**2), x.diff(t) - x - 2 * y}
        for x, y in (funcs, tuple(reversed(funcs)))
    ):
        return False
    for pair in result:
        if not isinstance(pair, (list, tuple)) or len(pair) != 2:
            return False
        if not all(isinstance(eq, s.Equality) for eq in pair) or {
            eq.lhs for eq in pair
        } != set(funcs):
            return False
        bodies = [eq.rhs for eq in pair]
        if any(
            b.has(s.Float, s.Integral, s.Derivative, *(f.func for f in funcs))
            for b in bodies
        ):
            return False
        guards = []
        for i, body in enumerate(bodies):
            if isinstance(body, s.Piecewise):
                if len(body.args) != 1:
                    return False
                bodies[i], guard = body.args[0]
                guards.append(guard)
        guard_residual = s.S.Zero
        if guards:
            if (
                len(guards) != 2
                or guards[0] != guards[1]
                or not isinstance(guards[0], s.Equality)
            ):
                return False
            guard = guards[0]
            # This equality describes a regular open chart where cos(phase)>0:
            # the radicand is exactly cos(phase)**2 there. Do not use arbitrary
            # equality guards, which may only hold at isolated points.
            cos = next((side for side in guard.args if side.func == s.cos), None)
            if cos is None:
                return False
            phase = cos.args[0]
            if t not in phase.free_symbols or phase.diff(t) != 1:
                return False
            if set(guard.args) != {cos, s.sqrt(1 - s.sin(phase) ** 2)}:
                return False
            guard_residual = guard.lhs - guard.rhs
            witness = {
                p: s.S.Zero
                for p in (
                    phase.free_symbols
                    | set.union(*(b.free_symbols for b in bodies))
                    | {t}
                )
            }
            if cos.subs(witness) != 1:
                return False
        else:
            witness = {
                p: s.S.Zero for p in set.union(*(b.free_symbols for b in bodies)) | {t}
            }
        if any(b.has(s.Piecewise) or s.count_ops(b) > 40 for b in bodies):
            return False
        # Check regularity before using the identity at general points on
        # the chart. The zero assignment is only a nonemptiness witness.
        params = {k: v for k, v in witness.items() if k != t}
        germs = {}
        for eq, body in zip(pair, bodies, strict=True):
            germs[eq.lhs] = body.xreplace(params)
            germs[eq.lhs.diff(t)] = body.diff(t).xreplace(params)
        if not all(
            regular_real_chart(s, germ, t, s.S.Zero, {}) for germ in germs.values()
        ):
            return False
        substitutions = {eq.lhs: b for eq, b in zip(pair, bodies, strict=True)}
        substitutions.update(
            {f.diff(t): b.diff(t) for f, b in tuple(substitutions.items())}
        )
        for source in sources:
            # At the equilibrium the radicand is identically zero; this
            # is defined even though the radical is singular as a function of y.
            if guards and not regular_real_chart(
                s, source.xreplace(params), t, s.S.Zero, germs
            ):
                return False
            residual = s.expand(source.xreplace(substitutions))
            if residual not in (0, guard_residual, -guard_residual):
                return False
    return bool(result)


def autonomous_component_witness(s, odes, funcs, result, point, parameters):
    """Refute a regular system curve using an autonomous component."""
    if not isinstance(odes, (list, tuple)) or not isinstance(funcs, (list, tuple)):
        return None
    if not funcs or not isinstance(result, (list, tuple)) or len(result) != len(funcs):
        return None
    if not all(isinstance(eq, s.Equality) for eq in result):
        return None
    x = funcs[0].args[0]
    if any(f.args != (x,) for f in funcs) or {eq.lhs for eq in result} != set(funcs):
        return None
    for eq in result:
        if eq.rhs.has(*(f.func for f in funcs)):
            return None
        symbols = eq.rhs.free_symbols - {x}
        if any(p.name not in parameters for p in symbols):
            return None
        assignment = {p: s.sympify(parameters[p.name]) for p in symbols}
        if any(
            any(getattr(v, "is_" + k, None) != b for k, b in p.assumptions0.items())
            for p, v in assignment.items()
        ):
            return None
        trial = eq.rhs.xreplace(assignment)
        if not regular_real_chart(s, trial, x, point, {}):
            return None
    for index, ode in enumerate(odes):
        targets = {f for f in funcs if ode.has(f)}
        if len(targets) != 1:
            continue
        f = targets.pop()
        eq = next(ans for ans in result if ans.lhs == f)
        witness = explicit_chart_witness(s, ode, f, eq, point, parameters)
        if witness:
            return {**witness, "equation": index}
    return None


def rational_valuation(s, expr, t):
    numerator, denominator = s.fraction(s.cancel(expr))
    return s.Poly(numerator, t).monoms()[-1][0] - s.Poly(denominator, t).monoms()[-1][0]


def main():
    import sympy as s

    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("replay", type=Path)
    p.add_argument("--cache", type=Path, default=CACHE)
    args = p.parse_args()
    if s.__version__ != "1.14.0":
        p.error("requires SymPy 1.14.0")
    corpus = {problem["id"]: problem for problem in load(args.cache)}
    with args.replay.open(encoding="utf-8") as stream:
        for line in stream:
            if not line.endswith("\n"):
                break  # allow inspecting a live replay, never count a partial record
            row = json.loads(line)
            problem = corpus[row["id"]]
            if row["source_sha256"] != problem["source_sha256"]:
                p.error(f"source digest mismatch: {row['id']}")
            identity = {k: row[k] for k in ("id", "engine", "class", "source_sha256")}
            identity["candidate_sha256"] = candidate_digest(row)
            if "mode" in row:
                identity["mode"] = row["mode"]
            if not row["solve"].get("returned"):
                check = {"verdict": "not-returned"}
            else:
                try:
                    operands, kwargs = Constructor(s).program(problem["source"])
                    candidate = Constructor(s).candidate(
                        row["solve"]["candidate_srepr"]
                    )
                    func = kwargs.get(
                        "func", operands[1] if len(operands) > 1 else None
                    )
                    check = check_scalar(
                        s,
                        operands[0],
                        func,
                        kwargs.get("ics"),
                        candidate,
                        requested_centre=kwargs.get("x0"),
                    )
                    if check["verdict"] == "unsupported" and (
                        probe := REAL_CHART_POINTS.get(row["id"])
                    ):
                        point, parameters = probe
                        if row["id"] == 17108 and row["engine"] == "sympy":
                            # The pinned family numbers this branch with the
                            # opposite constant; use the same trial value.
                            parameters = {"C1": "-1/2"}
                        witness = explicit_chart_witness(
                            s,
                            operands[0],
                            func,
                            candidate,
                            s.sympify(point),
                            parameters,
                            complex_chart=row["id"]
                            in (4202, 6821, 6981, 14042, 17272, 24355),
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}

                    if check["verdict"] == "unsupported" and (
                        probe := LAMBERT_POINTS.get(row["id"])
                    ):
                        point, parameters, w = probe
                        witness = explicit_chart_witness(
                            s,
                            operands[0],
                            func,
                            candidate,
                            s.sympify(point),
                            parameters,
                            lambert_value=s.sympify(w),
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}
                    if check["verdict"] == "unsupported" and (
                        probe := IMPLICIT_POINTS.get(row["id"])
                    ):
                        point, value, parameters = probe
                        witness = implicit_point_witness(
                            s,
                            operands[0],
                            func,
                            candidate,
                            s.sympify(point),
                            s.sympify(value),
                            parameters,
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}
                    if check["verdict"] == "unsupported" and row["id"] == 1617:
                        witness = hypergeometric_point_witness(
                            s, operands[0], func, candidate
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}
                    if check["verdict"] == "unsupported" and row["id"] == 11923:
                        witness = complex_lambert_point_witness(
                            s, operands[0], func, candidate
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}
                    if check["verdict"] == "unsupported" and row["id"] == 21752:
                        if not kwargs.get("ics") and verify_principal_sine_system(
                            s, operands[0], func, candidate
                        ):
                            check = {
                                "verdict": "residual-zero",
                                "scope": "regular coupled sine chart",
                            }
                        witness = autonomous_component_witness(
                            s, operands[0], func, candidate, s.pi, {"C1": 1, "C2": 0}
                        )
                        if witness:
                            check = {"verdict": "refuted", "branches": [witness]}

                except (
                    ValueError,
                    TypeError,
                    NotImplementedError,
                    s.PolynomialError,
                    RecursionError,
                ) as exc:
                    check = {
                        "verdict": "unsupported",
                        "reason": f"{type(exc).__name__}: {exc}",
                    }
            print(json.dumps({**identity, **check}), flush=True)


if __name__ == "__main__":
    main()
