"""Independent bounded obligations for exact simplifiers and polynomial methods."""

from fractions import Fraction as Q
from math import gcd, lcm

from just.fuzzing import _fuzz_algebra_checks as alg
from just.fuzzing._fuzz_extended_checks import bad, eliminate, good, rational, unknown
from just.fuzzing._fuzz_recovery import real_points

OPS = frozenset(
    {"nsimplify", "Poly.gcd", "Poly.resultant", "logcombine", "expand_log", "powsimp"}
)


def _poly(m, p, x):
    if not isinstance(p, m.Poly) or p.gens != (x,) or p.domain not in (m.ZZ, m.QQ):
        raise ValueError("not a univariate ZZ or QQ Poly")
    coefficients = p.all_coeffs()
    if len(coefficients) > 17:
        raise ValueError("degree budget")
    return alg.trim([rational(c) for c in reversed(coefficients)])


def _content(a):
    return Q(gcd(*(c.numerator for c in a)), lcm(*(c.denominator for c in a)))


def poly_check(m, op, inp, rest, kw, got):
    if len(rest) != 1 or kw or not isinstance(inp, m.Poly) or len(inp.gens) != 1:
        return unknown("need two univariate Poly operands and default options")
    x = inp.gens[0]
    other = rest[0]
    a, b = _poly(m, inp, x), _poly(m, other, x)
    if op == "Poly.gcd":
        aa, bb = a, b
        while bb != alg.ZERO:
            aa, bb = bb, alg.divmod_poly(aa, bb)[1]
        if aa != alg.ZERO:
            content = Q(1)
            if inp.domain == other.domain == m.ZZ:
                content = Q(gcd(int(_content(a)), int(_content(b)))) / _content(aa)
                if aa[-1] < 0:
                    content = -content
            else:
                content /= aa[-1]
            aa = alg.scale(aa, content)
        actual = _poly(m, got, x)
        expected_domain = m.ZZ if inp.domain == other.domain == m.ZZ else m.QQ
        if got.domain != expected_domain:
            return bad("poly-gcd-domain", expected=expected_domain, returned=got.domain)
        return good() if aa == actual else bad("poly-gcd", expected=aa, returned=actual)
    if a == alg.ZERO or b == alg.ZERO:
        expected = Q(0)
    else:
        n, k = len(a) - 1, len(b) - 1
        if n + k > 16:
            return unknown("Sylvester matrix order budget")
        rows = []
        for p, copies in ((a, k), (b, n)):
            for offset in range(copies):
                rows.append(
                    [Q(0)] * offset + list(reversed(p)) + [Q(0)] * (copies - offset - 1)
                )
        expected = eliminate(rows)[1]
    actual = rational(got)
    return (
        good()
        if actual == expected
        else bad("poly-resultant", expected=expected, returned=actual)
    )


def _formal_log(m, e, fuel, log_argument=False):
    """Formal coefficients of logs of positive atoms, with a constant term.

    No conclusion of inequality is drawn from different normal forms.
    """
    fuel[0] -= 1
    if fuel[0] < 0:
        raise ValueError
    if log_argument and e == 1 or not log_argument and e == 0:
        return {}
    if e.func == (m.Mul if log_argument else m.Add):
        # Re log: positivity of the product alone would not suffice.
        if log_argument and any(a.is_positive is not True for a in e.args):
            raise ValueError
        out = {}
        for arg in e.args:
            for atom, c in _formal_log(m, arg, fuel, log_argument).items():
                out[atom] = out.get(atom, Q(0)) + c
        return {atom: c for atom, c in out.items() if c}
    if log_argument and e.func == m.Pow and e.base.is_positive is True:
        k = rational(e.exp)
        return {
            a: c * k for a, c in _formal_log(m, e.base, fuel, True).items() if c * k
        }
    if log_argument and e.is_Atom and e.is_positive is True and e.is_finite is True:
        return {e: Q(1)}
    if not log_argument and e.func == m.log and len(e.args) == 1:
        return _formal_log(m, e.args[0], fuel, True)
    if not log_argument and e.func == m.Mul:
        c, term = e.as_coeff_Mul()
        c = rational(c)
        return {a: k * c for a, k in _formal_log(m, term, fuel).items() if k * c}
    if not log_argument and e.is_Rational:
        return {None: rational(e)}
    raise ValueError


