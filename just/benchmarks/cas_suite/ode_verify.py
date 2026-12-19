"""Independent SymPy ODE substitution checks, separate from the solving engine."""

import hashlib
import random

from .ode_ball import enclosure
from .ode_family import linear_family


def branches(ode, result):
    if isinstance(ode, (tuple, list)):
        return (
            result
            if isinstance(result, (tuple, list))
            and result
            and isinstance(result[0], (tuple, list))
            else [result]
        )
    return list(result) if isinstance(result, (tuple, list)) else [result]


def implicit_residual(ode, relation, f, s):
    """Prove the original ODE on regular points of a scalar implicit curve."""
    if (
        f is None
        or len(f.args) != 1
        or not isinstance(relation, s.Equality)
        or relation.lhs == f
        or relation.rhs == f
    ):
        return False
    x = f.args[0]
    u = s.Dummy("dependent")
    curve = (relation.lhs - relation.rhs).xreplace({f: u})
    if curve.has(s.Derivative) or not curve.has(u):
        return False
    slope = curve.diff(u)
    if slope == 0:
        return False
    first = -curve.diff(x) / slope
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    substitutions = {f: u}
    for derivative in residual.atoms(s.Derivative):
        if (
            derivative.expr != f
            or any(v != x for v, _ in derivative.variable_count)
            or derivative.derivative_count > 2
        ):
            return False
        substitutions[derivative] = (
            first
            if derivative.derivative_count == 1
            else first.diff(x) + first.diff(u) * first
        )
    numerator = s.cancel(residual.xreplace(substitutions)).as_numer_denom()[0]
    if numerator == 0:
        return True
    if not numerator.is_polynomial(u) or not curve.is_polynomial(u):
        # On regular points, write w = u**(1/d) using the principal power.
        # Rewrite each power of that same base before replacing u with w**d;
        # this does not identify (w**d)**(1/d) with w for arbitrary w.
        powers = {p for p in numerator.atoms(s.Pow) | curve.atoms(s.Pow) if p.base == u}
        degree = next(
            (
                d
                for d in (2, 3)
                if powers and all((d * p.exp).is_Integer for p in powers)
            ),
            None,
        )
        if degree is None or any(abs(degree * p.exp) > 12 for p in powers):
            return False
        w = s.Dummy("dependent_root")
        substitutions = {p: w ** (degree * p.exp) for p in powers}
        substitutions[u] = w**degree
        numerator = s.cancel(numerator.xreplace(substitutions)).as_numer_denom()[0]
        curve = curve.xreplace(substitutions)
        u = w
        if not numerator.is_polynomial(u) or not curve.is_polynomial(u):
            return False
    # Pseudo-remainder avoids introducing poles by dividing by a leading coefficient.
    polynomial = s.Poly(curve, u, domain="EX")
    remainder = s.Poly(numerator, u, domain="EX").prem(polynomial)
    # Division-free verification is unconditional only when the leading
    # coefficient is provably nonzero; otherwise a rank drop is possible.
    return polynomial.LC().is_zero is False and all(
        s.cancel(a) == 0 for a in remainder.all_coeffs()
    )


