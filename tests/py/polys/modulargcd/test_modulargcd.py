"""``sympy.polys.modulargcd`` against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    "modgcd_univariate(R1.zero, -x1)",
    "modgcd_univariate(-x1, R1.zero)",
    "modgcd_univariate(6*x1**2 - 6, 4*x1**2 + 8*x1 + 4)",
    "modgcd_univariate(-x1**5 + 3*x1 - 2, x1**3 - 1)",
    "modgcd_univariate((x1**7 + 5*x1 + 3)*(x1 - 11)**2, (x1**7 + 5*x1 + 3)*(3*x1 + 1))",
    "modgcd_bivariate(x*y - y, x - 1)",
    "modgcd_bivariate(-6*x2**2*y2 + 6*y2, 4*x2*y2**2 + 8*x2*y2 + 4*x2)",
    "modgcd_bivariate((x2**3*y2 + 7*y2**2 - 2)*(x2 - y2)**3, (x2**3*y2 + 7*y2**2 - 2)*(5*x2 + 2*y2))",
    "modgcd_bivariate(x2*y2 - y2, x2 - 1)",
    "modgcd_multivariate(-x*y + y, 1 - x)",
    "modgcd_multivariate((x - y*z + 3)*(x**2*z - y), (x - y*z + 3)*(x + y + z**2))",
    "modgcd_multivariate((2*x*y*z - 4)**2*(y + z), 6*(2*x*y*z - 4)*(x**2 - z))",
    "_chinese_remainder_reconstruction_multivariate(3*x - y**2 + 1, -x*y + 2, 5, 11)",
    "_chinese_remainder_reconstruction_multivariate(3*x - y**2 + 1, -x*y + 2, 5, 11).trunc_ground(5)",
    "func_field_modgcd(xa**2 - 2, xa - sqrt(2))",
    "func_field_modgcd(xa**4 - 4, xa**2 + 2*sqrt(2)*xa + 2)",
    "func_field_modgcd((xa + sqrt(2))*(3*xa - 1), (xa + sqrt(2))*(xa + 5))",
    "func_field_modgcd((xb + sqrt(2)*yb)*(xb - yb), (xb + sqrt(2)*yb)*yb)",
    "func_field_modgcd((xb**2 + sqrt(2)*yb)*(xb - 1), (xb**2 + sqrt(2)*yb)*(yb + 1))",
    "_to_ZZ_poly((sqrt(2) + QQ(1, 3))*xa**2 + QQ(1, 2), Z2)",
    "modgcd_univariate(xa, xa)",
    "modgcd_bivariate(x, x1)",
]


def run(name, src):
    M = import_compat(name)
    mg = importlib.import_module(name + ".polys.modulargcd")
    ring = importlib.import_module(name + ".polys.rings").ring
    AF = importlib.import_module(name + ".polys.domains").AlgebraicField
    ZZ, QQ = M.ZZ, M.QQ
    R1, x1 = ring("x", ZZ)
    _, x, y, z = ring("x,y,z", ZZ)
    _, x2, y2 = ring("x,y", ZZ)
    A = AF(QQ, M.sqrt(2))
    _, xa = ring("x", A)
    _, xb, yb = ring("x,y", A)
    Z2, _, _ = ring("x_, z_", ZZ)
    ns = dict(vars(mg), R1=R1, x1=x1, x2=x2, y2=y2, x=x, y=y, z=z, xa=xa, xb=xb, yb=yb)
    ns.update(Z2=Z2, sqrt=M.sqrt, QQ=QQ)
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)
