"""PolyElement arithmetic against SymPy: add/mul slots, in-place scaling,
powers and squares, ground remainders and coefficient norms."""

import pytest
import sympy
import sympy.polys.rings
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.rings as _bela_sympy_polys_rings  # noqa: F401 - load the submodule

LIBS = pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])


@LIBS
@pytest.mark.parametrize(
    "forward,reflected,other,result,reflected_result",
    [
        (
            "__add__",
            "__radd__",
            lambda x, y: -(x**2) + 2 * y - 2,
            "x*y/3+2*y",
            "x**2+x*y/3+8/3",
        ),
        (
            "__mul__",
            "__rmul__",
            lambda x, y: x - y,
            "(x**2+x*y/3+2)*(x-y)",
            "2*x**2/3+2*x*y/9+4/3",
        ),
    ],
    ids=["add", "mul"],
)
def test_binary_slots(lib, forward, reflected, other, result, reflected_result):
    _, x, y = lib.polys.rings.ring("x,y", lib.QQ)
    p = x**2 + x * y / 3 + 2
    value = getattr(p, forward)(other(x, y))
    assert value.as_expr() == lib.expand(lib.sympify(result))
    assert getattr(p, reflected)(lib.Rational(2, 3)).as_expr() == lib.sympify(
        reflected_result
    )
    assert getattr(p, forward)(lib.Symbol("z")) is NotImplemented


@LIBS
def test_imul_num_mutates_in_place_except_generators(lib):
    _, x = lib.polys.rings.ring("x", lib.QQ)
    result = x.imul_num(3)
    assert result is not x
    assert x.as_expr() == lib.Symbol("x")
    p = x + 1
    assert p.imul_num(3) is p
    assert p.as_expr() == 3 * lib.Symbol("x") + 3
    assert p.imul_num(0) is None
    assert not p


@LIBS
@pytest.mark.parametrize("exponent", [0, 1, 2, 3, 4, 7])
def test_power_and_square(lib, exponent):
    module = lib.polys.rings
    ring, _x, _y = module.ring("x,y", lib.QQ)
    p = module.PolyElement(
        ring, {(1, 0): lib.QQ(1), (0, 1): lib.QQ(2), (0, 0): lib.QQ(3)}
    )
    expected = lib.expand((lib.Symbol("x") + 2 * lib.Symbol("y") + 3) ** exponent)
    assert (p**exponent).as_expr() == expected
    if exponent == 2:
        before = list(p.items())
        assert p.square().as_expr() == expected
        assert list(p.items()) == before


@LIBS
def test_power_zero_and_type_errors(lib):
    ring, x = lib.polys.rings.ring("x", lib.QQ)
    with pytest.raises(ValueError, match=r"0\*\*0"):
        ring.zero**0
    with pytest.raises(TypeError, match="exponent must be an integer"):
        x ** lib.Integer(2)
    with pytest.raises(ValueError, match="non-negative"):
        x**-1


@LIBS
def test_power_generic_algorithm_six_terms(lib):
    _, x = lib.polys.rings.ring("x", lib.QQ)
    p = sum(x**k for k in range(6))
    symbol = lib.Symbol("x")
    assert (p**5).as_expr() == lib.expand(sum(symbol**k for k in range(6)) ** 5)


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("modulus", [0, 1, 2, 3, -3, 2**70 + 1])
def test_ground_remainders_match_sympy(domain, modulus):
    def outcomes(lib):
        ring, x, y = lib.ring("x,y", getattr(lib, domain))
        output = []
        for value in (ring.zero, 6 * x**2 + 7 * y - 8):
            for method in ("trunc_ground", "rem_ground"):
                try:
                    output.append(str(getattr(value, method)(modulus)))
                except (ZeroDivisionError, TypeError) as error:
                    output.append((type(error).__name__, str(error)))
        return output

    assert outcomes(sympy_bela) == outcomes(sympy)


@LIBS
def test_content_norms_and_canonical_unit(lib):
    ring, x = lib.polys.rings.ring("x", lib.ZZ)
    polynomial = -6 * x**2 + 9 * x - 3
    assert polynomial.content() == 3
    assert polynomial.max_norm() == 9
    assert polynomial.l1_norm() == 18
    assert polynomial.canonical_unit() == -1
    # SymPy-private helper, kept as SymPy-compatible surface.
    assert ring.zero._norm(None) == 0
    with pytest.raises(TypeError, match="not callable"):
        polynomial._norm(None)
