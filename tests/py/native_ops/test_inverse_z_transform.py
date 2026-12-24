from sympy_bela.sympy import symbols
from sympy_bela.sympy.integrals.transforms import inverse_z_transform


def test_inverse_z_transform():
    n, z = symbols("n z")
    sequence = inverse_z_transform(z / (z - 1) ** 2, z, n)
    assert [sequence.subs(n, k) for k in range(5)] == [0, 1, 2, 3, 4]
