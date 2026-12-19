"""``sympify`` and ``parse_expr`` parse strings as SymPy's do: each case runs
in both libraries and must give the same ``srepr`` (or the same error
type). The ``parse_expr`` contracts at the end (unevaluated functions,
relations and Xor, explicit keywords, mismatched parentheses) are checked
against literal results."""

import ast
import importlib
import sys
from tokenize import TokenError

import pytest
import sympy
import sympy.parsing.sympy_parser as sp_parser
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.parsing.sympy_parser as sr_parser
from boolean_parser_adoptions import boolean_parser_expected
from sympy_bela.sympy.parsing.sympy_parser import (
    evaluateFalse,
    implicit_multiplication,
    parse_expr,
    standard_transformations,
)

_sympify_mod = sys.modules["sympy_bela.core.sympify"]

SYMPIFY_CASES = [
    # names, numbers and operators
    "x + y*z",
    "x - y",
    "x/y",
    "-x",
    "1/3 + x",
    "2**-1",
    "x**2 + 3*x - 7",
    "x^2",
    "(x + 1)**(1/2)",
    "2.5*x",
    "1e-64",
    "1.0e10",
    "3.00",
    "0.1",
    "123_456",
    "1_000.000_1",
    "0x1F",
    "0o17",
    "0b101",
    "2+3j",
    "1.5j",
    "3J",
    "α",
    "x1 + x2",
    "x.y",
    # repeating decimals
    "3.[3]",
    "1.3[12]",
    "0.1[00102] + 1",
    "1.[0191]",
    "1.2[3_4]",
    "123_123.123_123[3_4]",
    # factorials
    "10!",
    "3!!",
    # functions and constants
    "sin(x)",
    "exp(x)",
    "exp(1)",
    "E**x",
    "log(x, 2)",
    "ln(x)",
    "sqrt(8)",
    "Abs(-x)",
    "abs(x)",
    "max(x, y)",
    "min(1, 2)",
    "pow(x, y)",
    "pow(38, -1, 97)",
    "f(x)",
    "f(x, y) + g(x)",
    "Rational(1, 3)",
    "Float('1.5', 30)",
    "Symbol('x', positive=True)",
    "I",
    "I**2",
    "oo",
    "-oo",
    "zoo",
    "nan",
    "pi",
    "E",
    "EulerGamma + Catalan + GoldenRatio",
    "S.Half",
    "S(1)/2",
    "expand((x + 1)**2)",
    "diff(sin(x), x)",
    "Matrix([[1, 2], [3, 4]]).shape",
    "Matrix([[1, 2], [3, 4]]).det()",
    "Eq(x, 1)",
    "x < 1",
    "x <= y",
    "x > 1",
    "1 < x",
    "Ne(x, 2)",
    "x & y",
    "x | y",
    "~x",
    "x >> y",
    "None",
    "True & x",
    "Max(x, y, 2)",
    "floor(x) + ceiling(y)",
    "Piecewise((x, x > 0), (0, True))",
    "gamma(x)*binomial(x, 2)",
    # containers
    "[1, 2, 3]",
    "(1, 2)",
    # names the namespace lacks or holds
    "Pi",
    "Zero",
    "add",
    "func",
    "beta",
    "gamma",
    "Symbol",
    # attribute access and keywords
    "Symbol('x').name",
    "(x + 1).subs(x, 2)",
    "S('S(3).n(n=3)')",
    "(x**2).diff(x)",
    # bad input
    "(()",
    "x +",
    '"""',
    "1[1]",
    "0.1[",
    "0.1[]",
    "x = 1",
]

