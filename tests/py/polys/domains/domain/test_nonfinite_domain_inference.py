"""#30015/#30765: nonfinite coefficients need EX, not a polynomial indeterminate or CC."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[5]))
sys.path.insert(0, str(Path(__file__).resolve().parents[5] / "just"))


import importlib
import json

import pytest
import sympy
import sympy_bela.sympy as s
from sympy_bela.sympy.polys.constructor import construct_domain
from sympy_bela.sympy.polys.domains import EX

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import apply, text


@pytest.mark.parametrize(
    "source", ["oo", "-oo", "zoo", "nan", "oo*I", "-oo*I", "oo+I", "2+oo*I"]
)
@pytest.mark.parametrize("composite", [None, True, False])
@pytest.mark.parametrize("shape", ["scalar", "list", "dict"])
def test_nonfinite_inference_is_exact_expression_domain(source, composite, shape):
    x = s.Symbol("x")
    value = s.sympify(source)
    values = (
        value
        if shape == "scalar"
        else [x, value]
        if shape == "list"
        else {(0,): x, (1,): value}
    )
    options = {} if composite is None else {"composite": composite}
    domain, converted = construct_domain(values, **options)
    assert domain == EX
    if shape == "scalar":
        assert converted == EX(value)
    elif shape == "list":
        assert converted == [EX(x), EX(value)]
    else:
        assert converted == {(0,): EX(x), (1,): EX(value)}


@pytest.mark.parametrize("source", ["oo", "-oo", "zoo", "nan"])
@pytest.mark.parametrize("composite", [None, True, False])
def test_nonfinite_symbolic_sum_is_not_a_polynomial_generator(source, composite):
    x = s.Symbol("x")
    value = x + s.sympify(source)
    options = {} if composite is None else {"composite": composite}
    assert construct_domain([value], **options) == (EX, [EX(value)])


def test_valid_algebraic_symbol_remains_a_generator():
    x = s.Symbol("x", algebraic=True)
    domain, converted = construct_domain(x)
    assert domain == s.ZZ[x]
    assert converted == domain.from_sympy(x)


def test_explicit_finite_fields_still_reject_infinite_conversion():
    # Only inference changes. Requesting a specific finite numeric domain
    # must not silently switch domains or accept an infinite component.
    for source in ("oo*I", "-oo*I", "oo", "-oo", "zoo", "nan"):
        with pytest.raises(TypeError) as original:
            sympy.CC.from_sympy(sympy.sympify(source))
        with pytest.raises(TypeError) as native:
            s.CC.from_sympy(s.sympify(source))
        assert str(native.value) == str(original.value)
    for source in ("oo", "-oo", "nan"):
        with pytest.raises(TypeError) as original:
            sympy.RR.from_sympy(sympy.sympify(source))
        with pytest.raises(TypeError) as native:
            s.RR.from_sympy(s.sympify(source))
        assert str(native.value) == str(original.value)


def test_symbolic_components_keep_coercion_failed():
    for module in (sympy, s):
        error = importlib.import_module(
            module.__name__ + ".polys.polyerrors"
        ).CoercionFailed
        x = module.Symbol("x", real=True)
        with pytest.raises(error, match="expected complex number"):
            module.CC.from_sympy(x + module.oo * module.I)
        with pytest.raises(error, match="expected real number"):
            module.RR.from_sympy(module.zoo)


FUZZ_CASES = json.loads(
    (Path(__file__).resolve().parent / "data/nonfinite_domain_fuzz.json").read_text()
)


@pytest.mark.parametrize("row", FUZZ_CASES, ids=lambda row: row["id"])
def test_original_nonfinite_coefficient_fuzz_regressions(row):
    case = row["case"]
    old_expr = build(case["desc"], sympy)
    with pytest.raises(TypeError) as error:
        apply(case["op"], old_expr, case["arg"], sympy)
    assert ["err", type(error.value).__name__, str(error.value)] == row["sympy114"]
    expr = build(case["desc"], s)
    if row.get("disposition") == "reject-uncertified-primitive":
        # The literal master result is retained below, not silently accepted:
        # its actual derivative is NaN. Require the original 1.14 rejection.
        with pytest.raises(TypeError) as native:
            apply(case["op"], expr, case["arg"], s)
        assert ["err", type(native.value).__name__, str(native.value)] == row[
            "sympy114"
        ]
    else:
        result = apply(case["op"], expr, case["arg"], s)
        # Literal pinned-master result with the target's 1.14 printer. No
        # simplification, Dummy replacement or actual-output normalization.
        assert text(result, s) == row["master_srepr"]


@pytest.mark.parametrize(
    "row",
    [r for r in FUZZ_CASES if r.get("disposition") == "reject-uncertified-primitive"],
    ids=lambda row: row["id"],
)
def test_rejected_master_primitive_has_no_derivative_certificate(row):
    # Preserve the exact upstream candidate, input and old error evidence.
    assert row["case"]["op"] == "integrate"
    candidate = s.sympify(row["master_srepr"])
    assert text(candidate, s) == row["master_srepr"]
    expression = build(row["case"]["desc"], s)
    assert expression is not s.nan
    assert candidate.diff(s.Symbol("x")) is s.nan
