"""PolyRing/PolyElement language protocols against SymPy: signatures,
expression conversion, copy, equality and unary plus."""

import inspect

import pytest
import sympy
import sympy.polys.fields
import sympy.polys.rings
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.fields as _bela_sympy_polys_fields  # noqa: F401 - load the submodule
import sympy_bela.sympy.polys.rings as _bela_sympy_polys_rings  # noqa: F401 - load the submodule

LIBS = pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])


@pytest.mark.parametrize(
    "owner,name",
    [
        ("PolyElement", "as_expr"),
        ("PolyElement", "as_expr_dict"),
        ("PolyElement", "iterterms"),
        ("PolyElement", "__pos__"),
        ("PolyRing", "domain_new"),
        ("PolyRing", "monomial_basis"),
    ],
)
def test_shared_signatures(owner, name):
    ours = getattr(getattr(sympy_bela.polys.rings, owner), name)
    reference = getattr(getattr(sympy.polys.rings, owner), name)
    assert inspect.signature(ours) == inspect.signature(reference)


@LIBS
def test_real_sparse_projection(lib):
    ring, x, y = lib.polys.rings.ring("x,y", lib.QQ)
    p = x**2 + x * y / 3 + 2
    assert p.as_expr() == lib.sympify("x**2+x*y/3+2")
    u, v = lib.symbols("u v")
    assert p.as_expr(u, v) == u**2 + u * v / 3 + 2
    with pytest.raises(ValueError, match="Wrong number of symbols, expected 2 got 1"):
        p.as_expr(u)
    assert dict(p.iterterms()) == dict(p)
    assert p.as_expr_dict() == {
        key: ring.domain.to_sympy(value) for key, value in p.items()
    }


@LIBS
@pytest.mark.parametrize("exponent", [3, 2**80])
def test_polynomial_copy_forks_storage_and_retains_parent(lib, exponent):
    R, _x = lib.polys.rings.ring("x", lib.ZZ)
    original = R.from_dict({(exponent,): 2, (0,): 3})
    duplicate = original.copy()
    assert duplicate is not original and duplicate.ring is R
    assert duplicate == original
    duplicate[(0,)] = 5
    assert original[(0,)] == 3
    original[(1,)] = 7
    assert duplicate.get((1,), 0) == 0


@LIBS
def test_fraction_copy_forks_both_children_without_cancelling(lib):
    F, x = lib.polys.fields.field("x", lib.ZZ)
    original = (x + 1) / (x + 2)
    original.denom[(0,)] = 1
    duplicate = original.copy()
    assert duplicate is not original and duplicate.field is F
    assert duplicate.numer is not original.numer
    assert duplicate.denom is not original.denom
    assert duplicate.numer == original.numer and duplicate.denom == original.denom
    duplicate.numer[(0,)] = 4
    duplicate.denom[(0,)] = 5
    assert original.numer[(0,)] == 1 and original.denom[(0,)] == 1
    original.numer[(1,)] = 7
    assert duplicate.numer[(1,)] == 1


@LIBS
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"])
def test_ring_equality(lib, domain):
    module = lib.polys.rings
    parent = module.ring("x,y", domain)[0]
    same = module.ring("x,y", domain)[0]
    assert (parent == same) is True
    assert (parent != same) is False
    assert parent != module.ring("y,x", domain)[0]
    for order in ("lex", "grlex", "grevlex"):
        other = module.ring("x,y", domain, order=order)[0]
        assert (parent == other) is (order == "lex")
    assert parent.__eq__(lib.QQ) is False
    assert parent.__eq__(None) is False
    assert (parent != None) is True
    assert (parent != module.ring("x,y", "QQ")[0]) is (domain != "QQ")


@LIBS
def test_unary_plus(lib):
    ring, x = lib.polys.rings.ring("x", lib.ZZ)
    p = x + ring.one
    assert +p == p
