"""N must call the public Min/Max evalf override, not EvalfMixin directly."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
import sympy as S
import sympy_bela.sympy as R


@pytest.mark.parametrize("digits", [3, 5, 15, 50])
@pytest.mark.parametrize(
    "expression",
    [
        "Min(x,pi)",
        "Max(x,pi)",
        "Min(x,E)",
        "Max(x,EulerGamma)",
        "Min(Max(x,E),pi)",
        "Max(Min(x,pi),E)",
        "Min(pi,FallingFactorial(sin(4),k+y))",
    ],
)
def test_numeric_minmax_uses_public_override(expression, digits):
    def run(lib):
        e = lib.sympify(expression)
        return lib.srepr(lib.N(e, digits))

    assert run(R) == run(S)


@pytest.mark.parametrize("option", ["chop", "strict"])
def test_numeric_minmax_forwards_evalf_options(option):
    def run(lib):
        x = lib.Symbol("x")
        e = lib.Min(x, lib.pi)
        return lib.srepr(lib.N(e, 50, **{option: True}))

    assert run(R) == run(S)


@pytest.mark.parametrize("expression", ["x+pi", "pi", "sin(pi/7)", "Min(x,1/3)"])
def test_numeric_nonoverride_controls(expression):
    assert R.srepr(R.N(R.sympify(expression), 50)) == S.srepr(
        S.N(S.sympify(expression), 50)
    )


@pytest.mark.parametrize("digits", [5, 50])
def test_pi_child_has_the_reference_nearest_binary_rounding_cell(digits):
    pytest.importorskip("flint")
    from just.referee._referee import Evaluator, arb, precision

    result = S.sympify(R.srepr(R.N(R.Min(R.Symbol("x"), R.pi), digits)))
    (value,) = result.atoms(S.Float)
    _, _, exponent, bitcount = value._mpf_
    with precision(384):
        half_ulp = arb(2) ** (exponent + bitcount - value._prec - 1)
        center = Evaluator({})(value).real
        assert abs(center - arb.pi()) < half_ulp


@pytest.mark.parametrize("index", [0, 1])
@pytest.mark.parametrize("label", ["case", "minimum"])
def test_original_and_actual_minimum_cases(index, label):
    import json
    from pathlib import Path

    from just.fuzzing._fuzz_ops import outcome

    rows = json.loads(
        Path(__file__)
        .with_name("data")
        .joinpath("numeric_minmax_backlog.json")
        .read_text()
    )
    case = rows[index][label]
    assert outcome(case, R) == outcome(case, S)