SYMPIFY_OPTION_CASES = [
    ("x^y", {"convert_xor": False}),
    ("x^2", {"convert_xor": True}),
    ("0.5*x + 0.25", {"rational": True}),
    ("x + x", {"evaluate": False}),
    ("x - y - z", {"evaluate": False}),
    ("-x/y", {"evaluate": False}),
    ("-10/-5", {"evaluate": False}),
    ("4*-3", {"evaluate": False}),
    ("x*-4*x", {"evaluate": False}),
    ("x + 3*x + 2", {"evaluate": False}),
    ("sin(0) + cos(0)", {"evaluate": False}),
    ("sqrt(4)", {"evaluate": False}),
    ("cbrt(8)", {"evaluate": False}),
    ("exp(0)*log(1)", {"evaluate": False}),
    ("Abs(-2)", {"evaluate": False}),
    ("1 < 2", {"evaluate": False}),
    ("1 == 2", {"evaluate": False}),
    ("1 != 2", {"evaluate": False}),
    ("x >= 2", {"evaluate": False}),
    ("1 < 2 <= 3 < 4", {"evaluate": False}),
    ("True | False", {"evaluate": False}),
    ("x & y", {"evaluate": False}),
    ("2**3**2", {"evaluate": False}),
    ("(x + 1)*(x - 1)", {"evaluate": False}),
    ("1 in 2", {"evaluate": False}),
    ("x + 1", {"strict": True}),
    ("x + 1.5", {"rational": True, "evaluate": False}),
]

SYMPIFY_LOCALS_CASES = [
    ("x + y", "{'x': Symbol('x', positive=True)}"),
    ("f(x)", "{'f': Function('g')}"),
    ("pi + x", "_clash2"),
    ("E + I + N + S", "_clash1"),
    ("a", "{'Symbol': lambda n: Integer(len(n))}"),
    ("x", "{'': 1}"),
]

PARSE_CASES = [
    ("2*x", "standard"),
    # Q (AssumptionKeys) is a known name, not a new Symbol
    ("Q.even(x)", "standard"),
    ("Q.positive(x) & Q.real(y)", "standard"),
    ("ask(Q.even(2))", "standard"),
    ("xy", "standard"),
    ("xy", "split"),
    ("ay(x+1)", "split"),
    ("x y", "implicit_mult"),
    ("2x", "implicit_mult"),
    ("3 x y", "implicit_mult"),
    ("(x)(y)", "implicit_mult"),
    ("(x + 1)(x - 1)", "implicit_mult"),
    ("2(x + 1)", "implicit_mult"),
    ("x(y)", "implicit_mult"),
    ("sin(x)cos(x)", "implicit_mult"),
    ("sin(x) y", "implicit_mult"),
    ("(1,2),(3,4]", "implicit_mult"),
    ("sin x", "implicit_app"),
    ("cot z + csc z", "implicit_app"),
    ("sin x**2", "implicit_app"),
    ("exp x", "implicit_app"),
    ("sin^2(x)", "func_exp"),
    ("sin**2(x)", "func_exp"),
    ("sin^y(x)", "func_exp"),
    ("exp^y(x)", "func_exp"),
    ("E^y(x)", "func_exp"),
    ("a^y(x)", "func_exp"),
    ("2x", "imp"),
    ("sin 3x", "imp"),
    ("2**n3**n", "imp"),
    ("n12n34", "imp"),
    ("xyz", "imp"),
    ("theta", "imp"),
    ("alpha beta", "imp"),
    ("sin**2 x", "imp"),
    ("x y z sin x", "imp"),
    ("3x^2 + 2x", "all"),
    ("0.3x^2", "all"),
    ("x = y", "all"),
    ("sin 3x", "implicit"),
    ("2 sin x cos x", "implicit"),
    ("1*2=x", "equals"),
    ("y = x", "equals"),
    ("(2*y = x) = False", "equals"),
    ("0.123", "rationalize"),
    ("1.5 + 0.25*x", "rationalize"),
    ("x!", "standard"),
    ("3.[3]", "standard"),
    ("lambda x: x", "none"),
    ("x", "none"),
    ("Symbol('x')", "none"),
    ("Integer(2) + Integer(3)", "none"),
    ("1/2", "none"),
    ("x", "T[:5,8]"),
    ("2x y", "T[:5,8]"),
    ("x^2", "T[:5,6]"),
]


def _transformations(lib, spec):
    p = sp_parser if lib is sympy else sr_parser
    std = p.standard_transformations
    return {
        "standard": std,
        "none": (),
        "split": (*std, p.split_symbols, p.implicit_multiplication),
        "implicit_mult": (*std, p.implicit_multiplication),
        "implicit_app": (*std, p.implicit_application),
        "func_exp": (*std, p.convert_xor, p.function_exponentiation),
        "imp": (*std, p.implicit_multiplication_application),
        "equals": (*std, p.convert_equals_signs),
        "rationalize": (*std, p.rationalize),
        "all": "all",
        "implicit": "implicit",
        "T[:5,8]": p.T[:5, 8],
        "T[:5,6]": p.T[:5, 6],
    }[spec]


