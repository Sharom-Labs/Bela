"""Conservative fallback obligations for the high-unknown scalar operations."""

from itertools import islice, product

from just.fuzzing import _fuzz_interval_proofs as intervals
from just.fuzzing._fuzz_extended_checks import bad, good, unknown


def require_exact(row):
    """Keep counterexamples but never promote agreement at finitely many points."""
    if row["kind"] == "certified-at-points":
        return unknown("agreement at sampled points does not prove the obligation")
    return row


def _continuous(m, e, x, fuel):
    """Entire-on-R fragment used before differentiating a held primitive."""
    fuel[0] -= 1
    if fuel[0] < 0:
        return False
    if e == x or e.is_Rational or e in (m.pi, m.E):
        return True
    if e.free_symbols == set() and e.is_real is True and e.is_finite is True:
        return not e.has(m.Float, m.Integral, m.Derivative)
    if e.func == m.Pow:
        return e.exp.is_Integer and 0 <= e.exp <= 64 and _continuous(m, e.base, x, fuel)
    return e.func in (m.Add, m.Mul, m.exp, m.sin, m.cos) and all(
        _continuous(m, a, x, fuel) for a in e.args
    )


def held_ode(m, equation, function, candidate, kw):
    """Check first-order derivative-only ODEs without evaluating Integrals."""
    if (
        kw.get("ics")
        or not isinstance(candidate, m.Equality)
        or candidate.lhs != function
    ):
        return None
    from sympy_bela.sympy.core.function import AppliedUndef
    from just.fuzzing._checker_ops import check_simplify

    if not isinstance(function, AppliedUndef) or len(function.args) != 1:
        return None
    x = function.args[0]
    if not isinstance(x, m.Symbol):
        return None
    eq = equation.lhs - equation.rhs if isinstance(equation, m.Equality) else equation
    d = m.Derivative(function, x)
    jet = m.Dummy("jet")
    remainder = eq.xreplace({d: jet}) - jet
    if remainder.has(jet, AppliedUndef, m.Derivative):
        return None
    rhs = candidate.rhs
    integrals = rhs.atoms(m.Integral)
    if not integrals or len(integrals) > 4:
        return None
    # Keep the integration constant and every ordinary term. Only linear,
    # constant multiples of single-variable locally integrable functions.
    tokens = {i: m.Dummy("primitive") for i in sorted(integrals, key=str)}
    mapped = rhs.xreplace(tokens)
    ordinary = mapped.xreplace(dict.fromkeys(tokens.values(), m.S.Zero))
    derivative = ordinary.diff(x)
    for i, t in tokens.items():
        if i.limits != ((x,),):
            return None
        if not _continuous(m, i.function, x, [128]):
            try:
                # A finite ordered partition into total polynomials is locally
                # integrable. The held integral is continuous at every cut.
                intervals.partition(m, x, i.function)
            except ValueError:
                return None
        coefficient = mapped.coeff(t)
        if (
            coefficient.has(x, *tokens.values())
            or coefficient.is_real is not True
            or coefficient.is_finite is not True
            or coefficient.has(m.Float)
        ):
            return None
        mapped -= coefficient * t
        derivative += coefficient * i.function
    if mapped != ordinary:
        return None
    if remainder.has(m.Piecewise) or derivative.has(m.Piecewise):
        try:
            _, cells, restrict = intervals.partition(m, x, -remainder, derivative)
            for _, _, t in cells:
                expected = intervals.polynomial(m, restrict(-remainder, t), x)
                observed = intervals.polynomial(m, restrict(derivative, t), x)
                if expected != observed:
                    from just.fuzzing import _fuzz_algebra_checks as alg

                    return bad(
                        "interval-derivative",
                        cell=str(t),
                        expected=str(expected),
                        returned=str(observed),
                        difference=str(alg.add(expected, alg.scale(observed, -1))),
                    )
            return {**good(), "method": "exhaustive-rational-held-primitive"}
        except ValueError:
            return None
    row = check_simplify(-remainder, derivative)
    if row["kind"] == "refuted":
        row["obligation"] = "ode-residual-with-held-primitive"
    return row if row["kind"] != "unknown" else None