def explicit_quadrature_residual(ode, relation, f, s):
    """Check scalar quadratures by differentiating, never integrating them."""
    if (
        f is None
        or len(f.args) != 1
        or not isinstance(relation, s.Equality)
        or relation.lhs != f
        or not relation.rhs.has(s.Integral)
    ):
        return False
    x = f.args[0]
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    reps = {f: relation.rhs}
    for derivative in residual.atoms(s.Derivative):
        if (
            derivative.expr != f
            or any(v != x for v, _ in derivative.variable_count)
            or derivative.derivative_count > 2
        ):
            return False
        reps[derivative] = relation.rhs.diff(x, derivative.derivative_count)
    numerator = s.cancel(residual.xreplace(reps)).as_numer_denom()[0]
    if numerator == 0:
        return True
    if relation.rhs.has(s.besselj, s.bessely):
        basis = relation.rhs.atoms(s.besselj, s.bessely)
        if len(basis) == 2 and {b.func for b in basis} == {s.besselj, s.bessely}:
            (j,) = [b for b in basis if b.func == s.besselj]
            nu, z = j.args
            y = s.bessely(nu, z)
            if y in basis:
                shifts = {}
                for kind in (s.besselj, s.bessely):
                    b0, b1 = kind(nu, z), kind(nu + 1, z)
                    bm = 2 * nu * b0 / z - b1
                    shifts[kind(nu - 1, z)] = bm
                    shifts[kind(nu - 2, z)] = 2 * (nu - 1) * bm / z - b0
                    shifts[kind(nu + 2, z)] = 2 * (nu + 1) * b1 / z - b0
                j1, y1 = s.besselj(nu + 1, z), s.bessely(nu + 1, z)
                try:
                    _, remainder = s.reduced(
                        s.expand(numerator.xreplace(shifts)),
                        [j1 * y - j * y1 - 2 / (s.pi * z)],
                        j,
                        j1,
                        y,
                        y1,
                        domain="EX",
                    )
                except s.PolynomialError:
                    return False
                return s.cancel(remainder) == 0
    # Reduce by the Airy Wronskian only when all four functions have the
    # same argument; different arguments do not share this identity.
    kinds = (s.airyai, s.airyaiprime, s.airybi, s.airybiprime)
    airy = numerator.atoms(*kinds)
    args = {a.args for a in airy}
    if len(args) != 1 or len(airy) != 4:
        return False
    ai, aip, bi, bip = (kind(*next(iter(args))) for kind in kinds)
    try:
        _, remainder = s.reduced(
            numerator, [ai * bip - aip * bi - 1 / s.pi], ai, aip, bi, bip, domain="EX"
        )
    except s.PolynomialError:
        return False
    return s.cancel(remainder) == 0


def gauss_residual(ode, relation, f, s):
    """Reduce second derivatives of 2F1 by their defining equation.

    Prove the identity on regular local branches, without assuming the
    dependent-variable coordinate or any radical is positive.
    """
    if (
        f is None
        or len(f.args) != 1
        or not isinstance(relation, s.Equality)
        or relation.lhs != f
    ):
        return False
    x = f.args[0]
    body = relation.rhs
    heads = sorted(body.atoms(s.hyper), key=s.default_sort_key)
    if not 1 <= len(heads) <= 4:
        return False
    ode = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivatives = ode.atoms(s.Derivative)
    if any(
        d.expr != f
        or d.derivative_count > 2
        or any(v != x for v, _ in d.variable_count)
        for d in derivatives
    ):
        return False
    z = s.Dummy("gauss_argument")
    replacements, rules = {}, {}
    used_heads = {app.func for expr in (ode, body) for app in expr.atoms(s.Function)}
    for head in heads:
        if any(p.has(x) for p in (*head.ap, *head.bq)):
            return False
        t = head.argument
        if t.has(s.hyper):
            return False
        if len(head.ap) == 1 and not head.bq:
            (a,) = head.ap
            replacements[head] = (1 - t) ** (-a)
            continue
        if len(head.ap) != 2 or len(head.bq) != 1 or s.cancel(t * (1 - t)) == 0:
            return False
        (a, b), (c,) = head.ap, head.bq
        if c.is_integer is not False and c.is_positive is not True:
            return False
        # Small terminating Gauss series are polynomials, so do not treat
        # their value and derivative as independent symbolic quantities.
        degree = next((-int(p) for p in (a, b) if p.is_Integer and -8 <= p <= 0), None)
        if degree is not None:
            coefficient = s.S.One
            polynomial = coefficient
            for k in range(degree):
                coefficient *= (a + k) * (b + k) / ((c + k) * (k + 1))
                polynomial += coefficient * t ** (k + 1)
            replacements[head] = polynomial
            continue
        h = s.Function(f"gauss_{s.Dummy().dummy_index}")
        if h in used_heads:
            return False
        value = h(z)
        replacements[head] = h(t)
        rules[h] = (
            t,
            (a * b * value + ((a + b + 1) * z - c) * value.diff(z)) / (z * (1 - z)),
        )
    body = body.xreplace(replacements)
    residual = ode.xreplace(
        {f: body, **{d: body.diff(x, d.derivative_count) for d in derivatives}}
    )

    def replace_second(d, point, var):
        if (
            d.derivative_count != 2
            or d.variables != (var, var)
            or d.expr.args != (var,)
        ):
            return None
        rule = rules.get(d.expr.func)
        return rule[1].subs(z, point) if rule and rule[0] == point else None

    reduced = {}
    for d in residual.atoms(s.Derivative):
        value = replace_second(d, x, x)
        if value is not None:
            reduced[d] = value
    for sub in residual.atoms(s.Subs):
        if isinstance(sub.expr, s.Derivative) and len(sub.variables) == 1:
            value = replace_second(sub.expr, sub.point[0], sub.variables[0])
            if value is not None:
                reduced[sub] = value
    return s.factor(s.cancel(residual.xreplace(reduced))) == 0