def _result(f):
    try:
        r = f()
    except Exception as e:  # noqa: BLE001
        return f"error {type(e).__name__}"
    return f"{type(r).__name__} {_srepr(r)}"


def _srepr(r):
    if isinstance(r, type) or callable(r) and not hasattr(r, "args"):
        return getattr(r, "__name__", "?")
    if isinstance(r, (bool, type(None), str, int)):
        return repr(r)
    if isinstance(r, (list, tuple)):
        return type(r).__name__ + "[" + ", ".join(_srepr(e) for e in r) + "]"
    if isinstance(r, set):
        return "{" + ", ".join(sorted(_srepr(e) for e in r)) + "}"
    lib = sympy if isinstance(r, sympy.Basic) else sympy_bela
    return lib.srepr(r)


def _namespace(lib):
    ns = {}
    exec(f"from {lib.__name__} import *", ns)  # noqa: S102
    abc = __import__(f"{lib.__name__}.abc", fromlist=["_clash"])
    ns.update(_clash=abc._clash, _clash1=abc._clash1, _clash2=abc._clash2)
    return ns


@pytest.mark.parametrize("s", SYMPIFY_CASES)
def test_sympify_string(s):
    want = _result(lambda: sympy.sympify(s))
    got = _result(lambda: sympy_bela.sympify(s))
    assert got == want


@pytest.mark.parametrize(("s", "options"), SYMPIFY_OPTION_CASES)
def test_sympify_options(s, options):
    want = _result(lambda: sympy.sympify(s, **options))
    want = boolean_parser_expected(s, options, want)
    got = _result(lambda: sympy_bela.sympify(s, **options))
    assert got == want


@pytest.mark.parametrize(("s", "local_src"), SYMPIFY_LOCALS_CASES)
def test_sympify_locals(s, local_src):
    def run(lib):
        local = eval(local_src, _namespace(lib))
        return lib.sympify(s, locals=local)

    want = _result(lambda: run(sympy))
    got = _result(lambda: run(sympy_bela))
    assert got == want


@pytest.mark.parametrize(("s", "spec"), PARSE_CASES)
def test_parse_expr_transformations(s, spec):
    def run(lib):
        p = sp_parser if lib is sympy else sr_parser
        return p.parse_expr(s, transformations=_transformations(lib, spec))

    want = _result(lambda: run(sympy))
    got = _result(lambda: run(sympy_bela))
    assert got == want


@pytest.mark.parametrize(("s", "spec"), PARSE_CASES)
def test_stringify_expr(s, spec):
    """The transformed code itself is SymPy's."""

    def run(lib):
        p = sp_parser if lib is sympy else sr_parser
        g = {}
        exec(f"from {lib.__name__} import *", g)  # noqa: S102
        return p.stringify_expr(s, {}, g, _transformations(lib, spec))

    want = _result(lambda: run(sympy))
    got = _result(lambda: run(sympy_bela))
    assert got == want


def test_local_dict_restored():
    for lib in (sympy, sympy_bela):
        abc = __import__(f"{lib.__name__}.abc", fromlist=["_clash2"])
        d = dict(abc._clash2)
        lib.sympify("pi(x) + beta", locals=d)
        assert d == abc._clash2


@pytest.mark.parametrize("name", ["minimum", "infinity"])
def test_parse_expr_with_explicit_globals_treats_names_as_user_symbols(name):
    assert parse_expr(name, global_dict={"Symbol": sympy_bela.Symbol}) == sympy_bela.Symbol(name)


def test_parse_expr_argument_errors():
    for p in (sp_parser, sr_parser):
        with pytest.raises(TypeError):
            p.parse_expr("x", [], [], {})
        with pytest.raises(TypeError):
            p.parse_expr("x", {}, [], [])
        with pytest.raises(ValueError, match="unknown transformation group name"):
            p.parse_expr("x", transformations="nope")
        with pytest.raises(ValueError, match='cannot use "" in local_dict'):
            p.parse_expr("x", {"": 1})


def test_transformation_table():
    assert sr_parser.transformations == sp_parser.transformations
    assert str(sr_parser.T) == str(sp_parser.T)
    names = [f.__name__ for f in sr_parser.T[:]]
    assert names == [f.__name__ for f in sp_parser.T[:]]
    with pytest.raises(TypeError, match="unexpected slice arg"):
        sr_parser.T["a"]