def imaginary_erf(m, candidate):
    """erf(I*z) = I*erfi(z), an entire identity, not a branch rewrite."""
    rules = {}
    for head in candidate.atoms(m.erf):
        z = head.args[0].as_coefficient(m.I)
        if z is not None and z.is_real is not False:
            rules[head] = m.I * m.erfi(z)
    return candidate.xreplace(rules) if rules else candidate


def symbolic_root(m, eq, x, root):
    """Certify direct zeros even when exact nonzero parameters are present.

    Check the original tree before substitution can erase an undefined factor.
    This deliberately covers only globally finite real atoms and total heads.
    """
    if not isinstance(root, m.Expr) or root.is_Rational is not True:
        return None
    if any(
        getattr(root, f"is_{name}", None) is not value
        for name, value in x._assumptions_orig.items()
    ):
        return None
    fuel = 128

    def visit(e, depth):
        nonlocal fuel
        fuel -= 1
        if fuel < 0 or depth > 24:
            raise ValueError
        if e == x:
            return root
        if (
            e.is_Rational
            or isinstance(e, m.Symbol)
            and e.is_finite is True
            and e.is_real is True
        ):
            return e
        if e.func == m.Pow and e.exp.is_Integer and 0 <= e.exp <= 64:
            return visit(e.base, depth + 1) ** e.exp
        if e.func in (m.Add, m.Mul, m.Abs):
            return e.func(*(visit(a, depth + 1) for a in e.args))
        raise ValueError

    try:
        evaluated = visit(eq, 0)
    except ValueError:
        return None
    if evaluated == 0:
        return good()
    return real_points(m, evaluated, m.S.Zero, "solution-residual", root=root)


def complete_rational_roots(m, eq, x, roots):
    """Prove a full rational decomposition, not just membership of candidates."""
    from just.fuzzing import _fuzz_algebra_checks as alg
    from just.fuzzing._fuzz_extended_checks import rational

    if not roots or len(roots) > 64 or len(set(roots)) != len(roots):
        return False
    try:
        values = [rational(r) for r in roots]
        if len(set(values)) != len(values):
            return False
        p, q, excluded = alg.expression(m, eq, x)
        if (
            p == alg.ZERO
            or len(q) != 1
            or not q[0]
            or any(len(f) != 1 or not f[0] for f in excluded)
        ):
            return False
        for root in values:
            if len(p) == 1 or alg.evaluate(p, root):
                return False
            while len(p) > 1:
                quotient, remainder = alg.divide_linear(p, root)
                if remainder:
                    break
                p = quotient
        return len(p) == 1
    except (ValueError, TypeError):
        # (x-r)*c, with c strictly nonzero and total on the given domain.
        if len(roots) != 1 or eq.func != m.Mul:
            return False
        dependent = [f for f in eq.args if x in f.free_symbols]
        if len(dependent) != 1:
            return False
        for factor in eq.args:
            if factor == dependent[0]:
                continue
            atom = factor.args[0] if factor.func == m.Abs else factor
            if not (
                atom.is_Atom
                and atom.is_real is True
                and atom.is_finite is True
                and atom.is_zero is False
            ):
                return False
        return complete_rational_roots(m, dependent[0], x, roots)


