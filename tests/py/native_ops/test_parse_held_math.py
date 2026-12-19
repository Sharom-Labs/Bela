import pytest
from sympy_bela.sympy import sympify
from sympy_bela.sympy.parsing.sympy_parser import parse_expr


@pytest.mark.parametrize(
    "text",
    [
        "infinity",
        "complex_infinity",
        "arcsin(x)",
        "arccos(x)",
        "arctan(x)",
        "arccot(x)",
        "arcsec(x)",
        "arccsc(x)",
        "arcsinh(x)",
        "arccosh(x)",
        "arctanh(x)",
        "arccoth(x)",
        "arcsech(x)",
        "arccsch(x)",
        "arctan2(x=x, y=1)",
        "real_part(x)",
        "imaginary_part(x)",
        "phase(x)",
        "Equal(x, 1)",
        "NotEqual(x, 0)",
        "log(x, base=2)",
        "sin(log(x, base=2))",
        "sinc(x, normalized=True)",
        "polylog(x, order=2)",
        "cube_root(-8)",
    ],
)
def test_sympy_parsers_explain_which_syntax_to_use(text):
    for parse in (sympify, parse_expr):
        with pytest.raises(
            ValueError, match=r"Use SymPy syntax.*not a supported spelling"
        ):
            parse(text)


def test_sympy_translation_checks_names_before_transforming_tokens():
    with pytest.raises(ValueError, match=r"Use SymPy syntax.*not a supported spelling"):
        parse_expr("sin(infinity) # a comment", evaluate=False)
    assert str(parse_expr("Symbol('infinity')")) == "infinity"