def test_sympify_error_messages():
    def msg(f):
        try:
            f()
        except (sympy.SympifyError, sympy_bela.SympifyError) as e:
            return str(e).split(" at 0x")[0]
        return None

    sympy_strict = importlib.import_module("sympy.core.sympify")._sympify
    for a, strict in (
        ("x +", False),
        ("fx)", False),
        (object(), False),
        ("x", True),
        (None, True),
        ([1, 2], True),
    ):
        sympy_f = sympy_strict if strict else sympy.sympify
        bela_f = _sympify_mod._sympify if strict else sympy_bela.sympify
        assert msg(lambda: bela_f(a)) == msg(lambda: sympy_f(a))  # noqa: B023


def test_evaluate_false_transformer_code():
    for s in ("x - y/z", "-x/y", "a < b <= c", "sin(x) + f(x)", "2**x**y"):
        want = sympy.parsing.sympy_parser.evaluateFalse(s)
        got = sr_parser.evaluateFalse(s)
        import ast

        assert ast.dump(got) == ast.dump(want)


def _objects():
    import decimal
    import fractions

    import mpmath
    import numpy as np

    return [
        fractions.Fraction(1, 3),
        decimal.Decimal("1.25"),
        1 + 2j,
        True,
        None,
        (1, 2.0),
        [1, "x", ["2/3"]],
        np.float32(1.5),
        np.float64(0.1),
        np.int8(3),
        np.uint64(2**63),
        np.complex64(1 + 2j),
        np.bool_(0),
        np.str_("x^y"),
        mpmath.mpf("1.1"),
        mpmath.mpc(1, 2),
        float("inf"),
        2**70,
    ]


@pytest.mark.parametrize("i", range(len(_objects())))
def test_sympify_objects(i):
    v = _objects()[i]
    for strict in (False, True):
        want = _result(lambda: sympy.sympify(v, strict=strict))  # noqa: B023
        got = _result(lambda: sympy_bela.sympify(v, strict=strict))  # noqa: B023
        assert got == want


def test_sympify_protocols():
    class A:
        def _sympy_(self):
            return sympy_bela.Symbol("x") ** 3

    class F:
        def __float__(self):
            return 1.5

    class N:
        def __int__(self):
            return 5

    class Bad(float, _sympify_mod.CantSympify):
        pass

    x = sympy_bela.Symbol("x")
    assert _sympify_mod._sympify(A()) == x**3
    assert A() == x**3
    assert sympy_bela.srepr(sympy_bela.sympify(F())) == "Float('1.5', precision=53)"
    assert sympy_bela.srepr(_sympify_mod._sympify(N())) == "Integer(5)"
    with pytest.raises(sympy_bela.SympifyError):
        sympy_bela.sympify(Bad(1.0))
    assert sympy_bela.sympify(sympy_bela.sin) is sympy_bela.sin
    with pytest.raises(sympy_bela.SympifyError):
        _sympify_mod._sympify(sympy_bela.sin)


def test_converter_registry():
    class A:
        pass

    class B(A):
        pass

    converter = _sympify_mod.converter
    converter[A] = lambda a: sympy_bela.Integer(1)
    try:
        assert sympy_bela.sympify(B()) == 1
        assert _sympify_mod._sympify(B()) == 1
        assert B() != 2
    finally:
        del converter[A]
    with pytest.raises(sympy_bela.SympifyError):
        sympy_bela.sympify(B())


@pytest.mark.parametrize("v", [[1, 2], [[1, 2], [3, 4]]])
def test_numpy_array_sympifies_to_ImmutableDenseNDimArray(v):
    import numpy as np

    a = np.array(v)
    assert sympy_bela.srepr(sympy_bela.sympify(a)) == sympy.srepr(sympy.sympify(a))


def test_dict_sympifies_to_Dict():
    v = {1: 2, 0: 3}
    assert sympy_bela.srepr(sympy_bela.sympify(v)) == sympy.srepr(sympy.sympify(v))


@pytest.mark.parametrize(
    "v", [{1}, frozenset(), frozenset({2, 3}), range(3), range(1, 7, 2)]
)
def test_set_containers(v):
    assert sympy_bela.srepr(sympy_bela.sympify(v)) == sympy.srepr(sympy.sympify(v))


