"""Findings of the third differential fuzz campaign (seeds 301-303), with
neighbouring cases: bela gives SymPy's result or raises SymPy's exception
(compared by name). SymPy's outcomes are stored references; bela always
runs live. The symbols carry the fuzzer's assumptions.

Each case is ``(setup, call)``: ``E = eval(setup)``, then ``eval(call)``
with ``E`` bound, as the fuzzer runs them (an error in either counts)."""

import importlib
import json
import subprocess
import sys

import pytest
import sympy_bela.sympy as sympy_bela
from core_adoption_expectations import adopted_expected, load_adoptions
from module_namespace import public

SINC_ADOPTIONS = load_adoptions("sinc_fuzz_adoptions.json")
from verified_sympy_bugs import replaced

SYMBOLS = {
    "x": {},
    "y": {},
    "z": {},
    "p": {"positive": True},
    "n": {"negative": True},
    "r": {"real": True},
    "k": {"integer": True},
    "m": {"integer": True, "nonnegative": True},
    "q": {"rational": True},
    "w": {"nonzero": True},
    "e": {"even": True},
    "o": {"odd": True},
    "c": {"complex": True, "finite": True},
    "A": {"commutative": False},
    "B": {"commutative": False},
}

SUBMODULES = ["holonomic", "physics.quantum", "integrals.manualintegrate"]