def _formal_powers(m, e):
    """Products of powers of finite positive symbols, with a rational scale."""
    scale, factors = e.as_coeff_Mul()
    scale = rational(scale)
    out = {}
    fuel = 96

    def visit(base, exponent):
        nonlocal fuel
        fuel -= 1
        if fuel < 0 or exponent.is_real is not True or exponent.is_finite is not True:
            raise ValueError
        if base.func == m.Mul and all(a.is_positive is True for a in base.args):
            for a in base.args:
                visit(a, exponent)
        elif base.func == m.Pow and base.base.is_positive is True:
            visit(base.base, exponent * base.exp)
        elif (
            isinstance(base, m.Symbol)
            and base.is_positive is True
            and base.is_finite is True
        ):
            out[base] = out.get(base, m.S.Zero) + exponent
        else:
            raise ValueError

    for factor in m.Mul.make_args(factors):
        if factor != 1:
            visit(factor, m.S.One)
    return scale, {a: b for a, b in out.items() if b != 0}


def definite(m, inp, limit, kw, got):
    """Integrate a bounded rational polynomial by a coefficient fold, not a CAS."""
    if any(k not in {"risch", "manual", "meijerg", "heurisch"} for k in kw):
        return unknown("unsupported definite-integral options")
    x, a, b = limit
    if (
        not isinstance(x, m.Symbol)
        or inp.free_symbols - {x}
        or not isinstance(got, m.Expr)
    ):
        return unknown("not a closed univariate polynomial integral")
    a, b = rational(a), rational(b)
    p, q, excluded = alg.expression(m, inp, x)
    if len(q) != 1 or not q[0] or any(len(d) != 1 or not d[0] for d in excluded):
        return unknown("possible poles on definite integration interval")
    if max(len(p), a.numerator.bit_length(), b.numerator.bit_length()) > 64:
        return unknown("definite integration arithmetic budget")
    expected = sum((c * (b**k - a**k) / k for k, c in enumerate(p, 1)), Q(0)) / q[0]
    from just.fuzzing._fuzz_extended_checks import as_expr, scalar

    return scalar(m, as_expr(m, expected), got, "definite-integral", limits=(a, b))


def check(m, op, inp, rest, kw, got):
    if op.startswith("Poly."):
        return poly_check(m, op, inp, rest, kw, got)
    if not isinstance(got, m.Expr):
        return unknown("not a scalar candidate")
    inp = m.sympify(inp)
    if not isinstance(inp, m.Expr):
        return unknown("not a scalar input")
    if op == "nsimplify":
        if (
            kw.get("rational") is not True
            or rest
            or set(kw) - {"rational", "rational_conversion"}
        ):
            if inp == got and not inp.has(m.Float) and inp.is_finite is True:
                return good()
            return unknown("approximation policy not a value-identity obligation")
        conversion = kw.get("rational_conversion", "base10")
        if conversion not in ("base10", "exact"):
            return unknown("unknown rational conversion")
        replacements = {}
        for atom in inp.atoms(m.Float):
            if conversion == "base10":
                ratio = Q(str(atom))
            else:
                sign, mantissa, exponent, bits = atom._mpf_
                if abs(exponent) > 4096 or bits > 4096:
                    return unknown("float conversion budget")
                ratio = (-1 if sign else 1) * Q(mantissa) * Q(2) ** exponent
            replacements[atom] = m.Rational(ratio.numerator, ratio.denominator)
        from just.fuzzing._checker_ops import check_simplify

        from just.fuzzing._fuzz_recovery import require_exact

        expected = inp.xreplace(replacements)
        try:
            if _formal_log(m, expected, [128]) == _formal_log(m, got, [128]):
                return good()
        except ValueError:
            pass
        row = require_exact(check_simplify(expected, got))
        # Base10 is a rational-identification heuristic, not a promise to
        # preserve the displayed decimal exactly (e.g. 0.333... -> 1/3).
        if conversion == "base10" and replacements and row["kind"] == "refuted":
            return unknown(
                "base10 rational approximation may differ from the displayed decimal"
            )
        return row
    if kw.get("force") or rest:
        return unknown("forced branch rewrites or positional options")
    if op in ("logcombine", "expand_log"):
        try:
            if _formal_log(m, inp, [128]) == _formal_log(m, got, [128]):
                return good()
        except ValueError:
            pass
    if op == "powsimp":
        try:
            if _formal_powers(m, inp) == _formal_powers(m, got):
                return good()
        except ValueError:
            pass
    return real_points(m, inp, got, f"{op}-equivalence") or unknown(
        "no certified common real points"
    )
