"""Whether an antiderivative is as good as a reference one of another form.

`integrate` may answer in another form than the reference. `assert_as_good`
accepts that only for an answer that

- differentiates to the integrand at real and complex points, for parameters
  of both signs,
- is real wherever on the real line the integrand and the reference are, and
- is right at every parameter value for which the reference has a case.
"""

import cmath

from sympy_bela import owens_t, sympy

REAL = ["3/11", "17/11", "41/7", "-5/13", "-19/11", "-51/7"]
COMPLEX = [("5/13", "4/13"), ("-7/11", "9/11"), ("4/3", "-7/9")]


def _points(x):
    real = [sympy.Rational(p) for p in REAL]
    if x.is_positive:
        return [p for p in real if p > 0], []
    if x.is_real:
        return real, []
    return real, [sympy.Rational(a) + sympy.I * sympy.Rational(b) for a, b in COMPLEX]


def _parameters(symbols, positive):
    values = {}
    for i, s in enumerate(sorted(symbols, key=str)):
        sign = 1 if positive or s.is_positive else -1
        values[s] = (
            sympy.Integer(sign * (2 + i))
            if s.is_integer
            else sympy.Rational(sign * (9 + 4 * i), 7)
        )
    return values


def _value(e, x, point):
    """The value as a complex number, or None where it has none."""
    try:
        value = complex(sympy.N(e.subs(x, point), 15))
    except (TypeError, ValueError, ZeroDivisionError):
        return None
    return value if cmath.isfinite(value) and abs(value) < 1e100 else None


def _close(a, b):
    return abs(a - b) <= 1e-8 * max(1, abs(a))


def is_antiderivative(f, x, answer):
    if answer.has(sympy.Integral, sympy.nan, sympy.zoo, sympy.oo):
        return False
    slope = answer.diff(x)
    if sympy.expand(slope - f) == 0:
        return True
    symbols = (f.free_symbols | answer.free_symbols) - {x}
    confirmed = 0
    real, others = _points(x)
    for positive in (True, False) if symbols else (True,):
        values = _parameters(symbols, positive)
        g, h = f.subs(values), slope.subs(values)
        for point in real + others:
            wanted, got = _value(g, x, point), _value(h, x, point)
            if wanted is None or got is None:
                continue
            if not _close(wanted, got):
                return False
            confirmed += 1
    return confirmed >= 3


def _times_not_real(f, x, answer, reference):
    """How many real points have a real integrand and a real value of the
    reference but not of the answer, less those the other way round, for the
    parameters where that is most."""
    symbols = (f.free_symbols | answer.free_symbols | reference.free_symbols) - {x}
    worst = 0
    for positive in (True, False) if symbols else (True,):
        count = 0
        values = _parameters(symbols, positive)
        for point in _points(x)[0]:
            got = [_value(e.subs(values), x, point) for e in (f, answer, reference)]
            if None in got:
                continue
            real = [abs(z.imag) <= 1e-9 * max(1, abs(z)) for z in got]
            if real[0]:
                count += real[2] - real[1]
        worst = max(worst, count)
    return worst


def _parameter_cases(x, reference):
    cases = []
    for condition in reference.atoms(sympy.Eq, sympy.Ne):
        if condition.has(x):
            continue
        for s in sorted(condition.free_symbols, key=str):
            solutions = sympy.solve(condition.lhs - condition.rhs, s)
            if solutions:
                cases += [(s, v) for v in solutions if (s, v) not in cases]
                break
    return cases


def assert_as_good(f, x, answer, reference):
    if answer == reference:
        return
    assert not answer.has(sympy.Integral) or reference.has(sympy.Integral), answer
    assert is_antiderivative(f, x, answer), f"not an antiderivative of {f}: {answer}"
    if reference.has(sympy.Integral):
        return
    assert _times_not_real(f, x, answer, reference) <= 0, f"not real: {answer}"
    for symbol, value in _parameter_cases(x, reference):
        at = f.subs(symbol, value)
        if is_antiderivative(at, x, reference.subs(symbol, value)):
            assert is_antiderivative(at, x, answer.subs(symbol, value)), (
                f"no case for {symbol} = {value}: {answer}"
            )


def without_claims(text):
    """The `srepr` of an answer with an ``Integral`` for each
    ``NonElementaryIntegral``. `integrate` proves more of them than SymPy does."""
    return text.replace("NonElementaryIntegral(", "Integral(")