def test_lambda_string_sympifies_to_Lambda():
    assert str(sympy_bela.sympify("lambda x: x")) == str(sympy.sympify("lambda x: x"))


KERNS_CASES = [
    "2*(x + y)*y",
    "-1 - 2*(-(-x + 1/x)/(x*(x - 1/x)**2) - 1/(x*(x - 1/x)))",
    "-1 - 2*(-(-_kern + 1/_kern)/(_kern*(_kern - 1/_kern)**2))",
    "(1 - x)/(1 - x*(1-y))",
    "x - (x - 1)",
    "2*(x+1)",
    "x*(y + 1)",
    "3*(x - y)**2",
    "f('(x)')",
    "(x",
]


@pytest.mark.parametrize("s", KERNS_CASES)
def test_kernS(s):
    sympy_kernS = importlib.import_module("sympy.core.sympify").kernS
    want = _result(lambda: sympy_kernS(s))
    got = _result(lambda: _sympify_mod.kernS(s))
    assert got == want


def test_function_evaluate_false():
    # Original mixed function, including every pre-existing elementary function.
    # #30147 adds factorial; all trees must remain unevaluated until doit().
    inputs = [
        "Abs(0)",
        "im(0)",
        "re(0)",
        "sign(0)",
        "arg(0)",
        "conjugate(0)",
        "acos(0)",
        "acot(0)",
        "acsc(0)",
        "asec(0)",
        "asin(0)",
        "atan(0)",
        "acosh(0)",
        "acoth(0)",
        "acsch(0)",
        "asech(0)",
        "asinh(0)",
        "atanh(0)",
        "cos(0)",
        "cot(0)",
        "csc(0)",
        "sec(0)",
        "sin(0)",
        "tan(0)",
        "cosh(0)",
        "coth(0)",
        "csch(0)",
        "sech(0)",
        "sinh(0)",
        "tanh(0)",
        "exp(0)",
        "log(0)",
        "sqrt(0)",
        "factorial(5)",
    ]
    for case in inputs:
        expr = parse_expr(case, evaluate=False)
        assert case == str(expr) != str(expr.doit())
    assert str(parse_expr("ln(0)", evaluate=False)) == "log(0)"
    assert str(parse_expr("cbrt(0)", evaluate=False)) == "0**(1/3)"
    expr = parse_expr("factorial(5)+factorial(5)", evaluate=False)
    assert str(expr) == "factorial(5) + factorial(5)"
    assert expr.args == (sympy_bela.factorial(5, evaluate=False),) * 2
    assert expr.doit() == 240
    assert parse_expr("factorial(5)", evaluate=False).args == (sympy_bela.Integer(5),)
    # Literal 1.14 outcomes, not a moving reference expectation.
    assert str(sympy.parse_expr("factorial(5)", evaluate=False)) == "120"
    assert (
        str(sympy.parse_expr("factorial(5)+factorial(5)", evaluate=False))
        == "120 + 120"
    )


def test_match_parentheses_implicit_multiplication():
    # #29167: actual upstream contract is TokenError, not SyntaxError.
    transformations = standard_transformations + (implicit_multiplication,)
    for text in ["(1,2),(3,4]", ")"]:
        with pytest.raises(TokenError, match="^Mismatched parentheses$"):
            parse_expr(text, transformations=transformations)
    from sympy.parsing.sympy_parser import implicit_multiplication as old_implicit
    from sympy.parsing.sympy_parser import standard_transformations as old_standard

    with pytest.raises(IndexError, match="list index out of range"):
        sympy.parse_expr(")", transformations=old_standard + (old_implicit,))
    assert parse_expr("2(x+1)", transformations=transformations) == 2 * (
        sympy_bela.Symbol("x") + 1
    )


