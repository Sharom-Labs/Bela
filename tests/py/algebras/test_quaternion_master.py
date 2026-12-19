"""#30141 removable exp singularity; #28565 positive scalar log.

Do not adopt master's false zero log for negative/nilpotent quaternions.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("source", ["0", "2", "x", "-2", "I"])
def test_quaternion_scalar_exp_master(source):
    a = sympy_bela.sympify(source, locals={"x": sympy_bela.Symbol("x")})
    result = sympy_bela.Quaternion(a, 0, 0, 0).exp()
    assert result == sympy_bela.Quaternion(sympy_bela.exp(a), 0, 0, 0)


def test_quaternion_nilpotent_exp_master_is_exact_power_series():
    # v**2=0 but v!=0: exp(v)=1+v, not four NaNs.
    v = sympy_bela.Quaternion(0, 1, sympy_bela.I, 0, real_field=False)
    assert v * v == sympy_bela.Quaternion(0, 0, 0, 0)
    actual = v.exp()
    assert actual == sympy_bela.Quaternion(1, 1, sympy_bela.I, 0)
    assert actual.real_field is False
    shifted = sympy_bela.Quaternion(2, 1, sympy_bela.I, 0, real_field=False).exp()
    assert shifted == sympy_bela.Quaternion(
        sympy_bela.exp(2), sympy_bela.exp(2), sympy_bela.I * sympy_bela.exp(2), 0
    )
    assert shifted.real_field is False


def test_quaternion_general_exp_has_exact_master_form():
    q = sympy_bela.Quaternion(1, 2, 3, 4)
    scale = sympy_bela.E * sympy_bela.sinc(sympy_bela.sqrt(29))
    assert q.exp() == sympy_bela.Quaternion(
        sympy_bela.E * sympy_bela.cos(sympy_bela.sqrt(29)), 2 * scale, 3 * scale, 4 * scale
    )


def test_positive_scalar_log_and_zero_error_master():
    r = sympy_bela.Symbol("r", positive=True)
    for a in [sympy_bela.Integer(1), sympy_bela.E, r]:
        assert sympy_bela.Quaternion(a, 0, 0, 0).log() == sympy_bela.Quaternion(
            sympy_bela.log(a), 0, 0, 0
        )
    with pytest.raises(
        ValueError, match="^Cannot compute logarithm for a zero quaternion$"
    ):
        sympy_bela.Quaternion(0, 0, 0, 0).log()


@pytest.mark.parametrize("args", [(-1, 0, 0, 0), (1, 1, "I", 0), ("x", 1, 0, 0)])
def test_do_not_adopt_master_false_zero_log(args):
    # Master returns zero for both. exp(0)=1, unequal to either input.
    # Preserve 1.14's outcome outside the verified positive scalar fix.
    results = []
    for s in [sympy, sympy_bela]:
        values = [s.sympify(x) for x in args]
        q = s.Quaternion(*values, real_field=False)
        result = q.log()
        results.append(tuple(str(x) for x in result.args))
    assert results[0] == results[1]
    assert results[1] != ("0", "0", "0", "0")