def implicit_initial_residual(relation, f, condition, value, s):
    """Check scalar value data at a regular point of an implicit curve."""
    if (
        not isinstance(relation, s.Equality)
        or f is None
        or len(f.args) != 1
        or relation.lhs == f
        or relation.rhs == f
        or condition.func != f.func
        or len(condition.args) != 1
    ):
        return None
    x = f.args[0]
    y = s.Dummy("initial_value")
    curve = (relation.lhs - relation.rhs).xreplace({f: y})
    if curve.has(s.Derivative):
        return None
    point = {x: condition.args[0], y: value}
    slope = s.cancel(curve.diff(y).subs(point, simultaneous=True))
    if slope.is_finite is not True or slope.is_zero is not False:
        return None
    at_point = curve.subs(point, simultaneous=True)
    # Collapse only finite integrals with identical endpoints. Do not invoke
    # quadrature search just to verify a condition at the base point.
    return s.cancel(
        at_point.replace(
            lambda e: (
                isinstance(e, s.Integral)
                and len(e.limits) == 1
                and len(e.limits[0]) == 3
                and e.limits[0][1] == e.limits[0][2]
                and e.function.subs(e.limits[0][0], e.limits[0][1]).is_finite is True
            ),
            lambda _: s.S.Zero,
        )
    )


def parameter_piecewise_certificate(ode, branch, f, ics, s):
    """Prove all advertised arms of a finite parameter-only case split."""
    if (
        isinstance(ode, (tuple, list))
        or not isinstance(branch, s.Equality)
        or f is None
        or branch.lhs != f
        or not isinstance(branch.rhs, s.Piecewise)
        or len(f.args) != 1
        or len(branch.rhs.args) != 2
        or len(ics or {}) != 1
    ):
        return None
    (x,) = f.args
    ((zero, zcond), (positive, pcond)) = branch.rhs.args
    if not isinstance(zcond, s.Equality):
        return None
    parameter = zcond.lhs if zcond.rhs == 0 else zcond.rhs if zcond.lhs == 0 else None
    if not isinstance(parameter, s.Symbol) or parameter == x:
        return None
    pos_conditions = (
        (parameter > 0,)
        if parameter.is_real
        else (s.re(parameter) > 0, s.Eq(s.im(parameter), 0))
    )
    if pcond != s.And(*pos_conditions) or positive.has(s.nan) or zero.has(s.nan):
        return None
    ((ic, value),) = ics.items()
    if ic.func != f.func or len(ic.args) != 1:
        return None
    original = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    derivatives = original.atoms(s.Derivative)
    if any(d.expr != f or d.variables != (x,) for d in derivatives):
        return None
    for candidate, special in (
        (zero, s.S.Zero),
        (positive, s.Dummy("positive", positive=True)),
    ):
        candidate = candidate.xreplace({parameter: special})
        check = original.xreplace({parameter: special}).xreplace(
            {f: candidate, **{d: candidate.diff(x) for d in derivatives}}
        )
        if (
            s.cancel(check) != 0
            or s.cancel(
                (candidate.subs(x, ic.args[0]) - value).xreplace({parameter: special})
            )
            != 0
        ):
            return None
    return {
        "ode_zero": True,
        "passed": True,
        "checkodesol": "verified on declared parameter strata",
        "ics": [
            {
                "condition": str(ic),
                "residual": "0",
                "zero": True,
                "verified_wrong": False,
            }
        ],
    }


