"""Maxima, Python-AST and LaTeX front ends against SymPy."""

import importlib.util
import re
from importlib import import_module

import sympy_bela.sympy as sympy_bela
import pytest
import sympy
from sympy_bela.parsing.sym_expr import SymPyExpression

# Cases SymPy's own test_maxima.py and test_ast_parser.py assert are left
# to the guarded upstream suite.
MAXIMA = [
    "float(sec(%pi/3) + csc(%pi/3))",
    "sum(k, k, 1, 5)",
    "product(k, k, 1, 5)",
    "y: x^%i ;",
    "1 +",
]

AST = [
    "lambda x: x + 1",
    "True",
    "f(a)",
    "[1, a]",
]

LATEX = [
    r"1 + 1",
    r"\begin{pmatrix} 1 \end{bmatrix}",
    r"\left( \begin{matrix} 1 \end{matrix}",
    r"x \end{matrix})",
]


def test_sympy_expression_without_parser_backends():
    expr = SymPyExpression()
    assert expr.return_expr() == []
    assert (
        expr.convert_to_c()
        == expr.convert_to_fortran()
        == expr.convert_to_python()
        == []
    )
    with pytest.raises(ValueError, match="Please specify a mode"):
        SymPyExpression("int a;")
    with pytest.raises(ValueError, match="Source code not present"):
        SymPyExpression(mode="c")
    with pytest.raises(NotImplementedError, match="Parser for specified language"):
        SymPyExpression("int a;", "other")


@pytest.mark.parametrize(
    ("source", "mode", "backend"),
    [("int a;", "C", "Clang"), ("integer :: a", "f", "LFortran")],
)
def test_sympy_expression_requires_parser_backend(source, mode, backend):
    with pytest.raises(ImportError, match=backend):
        SymPyExpression(source, mode)
    with pytest.raises(ImportError, match=backend):
        SymPyExpression().convert_to_expr(source, mode)


def outcome(compute):
    try:
        return ["ok", repr(compute())]
    except Exception as error:  # noqa: BLE001 - compare the error
        # Before 3.14 an AST node's repr is its address (`<ast.arg object
        # at 0x...>`), which no two objects share.
        message = re.sub(r" at 0x[0-9a-f]+>", " at 0x...>", str(error))
        return ["err", type(error).__name__, message]


def maxima(m, text):
    parse = import_module(m.__name__ + ".parsing.maxima").parse_maxima
    g = {}
    value = parse(text, globals=g)
    return value, sorted((k, repr(v)) for k, v in g.items())


def ast_expr(m, text):
    parse = import_module(m.__name__ + ".parsing.ast_parser").parse_expr
    return parse(text, {"a": m.Symbol("a")})


def have(module):
    return importlib.util.find_spec(module) is not None


def latex(m, text, backend):
    return import_module(m.__name__ + ".parsing.latex").parse_latex(
        text, backend=backend
    )


@pytest.mark.parametrize("text", MAXIMA)
def test_maxima(text, sympy_reference):
    expected = sympy_reference.expected_value(
        ("maxima", text), lambda: outcome(lambda: maxima(sympy, text))
    )
    assert outcome(lambda: maxima(sympy_bela, text)) == expected


@pytest.mark.parametrize("text", AST)
def test_ast_parser(text, sympy_reference):
    expected = sympy_reference.expected_value(
        ("ast_parser", text), lambda: outcome(lambda: ast_expr(sympy, text))
    )
    assert outcome(lambda: ast_expr(sympy_bela, text)) == expected


@pytest.mark.parametrize("backend", ["antlr", "lark", "other"])
@pytest.mark.parametrize("text", LATEX)
def test_latex_without_backends(text, backend, sympy_reference):
    expected = sympy_reference.expected_value(
        # The answer depends on which optional backends are installed.
        ("latex", text, backend, have("antlr4"), have("lark")),
        lambda: outcome(lambda: latex(sympy, text, backend)),
    )
    assert outcome(lambda: latex(sympy_bela, text, backend)) == expected


