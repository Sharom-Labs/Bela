from sympy_bela.sympy import Abs, S, symbols
from sympy_bela.sympy.integrals.transforms import z_transform


def test_z_transform():
    n, z, a = symbols("n z a")
    value, radius, condition = z_transform(a**n, n, z)
    assert (radius, condition) == (Abs(a), S.true)
    # 1 + (1/2)/2 + (1/2)**2/2**2 + ... = 1/(1 - 1/4)
    assert value.subs({a: S(1) / 2, z: 2}) == S(4) / 3