def anchor_primitive_differences(expr, s):
    """Rewrite F(x)-F(a) for the same unevaluated primitive as a finite integral."""

    def rewrite(total):
        terms = list(s.Add.make_args(total))
        for primitive in total.atoms(s.Integral):
            if len(primitive.limits) != 1 or len(primitive.limits[0]) != 1:
                continue
            (x,) = primitive.limits[0]
            for anchored in total.atoms(s.Integral):
                if (
                    anchored.function != primitive.function
                    or len(anchored.limits) != 1
                    or len(anchored.limits[0]) != 2
                    or anchored.limits[0][0] != x
                ):
                    continue
                a = anchored.limits[0][1]
                if x in a.free_symbols:
                    continue
                for term in terms:
                    weight = term.coeff(primitive)
                    if (
                        term not in terms
                        or weight == 0
                        or term != weight * primitive
                        or -weight * anchored not in terms
                    ):
                        continue
                    t = s.Dummy("anchor")
                    definite = s.Integral(
                        primitive.function.xreplace({x: t}), (t, a, x)
                    )
                    terms.remove(term)
                    terms.remove(-weight * anchored)
                    terms.append(weight * definite)
                    break
        return s.Add(*terms)

    return expr.replace(lambda e: e.is_Add and e.has(s.Integral), rewrite)


def principal_slope_certificate(ode, relation, f, ics, s):
    """Check a guarded circular slope without differentiating outside its chart."""
    if (
        ics
        or not isinstance(relation, s.Equality)
        or relation.lhs != f
        or f is None
        or len(f.args) != 1
        or not isinstance(relation.rhs, s.Piecewise)
        or len(relation.rhs.args) != 1
    ):
        return False
    x = f.args[0]
    if not isinstance(x, s.Symbol):
        return False
    body, guard = relation.rhs.args[0]
    if not isinstance(guard, s.StrictGreaterThan) or guard.rhs != 0:
        return False
    u = body / x
    if not isinstance(u, s.Pow) or u.exp != s.S.Half:
        return False
    if guard.lhs not in (s.re(u), s.expand_complex(s.re(u))):
        return False
    v = (u - 1 / u) / 2
    if s.simplify(s.diff(body, x) - v) != 0:
        return False
    residual = ode.lhs - ode.rhs if isinstance(ode, s.Equality) else ode
    slope = f.diff(x)
    chart = x * (s.sqrt(1 + slope**2) + slope) - f
    # On Re(u)>0, Re(u+1/u)>0 too, so (u+1/u)/2 is the
    # principal square root of 1+v**2. Its sum with v is exactly u.
    return residual == chart or residual == -chart