CASES = [
    # expr_to_holonomic folds an Add's or Mul's arguments in SymPy's
    # order (holonomic addition's annihilator depends on it).
    ("expr_to_holonomic(sin(-x) + 2*x, x)", "str(E)"),
    ("expr_to_holonomic(-log(x) - x, x)", "str(E.integrate(x))"),
    ("expr_to_holonomic(-log(x) - x, x)", "str(E)"),
    ("expr_to_holonomic(2*(erf(x) + x), x)", "str(E.diff())"),
    ("expr_to_holonomic(2*(erf(x) + x), x)", "str(E)"),
    ("expr_to_holonomic(x + exp(2*x) + x, x)", "str(E.to_sequence())"),
    ("expr_to_holonomic(2*x + exp(2*x), x)", "str(E)"),
    ("expr_to_holonomic(3*(log(1 + x) + x), x)", "str(E.diff())"),
    ("expr_to_holonomic(cos(x) + 3*x**2 - sin(x), x)", "str(E)"),
    ("expr_to_holonomic(x*sin(x)*exp(x), x)", "str(E)"),
    # Poly.eval converts construct_domain's element into the unified
    # domain, not the expression (log(3/4) is -2*log(2) + log(3)).
    ("Poly(1, x)", "E.subs(x, log(Rational(3, 4)))"),
    ("Poly(x + 1, x)", "E.subs(x, log(Rational(3, 4)))"),
    ("Poly(x**2 + y, x, y)", "E.eval(x, log(Rational(3, 4)))"),
    ("Poly(x**2 + 2, x)", "E.eval(log(Rational(9, 2)))"),
    ("Poly(x - 1, x)", "E.eval(sqrt(2) + log(6))"),
    # Only an Expr has _eval_expand_complex: an ExprCondPair or
    # Boolean is rebuilt from its expanded arguments.
    (
        "log(0)**(Piecewise((1, w), (2, True))/(1 + I))",
        "E.as_real_imag()",
    ),
    ("Piecewise((1, w), (2, True))", "E.expand(complex=True)"),
    ("Piecewise((1, x > 0), (2, True))", "E.expand(complex=True)"),
    ("Piecewise((x, Eq(x, 1)), (2, True))", "E.expand(complex=True)"),
    ("Piecewise((x, y), (2, True))", "E.expand(complex=True)"),
    ("x*Piecewise((x, x > 0), (2, True))", "E.expand(complex=True)"),
    ("zoo**(-I*Piecewise((1, w), (2, True))/2)", "E.conjugate()"),
    # Mul.flatten takes an Order factor's expression before an
    # AccumBounds factor becomes the coefficient.
    ("Ci(log(x)**2) + 1", "limit(E, x, 0, '+')"),
    ("Ci(x) + 1", "limit(E, x, oo)"),
    ("Ci(1/x) + y", "limit(E, x, 0)"),
    ("Mul(O(x), AccumBounds(-oo, oo))", "E"),
    ("Mul(AccumBounds(-1, 1), 1/x, O(x**2))", "E"),
    ("Mul(1/x, x + O(x**2), AccumBounds(-oo, oo))", "E.expand()"),
    # AccumBounds has no _eval_derivative: Derivative.__new__ leaves
    # Derivative(AB, x) unevaluated (the chain rule then meets fdiff).
    ("acoth(p*cos(-oo))", "diff(E, p)"),
    ("AccumBounds(-p, p)", "E.diff(p)"),
    ("AccumBounds(-p, p)", "E.diff(p, 2)"),
    ("x*AccumBounds(-p, p)", "E.diff(p)"),
    ("sin(AccumBounds(-p, p))", "E.diff(p)"),
    ("x**2*AccumBounds(-1, 1)", "E.diff(x, 2)"),
    # _solve's NotImplementedError message formats str(f), which raises
    # first (a NaN comparison ordering nan*x).
    ("chebyshevt(x, exp_polar(nan)*x)", "solve(E, x)"),
    ("chebyshevt(x, x/exp_polar(nan))", "solve(E, x)"),
    ("chebyshevt(x, 2*x)", "solve(E, x)"),
    # Poly.__new__ (an xreplace rebuild) rejects duplicated generators.
    ("Poly(0, x, y)", "E.xreplace({y: x})"),
    ("Poly(x*y + 1, x, y)", "E.xreplace({y: x})"),
    ("Poly(x + y, x, y)", "E.xreplace({x: y**2})"),
    ("Poly(x + y, x, y, z)", "E.xreplace({z: y})"),
    # jordan_form's `M - val*M.eye(M.rows)` with an AccumBounds eigenvalue.
    ("Matrix(2, 2, [0, 2, 1, tan(-oo)])", "E.jordan_form()"),
    ("Matrix(2, 2, [AccumBounds(-1, 1), 1, 0, 2])", "E.jordan_form()"),
    ("Matrix(2, 2, [AccumBounds(-1, 1), 0, 0, AccumBounds(-1, 1)])", "E.jordan_form()"),
    # The pretty printer's `term.is_Number and term < 0` (nan refuses).
    ("sin(-oo) + nan", "pretty(E, use_unicode=False)"),
    ("Add(nan, x, evaluate=False)", "pretty(E)"),
    ("AccumBounds(-1, 2) + nan", "pretty(E)"),
    # sinc._eval_nseries expands sin(z)/z in its own argument z.
    ("Piecewise((sinc(I), x), (x, True))", "E.nseries(x, 0, 3)"),
    ("Piecewise((sinc(y), x), (x, True))", "E.nseries(x, 0, 3)"),
    ("sinc(y)", "E._eval_nseries(x, 3, None)"),
    ("sinc(2*I)", "E._eval_nseries(x, 3, None)"),
    ("sinc(1 + I)", "E._eval_nseries(x, 3, None)"),
    ("sinc(2*y)", "E._eval_nseries(x, 3, None)"),
    # meijerg._eval_as_leading_term is that of hyperexpand(self).
    ("uppergamma(x, x)", "E.nseries(x, 0, 3)"),
    ("uppergamma(x, x)", "series(E, x, 0, 6)"),
    ("meijerg(((), (1, 1)), ((0, 0, x), ()), x)", "E.as_leading_term(x)"),
    ("meijerg(((), (1,)), ((0,), ()), x)", "E.as_leading_term(x)"),
    ("meijerg(((1,), ()), ((0,), ()), x**2)", "E.as_leading_term(x)"),
    ("meijerg(((), (1,)), ((0,), ()), x)", "limit(E, x, 0)"),
    # _postprocess_state_mul returns Mul._from_args(result): the inner
    # product stays where the bra and ket were.
    ("(Operator('A')*Bra('psi'))*Ket('phi')", "srepr(E)"),
    ("Operator('A')*(Bra('psi')*Ket('phi'))", "srepr(E)"),
    (
        "(Operator('A')*Bra('psi'))*Ket('phi')",
        "E == Operator('A')*(Bra('psi')*Ket('phi'))",
    ),
    ("2*(Operator('A')*Bra('psi'))*Ket('phi')", "srepr(E)"),
    ("(Operator('A')*Bra('psi'))*Ket('phi')*2", "srepr(E)"),
    ("Operator('A')*Bra('psi')*Ket('phi')*Operator('B')", "srepr(E)"),
    ("Operator('A')*Bra('psi')*Ket('phi')", "srepr(Dagger(E))"),
    ("Operator('A')*Bra('psi')*Ket('phi')", "srepr(qapply(E))"),
    # The trace is Python's sum, from the int 0: Add(0, -0.0) is 0.0.
    ("Matrix(1, 1, [Float('-0.0', 30)])", "E.trace()"),
    ("Matrix(2, 2, [Float('-0.0', 30), 0, 0, Float('-0.0', 30)])", "E.trace()"),
    ("Matrix(2, 2, [Float('-0.0'), 1, 2, x])", "E.trace()"),
    # The trig inverters build `n*pi + atan(g)` with Python's `+`: the
    # AccumBounds of atan(zoo) absorbs the real term (then as_dummy's
    # plain _0 makes the bounds nonreal).
    ("zoo - tan(x)", "solveset(E, x)"),
    ("zoo - tan(x)", "solveset(E, x, S.Reals)"),
    ("tan(r) - zoo", "solveset(E, r)"),
    ("cot(x) - zoo", "solveset(E, x)"),
    ("sin(x) - oo", "solveset(E, x)"),
    ("cos(x) - zoo", "solveset(E, x)"),
    ("sin(x) - 2", "solveset(E, x)"),
    # Expr.as_terms catches only TypeError and ValueError from
    # complex(factor): evalf's PrecisionExhausted reaches the printer.
    ("ceiling(k - rf(Rational(1, 2), 100))", "str(E)"),
    ("ceiling(-rf(Rational(1, 2), 100), evaluate=False)", "str(E)"),
    ("ceiling(-rf(Rational(1, 2), 100), evaluate=False) + y", "srepr(E)"),
    ("ceiling(-rf(Rational(1, 2), 100), evaluate=False) + y", "latex(E)"),
    ("ceiling(-rf(Rational(1, 2), 100), evaluate=False) + 1", "E.as_terms()"),
    # simplify_univariate's Piecewise((0, c)) folds a condition that
    # holds a Piecewise (ExprCondPair.__new__).
    ("And(Ge(0, Piecewise((I, y), (0, True))), y)", "simplify(E)"),
    ("And(Ge(0, Piecewise((I, x > 0), (0, True))), x < 1)", "simplify(E)"),
    ("And(Ge(x, Piecewise((1, x > 1), (0, True))), x < 3)", "simplify(E)"),
    ("Or(Ge(x, Piecewise((1, x > 1), (0, True))), x > 5)", "simplify(E)"),
    # manual_diff's `isinstance(f.args[0], Number)` excludes zoo (an
    # AtomicExpr): `(zoo*k).diff(x)` is 0, not zoo times 0.
    (
        "log(((Float('-2.5', 5)*o*x)/log(Integer(1))) + ((Integer(1)/k)*x**2))",
        "integrate(E, x)",
    ),
    ("zoo*k + x", "manual_diff(E, x)"),
    ("zoo*x", "manual_diff(E, x)"),
    ("oo*x", "manual_diff(E, x)"),
    ("nan*x + x**2", "manual_diff(E, x)"),
    # The meijerint table's condition is `cond.subs(subs)` with the lifted
    # Wild values, then unpolarified: Ei keeps its lifted argument.
    ("Abs(x - 1)**Ei(k)", "integrate(E, x)"),
    ("Abs(x - p)**Ei(k)", "integrate(E, x)"),
    ("Abs(x - 1)**(-Ei(k))", "integrate(E, x)"),
    ("Abs(2*x - 1)**cos(y)", "integrate(E, x)"),
    ("Heaviside(x - y)*(x - y)**Ei(k)", "integrate(E, x)"),
    ("Heaviside(p - x)*(p - x)**y", "integrate(E, x)"),
    # Add.flatten inserts the coefficient before the sorted terms, one of
    # which may have evaluated to a number (-1*x**0.0 is -1).
    ("-((2 - x) + x**Float('-0.0'))", "(E.func.__name__, E.args)"),
    ("Add(-x**Float('-0.0'), -y, -2)", "(E.func.__name__, E.args)"),
    ("-(x**Float('-0.0') + y + 2)*3", "(E.func.__name__, E.args)"),
    ("-((2 - x) + x**Float('-0.0')) + 1", "srepr(E)"),
    # The power of an outer product is None (its constructor
    # postprocessor's), and `Dagger(None)` is `Expr.__new__(Dagger, None)`.
    ("TensorProduct(Ket('phi'), Bra('phi'))**x", "Dagger(E)"),
    ("TensorProduct(Ket('phi'), Bra('phi'))**x", "srepr(Dagger(E))"),
    ("Basic(None)", "(E.args, E == Basic(None), str(E))"),
    # collect_abs makes `Mul._from_args((1/2, -1, ...))`, whose sum keeps
    # the numbers apart (`as_coeff_Mul` takes `args[0]`) and counts more
    # operations: simplify keeps the pivot undecided, so the eigenspace is
    # empty.
    ("Matrix([[sign(x), 1], [x, x]])", "E.eigenvects()"),
    ("x**2/(2*Abs(x**2)) - x**2*Abs(x)/(2*Abs(x**3))", "simplify(E)"),
    (
        "Mul._from_args([Rational(1, 2), Integer(-1), x])",
        "[a.args for a in (E + y).args]",
    ),
    (
        "Mul._from_args([Rational(1, 2), Integer(-1), x]) + y",
        "count_ops(E, visual=True)",
    ),
    # evalf_trig and evalf_atan unpack their argument's evalf: a
    # ComplexInfinity there is SymPy's TypeError.
    (
        "sin(((sin(Integer(2))/k)/besseli((Integer(5) + y), fresnels(Integer(1)))))",
        "solve(E, x)",
    ),
    ("sin(2/k/besseli(5, fresnels(1)))", "solve(E, x)"),
]


