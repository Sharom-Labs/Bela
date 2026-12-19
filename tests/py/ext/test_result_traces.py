import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "name",
    ["fu", "trigsimp", "simplify"],
)
@pytest.mark.parametrize(
    "text", ["sin(x)**2+cos(x)**2", "(x**2-1)/(x-1)", "tan(x)*cos(x)", "sin(x+y)"]
)
def test_default_result_matches_sympy(name, text):
    # Pinned SymPy 1.14 answers for the ordinary compatibility calls.
    expected = {
        "sin(x)**2+cos(x)**2": "1",
        "(x**2-1)/(x-1)": "x + 1" if name == "simplify" else "(x**2 - 1)/(x - 1)",
        "tan(x)*cos(x)": "sin(x)",
        "sin(x+y)": "sin(x + y)",
    }[text]
    e = s.sympify(text)
    plain = getattr(s, name)
    assert str(plain(e)) == expected
