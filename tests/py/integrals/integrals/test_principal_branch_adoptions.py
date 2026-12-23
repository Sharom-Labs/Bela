"""The default producer must differentiate on all real charts of the adopted cases."""

import pytest
import sympy_bela.sympy as s
from integral_answers import assert_same_or_as_good

from just.reference.sympy_adoptions import INTEGRAL_BRANCH_WITNESSES


@pytest.mark.parametrize("real", [False, True])
@pytest.mark.parametrize("expression, pinned, witness", INTEGRAL_BRANCH_WITNESSES)
def test_principal_primitive(real, expression, pinned, witness):
    x = s.Symbol("x", real=True) if real else s.Symbol("x")
    f = s.sympify(expression, locals={"x": x})
    F = s.integrate(f, x)
    assert s.Integral(f, x).doit() == F
    assert f.integrate(x) == F
    assert not F.has(s.Integral)
    if real and expression in {"log(-exp(x))", "log(x) + log(x*exp(x))"}:
        assert_same_or_as_good(f, x, F, pinned)
    else:
        assert str(F) != pinned
    derivative = F.diff(x)
    probes = ["-2", "-9/10", "-1/2", "1/2", "9/10", "2"]
    if not real:
        probes.append(witness)
    for probe in probes:
        t = s.sympify(probe)
        delta = complex((derivative - f).subs(x, t).evalf(30))
        assert abs(delta) < 1e-20, (expression, probe, delta)


@pytest.mark.parametrize(
    "index, sign", [(2, "negative"), (4, "positive"), (6, "positive")]
)
def test_keep_pinned_when_assumptions_exclude_the_wrong_branch(index, sign):
    expression, pinned, _ = INTEGRAL_BRANCH_WITNESSES[index]
    x = s.Symbol("x", **{sign: True})
    f = s.sympify(expression, locals={"x": x})
    assert_same_or_as_good(f, x, s.integrate(f, x), s.sympify(pinned, locals={"x": x}))