def test_issue_24288():
    # Complete #28197 original: all relations, chains, rejected operators,
    # symbolic sine, and deliberately unevaluated sin(pi).
    for operator, constructor in [
        ("<", sympy_bela.Lt),
        ("<=", sympy_bela.Le),
        (">", sympy_bela.Gt),
        (">=", sympy_bela.Ge),
        ("!=", sympy_bela.Ne),
        ("==", sympy_bela.Eq),
    ]:
        assert parse_expr(f"1 {operator} 2", evaluate=False) == constructor(
            1, 2, evaluate=False
        )
    assert parse_expr("1 < 2 < 3", evaluate=False) == sympy_bela.And(
        sympy_bela.Lt(1, 2, evaluate=False), sympy_bela.Lt(2, 3, evaluate=False), evaluate=False
    )
    assert parse_expr("1 <= 2 <= 3", evaluate=False) == sympy_bela.And(
        sympy_bela.Le(1, 2, evaluate=False), sympy_bela.Le(2, 3, evaluate=False), evaluate=False
    )
    assert parse_expr("1 < 2 <= 3 < 4", evaluate=False) == sympy_bela.And(
        sympy_bela.Lt(1, 2, evaluate=False),
        sympy_bela.Le(2, 3, evaluate=False),
        sympy_bela.Lt(3, 4, evaluate=False),
        evaluate=False,
    )
    for text in ["1 in 2", "1 is 2", "1 not in 2", "1 is not 2"]:
        with pytest.raises(
            ValueError, match="Only equation or inequality operators are supported"
        ):
            parse_expr(text, evaluate=False)
    x = sympy_bela.Symbol("x")
    assert parse_expr("1 < sin(x) < 2", evaluate=False) == sympy_bela.And(
        sympy_bela.Lt(1, sympy_bela.sin(x), evaluate=False),
        sympy_bela.Lt(sympy_bela.sin(x), 2, evaluate=False),
        evaluate=False,
    )
    expr = parse_expr("1 < sin(pi) < 2", evaluate=False)
    sine = sympy_bela.sin(sympy_bela.pi, evaluate=False)
    assert expr == sympy_bela.And(
        sympy_bela.Lt(1, sine, evaluate=False),
        sympy_bela.Lt(sine, 2, evaluate=False),
        evaluate=False,
    )
    assert (
        sympy_bela.srepr(expr)
        == "And(StrictLessThan(Integer(1), sin(pi)), StrictLessThan(sin(pi), Integer(2)))"
    )
    assert expr.doit() is sympy_bela.false
    with pytest.raises(SyntaxError, match="keyword argument repeated: evaluate"):
        sympy.parse_expr("1 < sin(x) < 2", evaluate=False)


def test_xor_eval_false():
    # Exact #27966 original input/tree, plus a constructor-independent AST proof.
    p, q = sympy_bela.Symbol("p"), sympy_bela.Symbol("q")
    expr = parse_expr("p ^ q", evaluate=False)
    assert expr == sympy_bela.Xor(p, q, evaluate=False)
    assert sympy_bela.srepr(expr) == "Xor(Symbol('p'), Symbol('q'))"
    assert expr.args == (p, q)
    tree = evaluateFalse("p ^ q").body
    assert isinstance(tree, ast.Call) and tree.func.id == "Xor"
    assert [arg.id for arg in tree.args] == ["p", "q"]
    assert [(kw.arg, kw.value.value) for kw in tree.keywords] == [("evaluate", False)]
    for a in (False, True):
        for b in (False, True):
            assert bool(expr.subs({p: a, q: b})) == (a != b)
    assert (
        sympy.srepr(sympy.parse_expr("p ^ q", evaluate=False))
        == "Not(Symbol('p'), Symbol('q'))"
    )


def test_explicit_keywords_and_callback_dispatch():
    # Explicit user keywords take precedence; do not blindly append a duplicate.
    assert parse_expr("sin(0, evaluate=True)", evaluate=False) == 0
    assert str(parse_expr("sin(0, evaluate=False)", evaluate=False)) == "sin(0)"
    assert parse_expr("factorial(5, evaluate=True)", evaluate=False) == 120
    calls = []

    def callback(*args, **kwargs):
        calls.append((args, kwargs))
        return sympy_bela.Symbol("value")

    parse_expr("custom(sin(0), evaluate=True)", {"custom": callback}, evaluate=False)
    assert calls == [((sympy_bela.sin(0, evaluate=False),), {"evaluate": True})]
    calls.clear()
    parse_expr("1 < custom(sin(pi)) < 2", {"custom": callback}, evaluate=False)
    assert calls == [((sympy_bela.sin(sympy_bela.pi, evaluate=False),), {})] * 2
    calls.clear()
    parse_expr("sin(0, evaluate=True)", {"sin": callback}, evaluate=False)
    assert calls == [((sympy_bela.Integer(0),), {"evaluate": True})]
