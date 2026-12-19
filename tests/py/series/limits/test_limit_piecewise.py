"""The boundary's selected value cannot override either punctured side."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("center, step", [(0, 5), (-1, 14), (3, 2)])
@pytest.mark.parametrize("inclusive", [False, True])
def test_ordered_branch_precedes_isolated_equality(center, step, inclusive):
    x = s.Symbol("x")
    comparison = x <= center if inclusive else x < center
    p = s.Piecewise((x, comparison), (1, s.Eq(x, center)), (x + step, True))
    assert s.limit(p, x, center, dir="-") == center
    assert s.limit(p, x, center, dir="+") == center + step
    with pytest.raises(ValueError):
        s.limit(p, x, center, dir="+-")
