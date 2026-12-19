"""NaN reaches Bernoulli's numeric-index conversion, not an eval refusal."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

from compat_imports import import_compat

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from _native_case_types import E, K

from just.capi.gen_capi_native_tests import call


@pytest.fixture(params=["sympy", "sympy_bela"])
def module(request):
    return import_compat(request.param)


@pytest.mark.parametrize("operation", ["eval", "constructor"])
@pytest.mark.parametrize("point", ["omitted", "None", "0", "1", "2", "-1", "nan", "x"])
def test_nan_index_preserves_numeric_conversion_error(module, operation, point):
    function = module.bernoulli.eval if operation == "eval" else module.bernoulli
    args = [module.nan]
    if point != "omitted":
        args.append(None if point == "None" else module.sympify(point))
    message = (
        "Cannot convert nan to int"
        if point in {"omitted", "None", "1"}
        else "Invalid NaN comparison"
    )
    with pytest.raises(TypeError, match=f"^{message}$"):
        function(*args)


def test_exact_table_case_is_a_valid_bound_classmethod_call():
    # K is the cls receiver; it is not an extra mathematical argument n.
    args = [K("bernoulli"), E("nan")]
    expected = ("TypeError", "Cannot convert nan to int")
    assert call(sympy, "bernoulli.eval", args, {}) == expected
    assert call(sympy_bela, "bernoulli.eval", args, {}) == expected


def test_exact_table_case_through_c():
    from just.native import native_parity

    outcomes = native_parity.case_outcomes(
        "bernoulli.eval", [K("bernoulli"), E("nan")], {}
    )
    assert outcomes is not None
    assert outcomes == (
        ("TypeError", "Cannot convert nan to int"),
        ("TypeError", "Cannot convert nan to int"),
    )


@pytest.mark.parametrize(
    "index", ["0", "1", "2", "3", "-1", "Rational(1, 2)", "oo", "-oo", "zoo", "I", "n"]
)
@pytest.mark.parametrize("point", ["None", "0", "1", "2", "-1", "nan"])
def test_existing_validation_order_and_unevaluated_cases(index, point):
    def outcome(module):
        n = module.sympify(index)
        x = None if point == "None" else module.sympify(point)
        try:
            value = module.bernoulli.eval(n, x)
            return None if value is None else module.srepr(value)
        except Exception as error:  # noqa: BLE001 - exact API outcome
            return type(error).__name__, str(error)

    assert outcome(sympy_bela) == outcome(sympy)


def test_error_is_consumed_and_does_not_poison_the_next_call(module):
    for _ in range(2):
        with pytest.raises(TypeError, match="Cannot convert nan to int"):
            module.bernoulli.eval(module.nan)
        assert module.bernoulli.eval(module.Integer(2)) == module.Rational(1, 6)
        assert module.bernoulli(module.Integer(0)) == module.S.One


def test_missing_index_remains_a_binding_error(module):
    with pytest.raises(TypeError):
        module.bernoulli.eval()