def ode_family(m, eq, function, x, candidate, initial):
    """After an exact residual, certify the free constants in bounded ODE forms."""
    from sympy_bela.sympy.core.function import AppliedUndef

    from just.fuzzing import _fuzz_algebra_checks as alg
    from just.fuzzing._fuzz_extended_checks import rational

    derivatives = eq.atoms(m.Derivative)
    if len(derivatives) != 1:
        return False
    d = next(iter(derivatives))
    if d.expr != function or not all(v == x for v in d.variables):
        return False
    order = len(d.variables)
    marker = m.Dummy("derivative")
    remainder = eq.xreplace({d: marker}) - marker
    if remainder.has(marker, m.Derivative):
        return False
    constants = candidate.free_symbols - eq.free_symbols - {x}
    if initial:
        return (
            order == 1
            and not remainder.has(AppliedUndef)
            and not constants
            and len(initial) == 1
            and initial[0][0] == 0
        )
    if len(constants) != order or any(
        not isinstance(c, m.Symbol) or c._assumptions_orig for c in constants
    ):
        return False
    if order == 1 and remainder.has(AppliedUndef):
        # y'=p*y has the nowhere-zero basis exp(p*x).
        p = -remainder.coeff(function)
        return (
            (
                p.is_Rational
                or isinstance(p, m.Symbol)
                and p.is_finite is True
                and p.is_commutative is True
            )
            and remainder == -p * function
            and candidate == next(iter(constants)) * m.exp(p * x)
        )
    if remainder.has(AppliedUndef):
        return False
    if order == 1:
        c = next(iter(constants))
        return c in m.Add.make_args(candidate) and not (candidate - c).has(c)
    # Nullspace of d**n/dx**n: require a distinct nonzero rational multiple
    # of each monomial x**k, k=0..n-1, with an independent free coefficient.
    degrees = set()
    ordinary = candidate.xreplace(dict.fromkeys(constants, m.S.Zero))
    rebuilt = ordinary
    try:
        for c in constants:
            coef = candidate.coeff(c)
            if coef.free_symbols - {x}:
                return False
            poly, den, excluded = alg.expression(m, coef, x)
            if (
                len(den) != 1
                or not den[0]
                or excluded
                or sum(bool(v) for v in poly) != 1
                or not rational(coef.as_coeff_Mul()[0])
            ):
                return False
            degrees.add(len(poly) - 1)
            rebuilt += c * coef
    except ValueError:
        return False
    return degrees == set(range(order)) and rebuilt == candidate


def real_points(m, left, right, obligation, **extra):
    """Use exact substitutions and adaptive ball *separation*, never guess zero."""
    from just.fuzzing._checker_ops import certified_sign

    if left.has(m.Float) or right.has(m.Float):
        return None
    syms = sorted(left.free_symbols | right.free_symbols, key=m.default_sort_key)
    if len(syms) > 3:
        return None
    choices = []
    pool = [m.sympify(i) for i in (0, 1, -1, 2, -2, 4, -4)] + [m.S.Half, -m.S.Half]
    for s in syms:
        choices.append(
            [
                at
                for at in pool
                if all(
                    getattr(at, f"is_{name}", None) is value
                    for name, value in s._assumptions_orig.items()
                )
            ]
        )
    if any(not grid for grid in choices):
        return None
    # Exercise each variable across its valid sign ranges instead of taking
    # only a prefix of the Cartesian product (which freezes early variables).
    diagonal = [
        tuple(grid[(i + j) % len(grid)] for j, grid in enumerate(choices))
        for i in range(max(map(len, choices), default=1))
    ]
    samples = dict.fromkeys((*diagonal, *islice(product(*choices), 18)))
    for coordinates in samples:
        env = dict(zip(syms, coordinates, strict=True))

        # Held substitution avoids the simplifier erasing an undefined term.
        # Subs of an ordinary tree is insufficient for that purpose.
        def at_point(e, fuel, depth=0, env=env):
            fuel[0] -= 1
            if fuel[0] < 0 or depth > 32:
                raise ValueError
            if e.is_Atom:
                if e in env:
                    return env[e]
                if e in (m.pi, m.E) or e.is_Rational:
                    return e
                raise ValueError
            if e.func in (m.Add, m.Mul, m.Pow, m.exp, m.log, m.Abs, m.sin, m.cos):
                args = [at_point(a, fuel, depth + 1) for a in e.args]
                if e.func == m.log and (
                    len(args) != 1 or args[0].is_positive is not True
                ):
                    raise ValueError
                if e.func == m.Pow and not (
                    args[0].is_positive is True
                    or args[1].is_Integer
                    and (args[1] >= 0 or args[0].is_nonzero is True)
                ):
                    raise ValueError
                v = e.func(*args)
                if v.is_real is True and v.is_finite is True:
                    return v
            raise ValueError

        try:
            a, b = at_point(left, [160]), at_point(right, [160])
        except ValueError:
            continue
        if a == b:
            continue
        delta = m.Add(a, m.Mul(-1, b, evaluate=False), evaluate=False)
        certificate = certified_sign(delta, oriented=False, max_bits=1024)
        if certificate["sign"] == "zero-excluded":
            return bad(
                obligation,
                substitution=env,
                expected=a,
                returned=b,
                certificate=certificate,
                **extra,
            )
    return None
