"""Reviewed linear and nonlinear changes of basis on genuine chart owners."""

from _native_case_types import OB, E, T

from ..diffgeom21_orders.cases import _arithmetic
from ..diffgeom21_transform.cases import _systems


def _vector(chart, index):
    """PRIVATE_FUNCTIONS: a public base-vector constructor, not a tagged record."""
    return OB("sympy.diffgeom.diffgeom.BaseVectorField", chart, index)


CASES = []
for source in range(2):
    for target in range(2):
        charts = _systems()
        vx, vy = (_vector(charts[source], index) for index in range(2))
        for expr in (
            vx,
            vy,
            _arithmetic("add", vx, vy),
            _arithmetic("mul", E("x**2 + 1"), vx),
            _arithmetic("add", _arithmetic("mul", 2, vx), vy),
        ):
            CASES.append(("vectors_in_basis", [expr, charts[target]], {}))

# A nonlinear forward relation checks coefficient substitution and Jacobian orientation.
patch = OB(
    "sympy.diffgeom.diffgeom.Patch",
    T("P"),
    OB("sympy.diffgeom.diffgeom.Manifold", T("M"), 2),
)
relations = {(T("C"), T("D")): ([E("x"), E("y")], [E("x**2"), E("x+y")])}
left = OB(
    "sympy.diffgeom.diffgeom.CoordSystem", T("C"), patch, [E("x"), E("y")], relations
)
right = OB(
    "sympy.diffgeom.diffgeom.CoordSystem", T("D"), patch, [E("u"), E("v")], relations
)
for index in range(2):
    CASES.append(("vectors_in_basis", [_vector(left, index), right], {}))

# The source neither sympifies expr nor touches to_sys when there are no vectors.
for expr in (E("x"), E("x**2 + 1"), E("Integer(1)"), 1, None, [1, 2]):
    CASES.append(("vectors_in_basis", [expr, None], {}))
for target in (None, 1, E("z")):
    CASES.append(("vectors_in_basis", [_vector(_systems()[0], 0), target], {}))
