import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    ("digits", "imaginary"), [(40, False), (40, True), (100, True)]
)
def test_nsimplify_does_not_discard_a_resolvable_component(digits, imaginary):
    tiny = s.Float(f"1e-{digits}", 70)
    expr = 1 + s.I * tiny if imaginary else tiny
    # The nonzero component is 100,000 times the requested tolerance.
    assert s.nsimplify(expr, tolerance=10.0 ** (-digits - 5), rational=False) == expr
