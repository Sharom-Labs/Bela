"""``str`` of ring and field elements over ``ZZ_I``/``QQ_I`` (their
coefficients printed by the str printer, ``(1 + 1*I)``) against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "str((1 + ZZ_I(0, 1))*x + 2)",
    "str(Rx(1 + ZZ_I(0, 1)))",
    "str(x*ZZ_I(0, 1))",
    "str(Rx(0))",
    "str(-x*ZZ_I(1, 1) - 1)",
    "str((QQ_I(1, 1)/2)*y + 1)",
    "str((1 + ZZ_I(0, 1))/z)",
    "str(z/(1 + ZZ_I(0, 1)))",
    "sstr(ZZ_I(1, 1))",
    "sstr(QQ_I(1, 1)/2)",
    "str(3*t**2 - t + 1)",
]


def run(M, src):
    from importlib import import_module

    domains = import_module(M.__name__ + ".polys.domains")
    ZZ_I, QQ_I = domains.ZZ_I, domains.QQ_I

    ns = public(M)
    Rx, x = M.ring("x", ZZ_I)
    _, y = M.ring("y", QQ_I)
    _, z = M.field("z", ZZ_I)
    _, t = M.ring("t", M.ZZ)
    ns.update(
        ZZ_I=ZZ_I,
        QQ_I=QQ_I,
        Rx=Rx,
        x=x,
        y=y,
        z=z,
        t=t,
    )
    try:
        return eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_str_gaussian_coefficients(src):
    assert run(sympy_bela, src) == run(sympy, src)