def _expression(outcome):
    """The answer in an outcome: an expression, its `str` or `srepr`, or one of
    these after "ok". None for an error and for an integral left as it is."""
    if isinstance(outcome, (tuple, list)):
        if outcome[0] != "ok":
            return None
        outcome = outcome[1]
    if isinstance(outcome, str):
        if outcome.startswith("ERR") or outcome in ("None", "UNEVALUATED"):
            return None
        outcome = sympy.sympify(
            without_claims(outcome).replace("dummy_index=N", "dummy_index=1"),
            locals={"TupleArg": sympy.Tuple, "owens_t": owens_t},
        )
    return None if isinstance(outcome, sympy.Integral) else outcome


def assert_correct(f, x, outcome):
    """`outcome` is an antiderivative, also for each parameter that can be
    zero where it is."""
    answer = _expression(outcome)
    assert answer is not None and not answer.has(sympy.Integral), outcome
    assert is_antiderivative(f, x, answer), f"not an antiderivative of {f}: {answer}"
    for symbol in f.free_symbols - {x}:
        if symbol.is_zero is False:
            continue
        at = f.subs(symbol, 0)
        if at != 0 and not at.has(sympy.zoo, sympy.nan, sympy.oo):
            assert is_antiderivative(at, x, answer.subs(symbol, 0)), (
                f"no case for {symbol} = 0: {answer}"
            )


def with_exact_numbers(e):
    """`e` with the shortest fraction for each Float, so that large arguments
    keep their value and rounding cannot hide or cause a difference."""
    return e.replace(
        lambda t: t.is_Float,
        lambda t: sympy.Rational(str(t)) if t._prec < 53 else sympy.Rational(t),
    )


def assert_rounds_exact(f, x, answer):
    """`answer` has the numbers of the exact integral of `f`, rounded: for
    numbers so large that no value of either can be computed."""
    exact_f = with_exact_numbers(f)
    exact = sympy.integrate(exact_f, x)
    assert not exact.has(sympy.Integral)
    assert sympy.simplify(sympy.expand(exact.diff(x) - exact_f)) == 0

    def is_huge(t):
        # `exp(-2**64)` as a decimal: its fraction would fill the memory.
        return t.is_Float and abs(t._mpf_[2]) > 10**4

    def rounding(e):
        huge = {t: sympy.Dummy() for t in e.atoms(sympy.Float) if is_huge(t)}
        e = with_exact_numbers(e.xreplace(huge))
        e = e.xreplace({name: t for t, name in huge.items()})
        # The large constants added to `x`, and those the terms are multiplied by.
        e = sympy.expand(e).replace(
            lambda t: t.is_Rational and abs(t) > 2**60, lambda t: sympy.Float(t, 14)
        )
        powers = {t: t.evalf(20) for t in e.atoms(sympy.exp) if t.args[0].is_number}
        return sympy.expand(e.xreplace(powers))

    rounded, exact = rounding(answer), rounding(exact)
    rounded, exact = (e.as_coefficients_dict() for e in (rounded, exact))
    assert len(rounded) == len(exact)
    for term, number in exact.items():
        assert term in rounded, term
        assert abs(sympy.N(rounded[term] / number - 1, 20)) < 1e-13


def _is_error(outcome):
    if isinstance(outcome, (tuple, list)):
        return outcome[0] != "ok"
    return isinstance(outcome, str) and outcome.startswith("ERR")


def _is_open(outcome):
    if isinstance(outcome, (tuple, list)):
        outcome = outcome[1] if outcome[0] == "ok" else ""
    return str(outcome).startswith("Integral(")


def assert_same_or_as_good(f, x, outcome, expected):
    """`outcome` is the expected one, or a correct answer that is as good; an
    integral left as it is, where the expected one is an error, is better."""
    if outcome == expected or _is_open(outcome) and _is_error(expected):
        return
    reference = _expression(expected)
    if reference is None:
        assert_correct(f, x, outcome)
    else:
        answer = _expression(outcome)
        assert answer is not None, (outcome, expected)
        assert_as_good(f, x, answer, reference)


def plain_integral(source, names):
    """The integrand and variable if `source` is `integrate(f, x)` without
    limits or options, else None. `names` has its names."""
    if not source.startswith("integrate("):
        return None
    asked = []

    def integrate(*args, **options):
        asked.append((args, options))

    try:
        eval(source, {**names, "integrate": integrate})
    except Exception:  # noqa: BLE001 - the integrand is what is tested
        return None
    ((args, options),) = asked
    plain = not options and len(args) == 2 and isinstance(args[1], sympy.Symbol)
    return args if plain else None
