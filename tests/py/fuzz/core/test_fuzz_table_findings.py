"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy_bela.sympy as sympy_bela
from _native_case_types import E
from stored_compare import assert_same_as_sympy, stored_outcome, tagged

from just.capi.gen_capi_native_tests import call

CALL = "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py"
OWNER_CALL = "repr(<path>(eval(src))) with symbols x, y, or the exception class"

CASES = [
    # Add.primitive reads terms[0] of the receiver's arguments (was a panic
    # for an atom).
    ("Add.primitive", [E("(2 + 2 * -1) * x + 1")], {}),
    ("Add.primitive", [E("x")], {}),
    ("Add.primitive", [E("x + 2*y")], {}),
    # Subs.evalf is self.doit().evalf(): the receiver's own doit (a panic
    # in C on another receiver); Subs.doit unpacks three arguments.
    (
        "Subs.evalf",
        [E("Subs(sin(x), Symbol('w', nonzero=True), 1) ** Rational(1, 3)"), 0],
        {},
    ),
    ("Subs.evalf", [E("Subs(sin(x), x, 1)"), 15], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        CALL,
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        lambda lib: call(lib, op, args, kwargs),
    )


@pytest.mark.parametrize(
    "value", ["E", "5", "Symbol('x')", "0", "1", "1.0", "'yes'", "None", "True"]
)
@pytest.mark.parametrize("cls", ["Symbol", "Dummy", "Wild"])
def test_commutativity_must_be_true_or_false(cls, value, stored_sympy_reference):
    # Symbol._sanitize: fuzzy_bool(commutative) is None for a value equal to
    # neither True nor False (bela took its truth value).
    def outcome(lib):
        v = eval(value, vars(lib))
        try:
            s = getattr(lib, cls)("A", commutative=v)
        except ValueError as e:
            return "ValueError", str(e)
        return s.is_commutative

    assert_same_as_sympy(
        stored_sympy_reference,
        "cls('A', commutative=eval(value)).is_commutative, or (ValueError, message)",
        {"cls": cls, "value": value},
        outcome,
    )


@pytest.mark.parametrize(
    "src",
    [
        "AlgebraicNumber(sqrt(0))",
        "AlgebraicNumber(sqrt(0)).to_algebraic_integer()",
        "AlgebraicNumber(sqrt(2), [0])",
        "AlgebraicNumber(sqrt(2), [3, 1])",
        "AlgebraicNumber.__new__(AlgebraicNumber, Symbol('x'))",
        "AlgebraicNumber(Symbol('x') + 1, [2, 1])",
        "AlgebraicNumber(Symbol('x'), [Rational(1, 2), 0])",
        # Not a rational function: the minimal polynomial has degree 2.
        "AlgebraicNumber(sqrt(Symbol('x')), [3, 2]).primitive_element()",
        "AlgebraicNumber(sqrt(2*Symbol('x'))).field_element([3, 2])",
        "AlgebraicNumber(sqrt(Symbol('p') - Rational(5, 6))).to_algebraic_integer()",
    ],
)
def test_algebraic_number_srepr_coeffs(src, stored_sympy_reference):
    # srepr prints coeffs(): rep.all_coeffs() is [0] for the zero rep, and a
    # symbolic root's minimal polynomial is _x - root (rep = coeffs at it).
    def run(lib):
        return lib.srepr(eval(src, vars(lib)))

    assert_same_as_sympy(stored_sympy_reference, "srepr(eval(src))", {"src": src}, run)


@pytest.mark.parametrize(
    "src",
    [
        # Mul.as_ordered_factors takes args_cnc() with split_1.
        "(-2*x).as_ordered_factors()",
        "(k*Float('-1.5')).as_ordered_factors()",
        "(-x).as_ordered_factors()",
        "(2*x).as_ordered_factors()",
        # sympify makes a tuple a Tuple.
        "factor_terms((2,))",
        "factor_terms((2*x + 2, 3))",
        "factor_terms([2*x + 2])",
        # NegativeInfinity.as_powers_dict: Python int exponents.
        "(-oo).as_powers_dict()",
        # Expr.taylor_term: diff(_x, n)'s count check.
        "Expr.taylor_term(exp(x)*x, -1, x)",
        "Expr.taylor_term(exp(x)*x, 3, x)",
    ],
)
def test_core_campaign_findings(src, stored_sympy_reference):
    assert_outcome(stored_sympy_reference, src)


def test_derivative_order_past_a_machine_word():
    # The loop over _eval_derivative stops once the derivative is constant,
    # whatever the order (was NotImplementedError past usize).
    for order in (5 * 10**19, 10**30):
        for src in ("x", "x**2", "3*x + 1"):
            got = sympy_bela.diff(sympy_bela.sympify(src), sympy_bela.Symbol("x"), order)
            assert str(got) == "0"


@pytest.mark.parametrize(
    "src,n",
    [
        # RootSum._eval_evalf sums unexpanded complex products; evalf's
        # fallback splits them with as_real_imag, so conjugate pairs cancel
        # (was `+ 0.e-34*I`).
        ("RootSum(t**5 - 11*t + 1, Lambda(t, t*log(t + 2)))", 30),
        ("RootSum(t**5 - 11*t + 1, Lambda(t, t*log(t + 2)))", 15),
        # A difference of RootSums goes through evalf_add's adaptive
        # precision once the fallback works (was wrong from digit 12, at
        # fixed precision, with `+ 0.e-21*I`).
        ("integrate(1/(x**5 + 11*x + 1), (x, 1, 3))", 15),
        (
            (
                "integrate(1/(x**5 + 11*x + 1), x).subs(x, 3)"
                " - integrate(1/(x**5 + 11*x + 1), x).subs(x, 1)"
            ),
            15,
        ),
    ],
)
def test_rootsum_evalf_is_real_and_exact(src, n, stored_sympy_reference):
    def value(mod):
        t, x = mod.symbols("t x")
        e = mod.sympify(src, locals={"t": t, "x": x})
        return str(e.evalf(n))

    actual = value(sympy_bela)
    expected = stored_outcome(
        stored_sympy_reference,
        "decimal text from RootSum evalf, including exact imaginary-part printing",
        {"expression": src, "digits": n},
        value,
    )
    assert actual == expected


def test_relational_evalf_fallback_is_not_split():
    # Only an Expr has as_real_imag: a Relational's _eval_evalf result is
    # returned (was AttributeError once the fallback split its result).
    y = sympy_bela.Symbol("y")
    e = sympy_bela.Lt(100, -sympy_bela.fibonacci(y))
    assert str(e.evalf()) == "100.0 < -fibonacci(y)"


@pytest.mark.parametrize(
    "mpf,prec",
    [
        ((-1, 5, 0, 3), 53),
        ((-3, 6, 1, 3), 10),
        ((1, 6, 1, 3), 10),
        ((2, 5, 0, 3), 53),
        ((0, 6, 0, 3), 53),
    ],
)
def test_mpf_norm_keeps_the_sign_word(mpf, prec, stored_sympy_reference):
    # mpmath's normalize returns the sign word as given (was 255 for -1).
    def run(lib):
        return [int(w) for w in lib.core.numbers.mpf_norm(mpf, prec)]

    assert_same_as_sympy(
        stored_sympy_reference,
        "mpf_norm(mpf, prec)",
        {"mpf": mpf, "prec": prec},
        run,
    )


@pytest.mark.parametrize(
    "src",
    [
        f"({e}).extract_additively({c})"
        for e in [
            "x",
            "x + 2",
            "2*x",
            "Integer(3)",
            "S.Half",
            "I",
            "pi + 1",
            "oo",
            "zoo",
            "nan",
            "Float(1.5)",
        ]
        for c in ["nan", "zoo", "oo", "-oo"]
    ],
)
def test_pass6_extract_additively_special_terms(src, stored_sympy_reference):
    # nan is a Number (was a term-wise extraction recursing until the stack
    # overflowed); SymPy's TypeError for a nonzero Number minus nan and its
    # RecursionError for zoo (not a Number) with a non-Number receiver.
    assert_outcome(stored_sympy_reference, src)


@pytest.mark.parametrize(
    "src",
    [
        # arg/atan2 return their -I*log(...) form only when it is a number
        # through every argument; a nested Piecewise is not (its
        # ExprCondPairs aren't numbers), so arg stays unevaluated. Taking
        # it as a number nested piecewise branches into later conditions,
        # whose folding never finished (the srepr of this as_real_imag).
        "(Float(0.75) + sqrt(1 + UnevaluatedExpr(Float(0.75))**2)).as_real_imag()",
        "(I*log(re(UnevaluatedExpr(Float(0.75)))**2 + 1 + I*im(UnevaluatedExpr(Float(0.75))))/2).as_real_imag()",
        "arg(re(UnevaluatedExpr(Float(0.75)))**2 + 2*I*re(UnevaluatedExpr(Float(0.75))) - 3)",
        "atan2(Piecewise((1, re(sqrt(2) + I) < 0), (2, True)), 1)",
    ],
)
def test_pass6_arg_of_nested_piecewise(src, stored_sympy_reference):
    actual = _outcome(sympy_bela, src)
    expected = stored_outcome(
        stored_sympy_reference,
        "nested Piecewise numeric outcome: repr or exception class and text",
        {"source": src},
        lambda lib: _outcome(lib, src),
    )
    assert actual == tuple(expected)


@pytest.mark.parametrize("n", [0.5, -0.5, 4.0, 0, 0.0, 12])
def test_pass6_trailing_of_fraction(n, stored_sympy_reference):
    # bit_scan1(int(n)) is None for a nonzero n whose int is 0.
    assert_same_as_sympy(
        stored_sympy_reference,
        CALL,
        {"op": "trailing", "args": tagged([n]), "kwargs": {}},
        lambda lib: call(lib, "trailing", [n], {}),
    )


@pytest.mark.parametrize(
    "op,arg",
    [
        # A class's method called on an object of another class by name
        # runs that class's body (SymPy's unbound methods), not the
        # receiver's own method.
        ("Rational.as_content_primitive", "I"),
        ("Rational.as_content_primitive", "x"),
        ("Rational.as_content_primitive", "-x + 1"),
        ("Rational.as_content_primitive", "S(3)/2"),
        ("Pow.as_base_exp", "r - y"),
        ("Pow.as_base_exp", "x*y"),
        ("Pow.as_base_exp", "x**3"),
        ("Pow.as_base_exp", "Mul(S.Half, x, evaluate=False)"),
        ("Mul.as_base_exp", "-oo"),
        ("Mul.as_base_exp", "x**2 + y**2"),
        ("Mul.as_base_exp", "x**2 + y**3"),
        ("Mul.as_base_exp", "2*x"),
        ("Pow.as_numer_denom", "(p*y)**4"),
        ("Pow.as_numer_denom", "x/y + 1"),
        ("Pow.as_numer_denom", "x/2"),
        ("Mul.as_numer_denom", "-1 - I"),
        ("Mul.as_numer_denom", "x/y + 1/z"),
        ("Mul.as_numer_denom", "x/y"),
    ],
)
def test_pass6_method_of_another_class(op, arg, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        CALL,
        {"op": op, "args": tagged([E(arg)]), "kwargs": {}},
        lambda lib: call(lib, op, [E(arg)], {}),
    )


# Pass 7: the shared method table runs the named class's body for a
# receiver of another class (`ops::foreign_receiver`), for every adapter.
_RECEIVERS = [
    "x + y",
    "2*x*y",
    "x**3",
    "sin(x)",
    "S(2)",
    "S.Half",
    "x",
    "Rational(2, 3)",
    "oo",
    "nan",
    "zoo",
    "I",
    "pi",
    "exp(x)",
    "-x",
    "x - 1",
]
_OWNER_METHODS = [
    "core.numbers.Rational.as_numer_denom",
    "core.numbers.Rational.floor",
    "core.numbers.Rational.ceiling",
    "core.numbers.Rational.limit_denominator",
    "core.numbers.Integer.as_numer_denom",
    "core.numbers.Float.floor",
    "core.numbers.Float.ceiling",
    "core.numbers.Infinity.floor",
    "core.numbers.NegativeInfinity.ceiling",
    "core.numbers.NaN.floor",
    "core.numbers.Number.could_extract_minus_sign",
    "core.symbol.Symbol.as_dummy",
    "core.function.Derivative.doit",
    "core.expr.UnevaluatedExpr.doit",
    "core.add.Add.as_two_terms",
    "core.mul.Mul.as_two_terms",
    "core.mul.Mul.as_real_imag",
    "core.mul.Mul.as_base_exp",
    "core.mul.Mul.as_numer_denom",
    "core.mul.Mul.could_extract_minus_sign",
    "core.power.Pow.as_base_exp",
    "core.power.Pow.as_numer_denom",
]


def _owner_call(lib, path, src):
    import importlib

    module, cls, meth = path.rsplit(".", 2)
    owner = getattr(importlib.import_module(f"{lib.__name__}.{module}"), cls)
    x, y = lib.symbols("x y")
    receiver = eval(src, vars(lib) | {"x": x, "y": y})
    try:
        return repr(getattr(owner, meth)(receiver))
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__


@pytest.mark.parametrize(
    "op,args",
    [
        # A precision past a machine word: compared with the bit count only,
        # and returned as given.
        ("mpf_norm", [E("(0, 3, 0, 2)"), 10**20]),
        ("evalf_integer", [E("Integer(5)"), 2**63, E("{}")]),
        ("evalf_integer", [E("Integer(5)"), 2**64, E("{}")]),
    ],
)
def test_pass7_huge_precisions(op, args, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        CALL,
        {"op": op, "args": tagged(args), "kwargs": {}},
        lambda lib: call(lib, op, args, {}),
    )


@pytest.mark.parametrize("src", ["pi", "x + y", "S(2)"])
def test_pass7_nan_sort_key_class_key_of_its_receiver(src, stored_sympy_reference):
    # NaN.sort_key (the adopted master #30344 order, last component -oo)
    # reads `self.class_key()` of the receiver it is called on.
    got = _owner_call(sympy_bela, "core.numbers.NaN.sort_key", src)
    want = stored_outcome(
        stored_sympy_reference,
        OWNER_CALL,
        {"path": "core.numbers.Number.sort_key", "src": src},
        lambda lib: _owner_call(lib, "core.numbers.Number.sort_key", src),
    )
    assert got.rsplit(", ", 1)[0] == want.rsplit(", ", 1)[0]
    assert got.endswith("-oo)")


@pytest.mark.parametrize(
    "src", ["2*f(x)", "f(x)**2", "Derivative(f(x), x)", "g(x) + f(y)"]
)
def test_pass7_atoms_of_parsed_applied_functions(src, stored_sympy_reference):
    # The class of an applied undefined function inside a parsed tree is
    # made on conversion, so `atoms(Function)` finds it.
    assert_same_as_sympy(
        stored_sympy_reference,
        "sorted(map(str, sympify(src).atoms(Function)))",
        {"src": src},
        lambda lib: sorted(map(str, lib.sympify(src).atoms(lib.Function))),
    )


# Pass 8: more named class bodies on receivers of other classes.
_PASS8_OWNER_METHODS = [
    "core.numbers.Integer.floor",
    "core.numbers.Integer.ceiling",
    "core.add.Add.as_coeff_Add",
    "core.mul.Mul.as_coeff_Mul",
    "core.add.Add.removeO",
    "core.power.Pow.inverse",
]


# Pass 9: the rest of the receiver scan.
_PASS9_OWNER_METHODS = [
    "core.add.Add.as_real_imag",
    "core.power.Pow.as_real_imag",
    "core.mul.Mul.as_content_primitive",
    "core.power.Pow.as_content_primitive",
    "core.mul.Mul.as_powers_dict",
]


# Pass 9: single-argument classes' `fdiff` is a formula in `self.args[0]`
# and `self`, whatever the receiver's class.
_FDIFF_OWNER_METHODS = [
    "functions.elementary.trigonometric.sin.fdiff",
    "functions.elementary.trigonometric.tan.fdiff",
    "functions.elementary.exponential.exp.fdiff",
    "functions.elementary.exponential.log.fdiff",
    "functions.elementary.complexes.Abs.fdiff",
    "functions.special.delta_functions.Heaviside.fdiff",
    "functions.special.error_functions.erfinv.fdiff",
    "functions.elementary.trigonometric.sinc.fdiff",
    "functions.elementary.trigonometric.cot.fdiff",
    "functions.elementary.hyperbolic.coth.fdiff",
    "functions.special.gamma_functions.gamma.fdiff",
    "functions.special.error_functions.erf.fdiff",
]

_OWNER_METHOD_TABLE = [
    (_OWNER_METHODS, _RECEIVERS),
    (
        ["core.mul.Mul.as_real_imag"],
        ["S.Half + Symbol('q')", "x + I*y", "x*y + 2"],
    ),
    (_PASS8_OWNER_METHODS, _RECEIVERS + ["-S.Half*x", "Rational(-3, 2)", "3.5*x"]),
    (
        _PASS9_OWNER_METHODS,
        _RECEIVERS
        + ["2*x + 2", "(2*x + 2)*(3*y + 3)", "4 + 6*sqrt(2)", "x*(-oo)", "2*x**2*y"],
    ),
    (_FDIFF_OWNER_METHODS, _RECEIVERS + ["x + 2*y", "Abs(x)", "log(x)"]),
]


@pytest.mark.parametrize(
    "path,src",
    [
        (path, src)
        for paths, srcs in _OWNER_METHOD_TABLE
        for path in paths
        for src in srcs
    ],
)
def test_named_class_body_on_another_class(path, src, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        OWNER_CALL,
        {"path": path, "src": src},
        lambda lib: _owner_call(lib, path, src),
    )


def _outcome(lib, src):
    x, y, p = lib.symbols("x y p")
    try:
        r = eval(src, vars(lib) | {"x": x, "y": y, "p": p})
    except Exception as e:  # noqa: BLE001 - the exception type is the contract
        return type(e).__name__, str(e)
    return "ok", lib.srepr(r) if isinstance(r, lib.Basic) else repr(r)


def assert_outcome(stored_sympy_reference, src):
    assert_same_as_sympy(
        stored_sympy_reference,
        "('ok', srepr or repr of eval(src)) or (exception class, message),"
        " with symbols x, y, p",
        {"src": src},
        lambda lib: _outcome(lib, src),
    )


@pytest.mark.parametrize(
    "src",
    [
        # SymPy's `num._as_mpf_val(prec)` exists on numbers and number
        # symbols only; `mpmath.mpf` can't convert any other expression.
        "Float(sqrt(10))",
        "Float(2*pi, 30)",
        "Float(sin(1))",
        "Float(Integer(12)**Rational(3, 2))",
        "Float(x)",
        "Float(I)",
        "Float(zoo)",
        "Float(pi)",
        "Float(E, 20)",
        "Float(Rational(1, 3))",
        "Float(oo)",
        "comp(Float(sqrt(10)), 2)",
    ],
)
def test_pass10_float_of_an_expression(src, stored_sympy_reference):
    assert_outcome(stored_sympy_reference, src)


@pytest.mark.parametrize(
    "src",
    [
        # `oo`, `-oo` and `nan` are `Number`s: their own coefficient, not 1
        # (`zoo` is not a Number).
        "nan.coeff(1)",
        "oo.coeff(1)",
        "(-oo).coeff(1)",
        "(oo*x + 1).coeff(1)",
        "(sin(nan + 2.0*x) + 1).coeff(1)",
        "zoo.coeff(1)",
        "(x*zoo).coeff(1)",
        "(x + pi).coeff(1)",
        "(x + 1.0).coeff(1)",
    ],
)
def test_pass10_coeff_of_one_with_infinite_coefficients(src, stored_sympy_reference):
    assert_outcome(stored_sympy_reference, src)


@pytest.mark.parametrize(
    "src",
    [
        # The bounds' Python operators (higher `_op_priority`), not the
        # `Add`/`Mul`/`Pow` constructors, which keep the bounds as a term.
        "sympify('cos(1) + cos(-oo)')",
        "sympify('cos(-oo) + cos(1)')",
        "sympify('cos(-oo) - cos(1)')",
        "sympify('cos(1) - cos(-oo)')",
        "sympify('cos(-oo) * cos(1)')",
        "sympify('cos(1) / cos(-oo)')",
        "sympify('2 ** cos(-oo)')",
        "sympify('cos(-oo) ** 2')",
        "sympify('cos(-oo) + x')",
        "sympify('nan + cos(-oo)')",
        "Add(cos(1), AccumBounds(-1, 1))",
    ],
)
def test_pass10_sympify_string_with_bounds(src, stored_sympy_reference):
    assert_outcome(stored_sympy_reference, src)


@pytest.mark.parametrize(
    "src",
    [
        # Piecewise._eval_power raises `e**s` of a `true`/`false` piece
        # (BooleanAtom._noop); and a Boolean's is_commutative is None, so
        # Mul.flatten keeps such a Piecewise (and its powers) in the
        # noncommutative part, never re-evaluating the power.
        "Piecewise((0, p), (True, True))**2",
        "Pow(Piecewise((x, p), (False, True)), -1)",
        "sqrt(Piecewise((x, p), (True, True)))",
        "(2*Piecewise((0, p), (True, True)))**2",
        "Mul(y, Pow(Piecewise((x, p), (True, True)), 2, evaluate=False))",
        "Piecewise((x, p), (True, True))*Piecewise((x, p), (True, True))",
        "(2*Piecewise((x, p), (1, True)))**2",
        "(y*Piecewise((x, p), (1, True)))**2",
        "exp(Piecewise((x, p), (True, True)))",
        "Piecewise((x, p), (True, True)) + 1",
    ],
)
def test_pass11_piecewise_with_a_boolean_piece_to_a_power(src, stored_sympy_reference):
    assert_outcome(stored_sympy_reference, src)