def symbolic(ode, result, func, ics, s):
    from sympy.solvers.ode.subscheck import checkodesol, checksysodesol

    reports = []
    for branch in branches(ode, result):
        if (
            ics
            and isinstance(branch, s.Equality)
            and branch.lhs == func
            and branch.rhs.has(s.Integral)
        ):
            branch = s.Eq(branch.lhs, anchor_primitive_differences(branch.rhs, s))
        if (
            certificate := parameter_piecewise_certificate(ode, branch, func, ics, s)
        ) is not None:
            reports.append(certificate)
            continue
        if not isinstance(ode, (tuple, list)) and (
            explicit_quadrature_residual(ode, branch, func, s)
            or gauss_residual(ode, branch, func, s)
            or implicit_residual(ode, branch, func, s)
            or principal_slope_certificate(ode, branch, func, ics, s)
        ):
            check = (True, s.S.Zero)
        else:
            check = (
                checksysodesol(ode, branch)
                if isinstance(ode, (tuple, list))
                else checkodesol(ode, branch, func=func)
            )
        pairs = check if isinstance(check, list) else [check]
        good = all(bool(p[0]) for p in pairs)
        item = {"ode_zero": good, "checkodesol": str(check), "ics": []}
        equations = branch if isinstance(branch, (tuple, list)) else [branch]
        explicit = {eq.lhs: eq.rhs for eq in equations if isinstance(eq, s.Equality)}
        for condition, value in (ics or {}).items():
            functions = {
                f.func: s.Lambda(f.args, rhs)
                for f, rhs in explicit.items()
                if getattr(f, "is_Function", False) and all(a.is_Symbol for a in f.args)
            }
            residual = implicit_initial_residual(branch, func, condition, value, s)
            if residual is None:
                residual = (
                    condition.subs(functions).subs(explicit, simultaneous=True).doit()
                    - value
                ).simplify()
            item["ics"].append(
                {
                    "condition": str(condition),
                    "residual": str(residual),
                    "zero": residual == 0,
                    "verified_wrong": bool(residual.is_Rational and residual != 0),
                }
            )
        item["passed"] = good and all(c["zero"] for c in item["ics"])
        reports.append(item)
    return {
        "complete_family": linear_family(ode, result, func, ics, s),
        "passed": bool(reports) and all(r["passed"] for r in reports),
        "verified_wrong": any(c["verified_wrong"] for r in reports for c in r["ics"]),
        "branches": reports,
    }


def sample_symbol(symbol, s, rng):
    """Never refute a solution with a point contradicting declared assumptions."""
    for _ in range(40):
        value = (
            s.Integer(rng.randint(1, 29))
            if symbol.is_integer
            else s.Rational(rng.randint(1, 29), 11)
        )
        if symbol.is_zero:
            value = s.Integer(0)
        elif symbol.is_imaginary:
            value *= s.I
        elif symbol.is_real is False:
            value *= 1 + s.I
        elif symbol.is_negative or symbol.is_nonpositive:
            value = -value
        if all(
            getattr(value, "is_" + name, None) == truth
            for name, truth in symbol.assumptions0.items()
        ):
            return value
    raise ValueError("cannot sample declared assumptions")


def numeric_primitives(expr, s):
    """Fix the arbitrary primitive constant at 1, consistently in all terms.

    Only a numeric-check convention; the independent symbolic proof always uses
    the original result. Finite limits are untouched. Singular paths are unknown.
    """
    return expr.replace(
        lambda e: isinstance(e, s.Integral) and any(len(lim) < 3 for lim in e.limits),
        lambda e: s.Integral(
            e.function,
            *(
                tuple(lim) if len(lim) == 3 else (lim[0], s.Integer(1), lim[-1])
                for lim in e.limits
            ),
        ),
    )


def regular_at(expressions, values, assignment, s):
    """Reject original-domain holes before simultaneous substitution cancels them."""
    for expr in expressions:
        for power in expr.atoms(s.Pow):
            if power.exp.is_negative:
                base = power.base.xreplace(values).subs(assignment)
                if base.is_zero is True:
                    return False
                if (
                    base.is_zero is None
                    and not base.free_symbols
                    and base.evalf(50).is_zero is True
                ):
                    return False
        for call in expr.atoms(s.Function):
            value = call.xreplace(values).subs(assignment)
            if value.has(s.nan, s.zoo, s.oo, -s.oo) or value.is_finite is False:
                return False
    return True