MATHEMATICA = [
    "- 6x",
    "ArcSin[2x+9(4-x)^2]/x",
    "Cos[x]==Sin[y]",
    "Log[Log[2,4],4]",
    "Exp[I Pi/2]",
    "ArcTan[x,y]",
    "Max[1,-2,3,-4]",
    "Sin[#]^2 + Cos[#]^2 &[x]",
    "Function[{x, y}, x^2 + y^2]",
    "{a, {b, c}}",
    "x < y && y >= z || w != 2",
    "a[[b, c[[d, {e,f}]]]]",
    "a//b//c",
    "a^b^c",
    "a/.b/.c",
    "a\nb; c; d\n e; (f \n g); h + \n i",
    "#1^2#2^3&",
    'x + "abc" ^ 3',
    "y_. c",
    "a @@@ b",
    "(,",
    "()",
    "a (* b",
    '"abc',
    "a]",
    "a,b",
    "a[[b]",
    "Null",
    "Sqrt[x]Cos[y]x[[1]]",
]


def mathematica(m, text, stage):
    parser = import_module(m.__name__ + ".parsing.mathematica").MathematicaParser()
    tokens = parser._from_mathematica_to_tokens(text)
    if stage == "tokens":
        return tokens
    full = parser._from_tokens_to_fullformlist(tokens)
    if stage == "full":
        return full
    result = parser._from_fullformlist_to_sympy(full)
    # Dummies' indices differ between runs: compare their printed forms.
    return type(result).__name__, str(result)


@pytest.mark.parametrize("stage", ["tokens", "full", "sympy"])
@pytest.mark.parametrize("text", MATHEMATICA)
def test_mathematica(text, stage, sympy_reference):
    expected = sympy_reference.expected_value(
        ("mathematica", text, stage),
        lambda: outcome(lambda: mathematica(sympy, text, stage)),
    )
    actual = outcome(lambda: mathematica(sympy_bela, text, stage))
    if text == "a//b//c" and stage != "tokens":
        # Retain the original 1.14 witnesses, but certify the repaired call
        # order independently. No input/stage is removed from the corpus.
        if stage == "full":
            assert expected == ["ok", "[['a', 'b'], 'c']"]
            assert actual == ["ok", "['c', ['b', 'a']]"]
        else:
            assert expected == ["err", "TypeError", "'a' object is not callable"]
            assert actual == ["ok", "('c', 'c(b(a))')"]
    elif text == "y_. c" and stage == "tokens":
        assert expected == ["ok", "['y', '_.', 'c']"]
        assert actual == ["ok", "['y', '_.', '*', 'c']"]
    else:
        assert actual == expected


FULLFORM = [
    "Sin[Times[x, Plus[y, z], Power[w, n]]]]",
    "Rational[Rational[x, y], z]",
    "Log[x, Times[2, y]]",
    "f[]",
]


@pytest.mark.parametrize("text", FULLFORM)
def test_mathematica_fullform(text, sympy_reference):
    def run(m):
        parser = import_module(m.__name__ + ".parsing.mathematica").MathematicaParser()
        full = parser._from_fullform_to_fullformlist(text)
        mform = parser._from_fullformlist_to_fullformsympy(full)
        return full, m.srepr(mform), m.srepr(parser._from_fullformsympy_to_sympy(mform))

    expected = sympy_reference.expected_value(
        ("mathematica-fullform", text), lambda: outcome(lambda: run(sympy))
    )
    assert outcome(lambda: run(sympy_bela)) == expected


OLD_MATHEMATICA = [
    ("Sin[x]^2 Cos[y]", None),
    ("2 x Log[2, 8] + ArcTanh[x]", None),
    ("Max[1, 2, x] + Min[3, y]", None),
    ("ArcTan[x, y] Pi + Exp[Pi x]", None),
    ("F[7, 5, 3]", {"F[*x]": "Max(*x)*Min(*x)"}),
    ("G[1, 2]", {"G[x, y]": "x - y"}),
    ("Unknown[x]", None),
    ("{1, 2}", None),
    ("Sin[x", None),
    ("F[1]", {"F[x] + 1": "x"}),
    ("F[1]", ["not a dict"]),
]


@pytest.mark.parametrize(("text", "extra"), OLD_MATHEMATICA)
def test_deprecated_mathematica(text, extra, sympy_reference):
    import warnings

    def run(m):
        module = import_module(m.__name__ + ".parsing.mathematica")
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            parser = module.MathematicaParser(extra)
            return parser._parse_old(text), m.srepr(module.mathematica(text, extra))

    expected = sympy_reference.expected_value(
        ("mathematica-old", text, repr(extra)), lambda: outcome(lambda: run(sympy))
    )
    assert outcome(lambda: run(sympy_bela)) == expected