def namespace(M):
    ns = public(M)
    for path in SUBMODULES:
        ns.update(public(importlib.import_module(M.__name__ + "." + path)))
    ns.update({n: M.Symbol(n, **a) for n, a in SYMBOLS.items()})
    return ns


# Both engines inherit manualintegrate's recursion cache: a failed first
# attempt leaves a key behind and the next attempt returns an Integral.
# This exact pre-existing case must run fresh in BOTH engines, not compare
# a warmed/cached reference with a cold native process (or vice versa).
STATEFUL_CASE = (
    "log(((Float('-2.5', 5)*o*x)/log(Integer(1))) + ((Integer(1)/k)*x**2))",
    "integrate(E, x)",
)


def fresh_run(M, setup, call):
    program = """
import importlib, json, sys
module_name, setup, call, symbols = json.loads(sys.argv[1])
M = importlib.import_module(module_name)
ns = {name: getattr(M, name) for name in dir(M) if not name.startswith('_')}
ns.update({name: M.Symbol(name, **facts) for name, facts in symbols.items()})
try:
    ns['E'] = eval(setup, ns)
    value = eval(call, ns)
    outcome = value if isinstance(value, str) else M.srepr(value)
except Exception as error:
    outcome = 'ERR ' + type(error).__name__
print(json.dumps(outcome))
"""
    result = subprocess.run(
        [sys.executable, "-c", program, json.dumps([M.__name__, setup, call, SYMBOLS])],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return json.loads(result.stdout)


def run(M, setup, call):
    if (setup, call) == STATEFUL_CASE:
        return fresh_run(M, setup, call)
    ns = namespace(M)
    try:
        ns["E"] = eval(setup, ns)
        v = eval(call, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, str):
        return v
    # Dummy indices differ between the libraries: print those.
    if isinstance(v, M.Basic) and v.atoms(M.Dummy):
        return str(v)
    return M.srepr(v)


# PR #30229: pretty printing must not compare NaN numerically. Exact
# master outputs replace only these reviewed 1.14 exceptions, not the
# reference cache or other formatting expectations.
PRETTY_NAN_ADOPTIONS = {
    ("sin(-oo) + nan", "pretty(E, use_unicode=False)"): "<-1, 1> + nan",
    ("Add(nan, x, evaluate=False)", "pretty(E)"): "x + nan",
    ("AccumBounds(-1, 2) + nan", "pretty(E)"): "<-1, 2> + nan",
}


# uppergamma(x, x) is singular at 0 (like -log(x)), so it has no Taylor series
# there. SymPy finds the infinite constant term but goes on to a coefficient
# whose limit it has not implemented; bela stops at the singular point.
SINGULAR_TAYLOR_POINTS = {
    ("uppergamma(x, x)", "E.nseries(x, 0, 3)"),
    ("uppergamma(x, x)", "series(E, x, 0, 6)"),
}


@pytest.mark.parametrize("setup,call", CASES)
def test_same_as_sympy(setup, call, stored_sympy_reference):
    key = f"{setup} ;; {call}"

    def reference():
        import sympy

        return run(sympy, setup, call)

    expected = stored_sympy_reference(
        "outcome of eval(call) with E = eval(setup): srepr, str with dummy names,"
        " or exception class",
        {
            "setup": setup,
            "call": call,
            "symbols": SYMBOLS,
            "fresh_process": (setup, call) == STATEFUL_CASE,
        },
        reference,
    )
    if (setup, call) in PRETTY_NAN_ADOPTIONS:
        assert expected == "ERR TypeError"
        expected = PRETTY_NAN_ADOPTIONS[(setup, call)]
    if "rf(Rational(1, 2), 100)" in setup and expected == "ERR PrecisionExhausted":
        # SymPy can't tell this fraction from the integer below it, and so
        # can't print it. The fraction or its ceiling is the right output.
        rising = sympy_bela.rf(sympy_bela.Rational(1, 2), 100)
        shown = run(sympy_bela, setup, call)
        assert str(rising.p) in shown or str(rising.p // rising.q) in shown
        return
    if (setup, call) == STATEFUL_CASE:
        assert expected == "ERR TypeError"
        # zoo + x**2/k has no value, and neither has its logarithm.
        expected = "nan"
    if (setup, call) in SINGULAR_TAYLOR_POINTS:
        assert expected == "ERR NotImplementedError"
        expected = "ERR PoleError"
    expected = adopted_expected(SINC_ADOPTIONS, key, expected)
    if (setup, call) == ("sinc(2*y)", "E._eval_nseries(x, 3, None)"):
        # The old sin(2*y)/(2*y) spelling is undefined at y=0.
        assert (
            expected
            == "Mul(Rational(1, 2), Pow(Symbol('y'), Integer(-1)), sin(Mul(Integer(2), Symbol('y'))))"
        )
        expected = "sinc(Mul(Integer(2), Symbol('y')))"
    # #28361 follow-up: a nonfinite target has no finite complex preimage.
    # Preserve the original calls and certify their reviewed legacy outcomes.
    # Neither errors, poles, infinite points nor NaN are finite complex roots.
    nonfinite_legacy = {
        ("zoo - tan(x)", "solveset(E, x)"): "ERR ValueError",
        ("tan(r) - zoo", "solveset(E, r)"): "ERR ValueError",
        ("cot(x) - zoo", "solveset(E, x)"): "ImageSet(Lambda(_n, _n*pi), Integers)",
        (
            "sin(x) - oo",
            "solveset(E, x)",
        ): "Union(ImageSet(Lambda(_n, 2*_n*pi - oo*I), Integers), ImageSet(Lambda(_n, 2*_n*pi + pi + oo*I), Integers))",
        ("cos(x) - zoo", "solveset(E, x)"): "FiniteSet(nan)",
    }
    if (setup, call) in nonfinite_legacy:
        assert expected == nonfinite_legacy[setup, call]
        expected = "EmptySet"
    if (setup, call) == ("sin(AccumBounds(-p, p))", "E.diff(p)"):
        # Whether the bounds reach a peak depends on p: the sine stays.
        assert expected == "ERR TypeError"
        bounds = "AccumulationBounds(Mul(Integer(-1), Symbol('p', positive=True)), Symbol('p', positive=True))"
        assert run(sympy_bela, setup, call).startswith(
            f"Mul(cos({bounds}), Derivative("
        )
        return
    actual = run(sympy_bela, setup, call)
    # Verified SymPy bugs bela declines (docs/known-differences.md).
    expected = replaced(("test_fuzz_campaign3_findings", setup, call), expected, actual)
    assert actual == expected