def numeric(ode, result, func, ics, s, seed):
    """Evaluate original ODE terms using candidate derivative values, not a
    simplified checkodesol residual. Every returned branch is checked. Implicit
    scalar curves use the implicit-function theorem at verified simple roots.
    Unsupported or insufficient samples are unknown, never successful checks.
    """
    from sympy.core.function import AppliedUndef

    odes = list(ode) if isinstance(ode, (tuple, list)) else [ode]
    functions = (
        list(func)
        if isinstance(func, (tuple, list))
        else [func]
        if func is not None
        else []
    )
    if not functions:
        functions = sorted(
            {
                d.expr
                for e in odes
                for d in e.atoms(s.Derivative)
                if isinstance(d.expr, AppliedUndef)
            },
            key=str,
        )
    if not functions or len({f.args for f in functions}) != 1:
        return {
            "passed": False,
            "reason": "cannot identify common dependent variable",
            "branches": [],
        }
    x = functions[0].args[0]
    if not isinstance(x, s.Symbol):
        return {
            "passed": False,
            "reason": "non-symbol independent variable",
            "branches": [],
        }
    originals = [e.lhs - e.rhs if isinstance(e, s.Equality) else e for e in odes]
    rng = random.Random(
        int.from_bytes(hashlib.sha256(str(seed).encode()).digest()[:8], "big")
    )
    # For prescribed unary forcing, probe a concrete smooth function in both
    # the original equation and the candidate (including under integrals).
    # The separate symbolic worker still checks the arbitrary forcing itself.
    probes = {}
    if len(functions) == len(odes) == 1:
        forcing = originals[0].atoms(AppliedUndef) - set(functions)
        if (
            len(forcing) == 1
            and all(g.args == (x,) and g.func != functions[0].func for g in forcing)
            and not any(d.has(*forcing) for d in originals[0].atoms(s.Derivative))
            and not any(
                s.sympify(expr).has(*(g.func for g in forcing))
                for item in (ics or {}).items()
                for expr in item
            )
        ):
            (g,) = forcing
            t = s.Dummy("forcing_probe")
            probes[g.func] = s.Lambda(t, 1 + rng.randint(1, 5) * t + t**2)

    def probe(expr):
        return (
            expr.xreplace(
                {
                    g: probes[g.func](*g.args)
                    for g in expr.atoms(AppliedUndef)
                    if g.func in probes and len(g.args) == 1
                }
            )
            if probes
            else expr
        )

    def evaluate_probe_integrals(expr):
        # Avoid repeatedly performing numerical quadrature for the same
        # elementary test forcing. Keep all other integrands untouched.
        def evaluate(integral):
            if (
                len(integral.limits) != 1
                or len(integral.limits[0]) != 3
                or s.count_ops(integral.function) > 24
            ):
                return integral
            t, lo, hi = integral.limits[0]
            integrand = s.expand(integral.function)
            terms = s.Add.make_args(integrand)
            if len(terms) > 8:
                return integral
            out = []
            for term in terms:
                factors = [f for f in s.Mul.make_args(term) if f.func == s.exp]
                if len(factors) > 1:
                    return integral
                exp = factors[0] if factors else s.S.One
                k = s.diff(exp.args[0], t) if factors else s.S.Zero
                if k.is_Rational is not True:
                    return integral
                try:
                    polynomial = s.Poly(term / exp, t, domain=s.QQ)
                except (s.PolynomialError, s.polys.polyerrors.CoercionFailed):
                    return integral
                if polynomial.degree() > 4:
                    return integral
                p = polynomial.as_expr()
                primitive = (
                    sum((-1) ** j * p.diff(t, j) / k ** (j + 1) for j in range(5)) * exp
                    if k
                    else polynomial.integrate().as_expr() * exp
                )
                out.append(primitive.subs(t, hi) - primitive.subs(t, lo))
            return s.Add(*out)

        return expr.replace(lambda e: isinstance(e, s.Integral), evaluate)

    originals = [probe(e) for e in originals]
    reports = []
    for branch in branches(ode, result):
        equations = list(branch) if isinstance(branch, (list, tuple)) else [branch]
        mapping = {}
        implicit = None
        if not all(isinstance(e, s.Equality) for e in equations):
            reports.append(
                {"passed": False, "reason": "not equality solutions", "points": []}
            )
            continue
        if any(eq.has(s.Order) for eq in equations):
            reports.append(
                {
                    "passed": False,
                    "reason": "formal power series is not an exact solution",
                    "points": [],
                }
            )
            continue
        equations = [numeric_primitives(probe(eq), s) for eq in equations]
        if probes:
            equations = [evaluate_probe_integrals(eq) for eq in equations]
        for eq in equations:
            if eq.lhs in functions and not eq.rhs.has(*functions):
                mapping[eq.lhs] = eq.rhs
            elif eq.rhs in functions and not eq.lhs.has(*functions):
                mapping[eq.rhs] = eq.lhs
        if len(mapping) != len(functions):
            if len(functions) != 1 or len(equations) != 1:
                reports.append(
                    {
                        "passed": False,
                        "reason": "unresolved coupled/implicit system",
                        "points": [],
                    }
                )
                continue
            u = s.Dummy("ode_value")
            curve = (equations[0].lhs - equations[0].rhs).xreplace({functions[0]: u})
            if curve.has(*functions) or curve.has(s.Derivative):
                reports.append(
                    {
                        "passed": False,
                        "reason": "implicit derivative relation",
                        "points": [],
                    }
                )
                continue
            du = s.diff(curve, u)
            if du == 0:
                reports.append(
                    {
                        "passed": False,
                        "reason": "implicit curve independent of y",
                        "points": [],
                    }
                )
                continue
            implicit = (u, curve, du)
            first = -s.diff(curve, x) / du
        derivs = set().union(*(e.atoms(s.Derivative) for e in originals))
        formulas = {}
        unsupported = False
        for d in derivs:
            if d.expr not in functions or any(v != x for v, _ in d.variable_count):
                unsupported = True
                break
            order = sum(n for _, n in d.variable_count)
            if implicit:
                value = first
                for _ in range(1, order):
                    value = s.diff(value, x) + s.diff(value, u) * first
                formulas[d] = value
            else:
                formulas[d] = s.diff(mapping[d.expr], x, order)
        if unsupported:
            reports.append(
                {
                    "passed": False,
                    "reason": "unsupported derivative variables",
                    "points": [],
                }
            )
            continue
        symbols = set().union(*(e.free_symbols for e in originals + equations)) - {x}
        if implicit:
            symbols.discard(u)
        params = {}
        for p in sorted(symbols, key=str):
            params[p] = sample_symbol(p, s, rng)
        anchors = []
        guesses = [s.Rational(1, 2), s.Integer(-1), s.Integer(2), s.I]
        if implicit and ics and len(ics) == 1:
            ((condition, value),) = ics.items()
            if condition.func == functions[0].func and len(condition.args) == 1:
                centre = s.sympify(condition.args[0]).subs(params)
                anchor_guess = s.sympify(value).subs(params)
                if all(
                    p.is_finite is True and not p.free_symbols
                    for p in (centre, anchor_guess)
                ):
                    guesses.insert(0, anchor_guess)
                    # Check nearby points on either side of the prescribed
                    # value, rather than hoping the global random probes lie
                    # in the local IVP's existence interval.
                    for j in range(1, 8):
                        for sign in (-1, 1):
                            point = centre + sign * s.Rational(j, 64)
                            if all(
                                getattr(point, "is_" + name, None) == truth
                                for name, truth in x.assumptions0.items()
                            ):
                                anchors.append(point)
        points = []
        failures = []
        seen = set()
        refuted, exact_wrong = False, False
        for attempt in range(32):
            if len(points) >= 6:
                break
            value = (
                anchors[attempt] if attempt < len(anchors) else sample_symbol(x, s, rng)
            )
            if value in seen:
                continue
            seen.add(value)
            assignment = {**params, x: value}
            try:
                if implicit:
                    local = curve.subs(assignment)
                    root = None
                    for guess in guesses:
                        try:
                            trial = s.nsolve(
                                local,
                                u,
                                guess,
                                prec=65,
                                tol=s.Float("1e-50"),
                                maxsteps=40,
                            )
                            error = abs(complex(local.subs(u, trial).evalf(40)))
                            slope = abs(
                                complex(du.subs(assignment).subs(u, trial).evalf(40))
                            )
                            if error < 1e-35 and slope > 1e-10:
                                root = trial
                                break
                        except Exception as exc:  # noqa: BLE001 -- CAS evaluation failures are evidence, not passes
                            if len(failures) < 8:
                                failures.append(
                                    f"implicit root: {type(exc).__name__}: {exc}"[:300]
                                )
                    if root is None:
                        continue
                    assignment[u] = root
                    exact_values = {functions[0]: root}
                else:
                    exact_values = {
                        f: rhs.subs(assignment) for f, rhs in mapping.items()
                    }
                exact_values.update(
                    {d: rhs.subs(assignment) for d, rhs in formulas.items()}
                )
                if not regular_at(
                    [*originals, *mapping.values(), *formulas.values()],
                    exact_values,
                    assignment,
                    s,
                ):
                    raise ValueError(
                        "singular point in original ODE or candidate domain"
                    )
                if any(v.has(s.Order) for v in exact_values.values()):
                    continue
                errors = []
                confirmed_errors = []
                certificates = []
                ball_residuals = []
                mismatch = False
                for ode_index, expr in enumerate(originals):
                    # Sum numerical terms only after substituting candidate values;
                    # never evaluate an already-simplified symbolic zero residual.
                    terms = s.Add.make_args(s.expand(expr))
                    substituted = [
                        term.xreplace(exact_values).subs(assignment) for term in terms
                    ]
                    # An approximate implicit root does not define a certified point.
                    ball_residuals.append(
                        None if implicit else enclosure(substituted, s)
                    )
                    values = [term.evalf(50) for term in substituted]
                    if any(
                        v.free_symbols
                        or v.has(s.nan, s.zoo, s.oo, -s.oo)
                        or v.is_finite is not True
                        for v in values
                    ):
                        raise ValueError("nonfinite or unresolved term")
                    scale = max(s.Integer(1), *(abs(v) for v in values))
                    error = abs(sum(values, s.Integer(0))) / scale
                    errors.append(str(error))
                    if error > s.Float("1e-12"):
                        more = [
                            term.xreplace(exact_values).subs(assignment).evalf(80)
                            for term in terms
                        ]
                        confirmed = abs(sum(more, s.Integer(0))) / max(
                            s.Integer(1), *(abs(v) for v in more)
                        )
                        confirmed_errors.append(str(confirmed))
                        if confirmed > s.Float("1e-12"):
                            mismatch = True
                            if not implicit:
                                exact = (
                                    expr.xreplace(exact_values)
                                    .subs(assignment)
                                    .simplify()
                                )
                                if exact.is_Rational and exact != 0:
                                    exact_wrong = True
                                    certificates.append(
                                        {
                                            "ode_index": ode_index,
                                            "exact_nonzero_residual": str(exact),
                                        }
                                    )
                    elif error > s.Float("1e-25"):
                        raise ValueError("precision ambiguity")
                points.append(
                    {
                        "x": str(value),
                        "parameters": {str(k): str(v) for k, v in params.items()},
                        "relative_errors": errors,
                        "confirmed_errors": confirmed_errors,
                        "exact_counterexamples": certificates,
                        "ball_residuals": ball_residuals,
                        "dependent_values": {
                            str(f): str(exact_values[f]) for f in functions
                        },
                        "mismatch": mismatch,
                    }
                )
                refuted |= mismatch
            except Exception as exc:  # noqa: BLE001 -- keep unsupported evaluations explicitly inconclusive
                if len(failures) < 8:
                    failures.append(f"point: {type(exc).__name__}: {exc}"[:300])
                continue
        reports.append(
            {
                "passed": len(points) >= 6 and not refuted,
                "refuted": refuted,
                "verified_wrong": exact_wrong,
                "points": points,
                "evaluation_failures": failures,
                "numeric_primitive_anchor": 1,
                "implicit": implicit is not None,
            }
        )
    return {
        "passed": bool(reports) and all(r["passed"] for r in reports),
        "verified_wrong": any(r.get("verified_wrong") for r in reports),
        "refuted": any(r.get("refuted") for r in reports),
        **(
            {"prescribed_forcing_probes": {str(k): str(v) for k, v in probes.items()}}
            if probes
            else {}
        ),
        "branches": reports,
    }
