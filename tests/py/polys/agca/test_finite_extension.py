"""``FiniteExtension`` (``sympy.polys.agca.extensions``) and
``dom_eigenvects`` against SymPy's."""

import importlib
import random

import pytest
import sympy
import sympy_bela.sympy as s
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy.polys.agca.extensions import MonogenicFiniteExtension as Extension
from sympy_bela.sympy.polys.matrices.domainmatrix import DomainMatrix
from sympy_bela.sympy.polys.polyerrors import ExactQuotientFailed, NotInvertible

CASES = [
    "str(A), A.rank, A.basis, A.is_Field, A.generator**2, A.modulus, A.symbol",
    "(2 + i)*(1 - i), (1 + i)**8, i**2 != -1, A(1).inverse(), A(x**3 + 2*x)",
    "A(2).inverse()",
    "A(0).inverse()",
    "i * ()",
    "str(F), a**27 == a, a**13, F(x**2 + x).inverse(), (a - 1) / (2*a**2 - 1)",
    "2/(a**2 + 1), (a**2 + 1)/2, F(x + 2)**(-1), a**19 * a**(-19)",
    "str(K), ((t_ + x)*(t_ - x)).inverse(), K.generator**3",
    "FiniteExtension(Poly(x**2 - 2, x, domain=QQ)).unify(ZZ[y])",
    "FiniteExtension(Poly(x**2 - 2, x)).unify(FiniteExtension(Poly(y**2 - 2, y)))",
    "FiniteExtension(Poly(x**2 - 1, x, domain=ZZ[y])).drop(y)",
    "FiniteExtension(Poly(x**2 - 1, x, domain=ZZ[y])).drop(x)",
    "FiniteExtension(Poly(x**2 + 1, x)).set_domain(QQ)",
    "FiniteExtension(Poly(x**2 - 2, x, domain=QQ)).convert_from(QQ(1, 2), QQ)",
    "QQ[x].convert(A(x)), A.convert(QQ[x](x + 3))",
    "(Poly(x, y, domain=FiniteExtension(Poly(x**2 - 2)))**3).as_expr()",
    "FiniteExtension(Poly(t_**2 - 2, t_, domain=FiniteExtension(Poly(x**2 - 2, x, domain=QQ))))",
    "FiniteExtension(Poly(x*y, x, y))",
    "FiniteExtension(x**2 + 1)",
    "(lambda K: K.to_sympy(K.convert(x + t_)**2))(FiniteExtension(Poly(t_**2 - 2, t_, domain=FiniteExtension(Poly(x**2 - 2, x, domain=QQ)))))",
    "(lambda K: (K(x**2 - 1) % 1, K(x**2 - 1) / K(x - 1), K.exquo(K(x**2 - 1), K(x - 1))))(FiniteExtension(Poly(x**3 + 1, x, domain=QQ)))",
    "(lambda K: K(x**2 - 1) % K(x - 1))(FiniteExtension(Poly(x**3 + 1, x, domain=ZZ)))",
    "(lambda K: K(x) / K.zero)(FiniteExtension(Poly(x**2 - 1, x, domain=QQ)))",
    "dom_eigenvects(DM([[1, 2], [1, 2]], QQ))",
    "dom_eigenvects_to_sympy(*dom_eigenvects(DM([[1, 2], [3, 4]], QQ)), Matrix)",
    "dom_eigenvects_to_sympy(*dom_eigenvects(DM([[2, 0, 0], [0, 0, -1], [0, 1, 0]], QQ)), Matrix)",
    "str(dom_eigenvects(DM([[1, 2], [3, 4]], QQ)))",
]


def run(name, src):
    M = import_compat(name)
    ext = importlib.import_module(name + ".polys.agca.extensions")
    eig = importlib.import_module(name + ".polys.matrices.eigen")
    DM = importlib.import_module(name + ".polys.matrices").DM
    x, y, t_ = M.symbols("x y t")
    FE = ext.FiniteExtension
    A = FE(M.Poly(x**2 + 1, x))
    F = FE(M.Poly(x**3 - x + 1, x, modulus=3))
    K = FE(M.Poly(t_**2 - x**3 - x + 1, t_, field=True))
    ns = {k: getattr(M, k) for k in ("Poly", "QQ", "ZZ", "Matrix")}
    ns.update(
        x=x, y=y, t_=K.generator, A=A, i=A.generator, F=F, a=F.generator, K=K,
        FiniteExtension=FE, DM=DM, dom_eigenvects=eig.dom_eigenvects,
        dom_eigenvects_to_sympy=eig.dom_eigenvects_to_sympy,
    )  # fmt: skip
    if "t_**2 - 2" in src or "x + t_" in src:
        ns["t_"] = t_
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run("sympy_bela", src) == run("sympy", src)


@pytest.mark.parametrize("module", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
def test_equal_extensions_keep_their_own_element_parents(module, domain):
    M = import_compat(module)
    FE = importlib.import_module(module + ".polys.agca.extensions").FiniteExtension
    clear_cache = importlib.import_module(module + ".core.cache").clear_cache
    x = M.Symbol("x")
    owners = []
    for _ in range(3):
        clear_cache()
        extension = FE(M.Poly(x**2 + 1, x, domain=getattr(M, domain)))
        assert all(extension == previous for previous, _ in owners)
        assert all(extension is not previous for previous, _ in owners)
        i = extension.generator
        elements = [
            i,
            *extension.basis,
            extension.zero,
            extension.one,
            extension(x + 1),
            extension.convert(2),
            -i,
            i + 1,
            i * i,
            extension.one.inverse(),
            i**3,
        ]
        if domain == "QQ":
            elements.append(i.inverse())
        owners.append((extension, elements))
        # A later equal extension must not steal an earlier element's parent.
        for owner, owned in owners:
            for element in owned:
                assert element.parent() is owner
                assert element.ext is owner


def test_extension_element_owns_parent_without_global_retention():
    import gc
    import weakref

    import sympy_bela.sympy as M
    from sympy_bela.sympy.core.cache import clear_cache
    from sympy_bela.sympy.polys.agca.extensions import FiniteExtension

    x = M.Symbol("x")
    extension = FiniteExtension(M.Poly(x**2 + 1, x))
    reference = weakref.ref(extension)
    element = extension.generator
    del extension
    clear_cache()
    gc.collect()
    assert reference() is element.parent()
    del element
    gc.collect()
    assert reference() is None


def test_extension_element_read_protocols():
    module = importlib.import_module("sympy_bela.sympy.polys.agca.extensions")
    x = sympy_bela.Symbol("x")
    parent = module.FiniteExtension(sympy_bela.Poly(x * x + 1, x, domain=sympy_bela.QQ))
    other = module.FiniteExtension(sympy_bela.Poly(x * x + 2, x, domain=sympy_bela.QQ))
    element = parent.generator
    assert bool(element) is True
    assert bool(parent.zero) is False
    assert +element == element
    assert element == parent.generator
    assert element != other.generator
    assert element != 1
    assert module.ExtensionElement.__eq__(element, 1) is NotImplemented
    assert element._get_rep(other.generator) is None
    assert element._get_rep(parent.one) == parent.one.rep
    assert element._get_rep(2) == parent(2).rep
    assert element._get_rep(object()) is None
    assert str(element) == repr(element) == "x"


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(7)"])
def test_monogenic_extension_scalar_protocols(lib, domain):
    module = importlib.import_module(lib.__name__ + ".polys.agca.extensions")
    x = lib.Symbol("x")
    field = module.MonogenicFiniteExtension(lib.Poly(x * x + 1, x, domain=domain))
    # characteristic / is_negative
    assert field.characteristic() == (7 if domain == "GF(7)" else 0)
    assert field.is_negative(field(-1)) is False
    # from_sympy / to_sympy / to_ground
    element = field.from_sympy(2 * x + 3)
    assert element.parent() is field
    assert field.to_sympy(element) == lib.sympify("2*x+3")
    assert field(3).to_ground() == field.domain(3)
    with pytest.raises(
        ValueError, match=r"too many values to unpack \(expected 1, got 2\)"
    ):
        element.to_ground()
    with pytest.raises(
        ValueError, match=r"not enough values to unpack \(expected 1, got 0\)"
    ):
        field.zero.to_ground()
    if domain == "GF(7)":
        return
    # is_unit
    assert field.generator.as_expr() == x
    assert field.is_unit(field.one) is True
    assert field.is_unit(field(2)) is (domain == "QQ")
    assert field.is_unit(field.generator) is (True if domain == "QQ" else None)
    if domain == "QQ":
        assert field.is_unit(None) is False
        assert field.is_unit(x) is True
        assert field.is_unit(field.zero) is False
    else:
        with pytest.raises(ValueError, match="not enough values to unpack"):
            field.is_unit(field.zero)
        with pytest.raises(AttributeError, match="is_ground"):
            field.is_unit(1)


# #28468: quotient-field division is not ordinary polynomial division.
def test_original_field_quotient_and_unchanged_ring_quotient():
    x = s.Symbol("x")
    ring = Extension(s.Poly(x**4 + 1))
    xf = ring(x)
    assert ring.exquo(xf**2 - 1, xf - 1) == xf + 1

    modulus = x**3 - 101 * x**2 - 1141 * x - 15066
    field = Extension(s.Poly(modulus, x, domain=s.QQ))
    xf = field(x)
    numerator = -25 * xf**2 - 1797 * xf - 15106
    divisor = 10 - xf
    expected = xf**2 - 66 * xf - 4
    result = field.exquo(numerator, divisor)
    assert result == expected
    assert str(result) == "x**2 - 66*x - 4"
    assert result * divisor == numerator
    # Independent ordinary-polynomial certificate, not another exquo call.
    difference = -25 * x**2 - 1797 * x - 15106 - (10 - x) * (x**2 - 66 * x - 4)
    assert s.Poly(difference, x).rem(s.Poly(modulus, x)).is_zero


def test_full_original_finite_extension_nullspace():
    x = s.Symbol("x")
    mat = DomainMatrix(
        {0: {0: 10, 1: 12, 2: 44}, 1: {0: 47, 1: 56, 2: 67}, 2: {0: 22, 1: 37, 2: 35}},
        (3, 3),
        s.QQ,
    )
    field = Extension(s.Poly(x**3 - 101 * x**2 - 1141 * x - 15066, x, domain=s.QQ))
    expected = DomainMatrix(
        {
            0: {
                i: field.convert(e)
                for i, e in enumerate([44 * x - 1660, 67 * x + 1398, x**2 - 66 * x - 4])
            }
        },
        (1, 3),
        field,
    )
    matrix = mat.convert_to(field) - field(x) * mat.eye(mat.shape, field)
    result = matrix.nullspace()
    assert result == expected  # Exact original basis, not just any annihilator.
    assert result.shape == (1, 3)
    assert matrix.matmul(result.transpose()).is_zero_matrix
    assert not result.is_zero_matrix


def test_zero_divisors_keep_exact_polynomial_path_and_errors():
    x = s.Symbol("x")
    algebra = Extension(s.Poly(x**2 - 1, x, domain=s.QQ))
    divisor = algebra(x - 1)  # Nonzero, but NOT invertible modulo x**2-1.
    assert algebra.exquo(divisor, divisor) == algebra.one
    assert algebra.exquo(algebra.zero, divisor) == algebra.zero
    with pytest.raises(NotInvertible):
        algebra.exquo(algebra.one, divisor)
    with pytest.raises(ZeroDivisionError):
        algebra.exquo(algebra.one, algebra.zero)


def test_nonfield_ring_is_not_silently_promoted_to_a_field():
    x = s.Symbol("x")
    ring = Extension(s.Poly(x**4 + 1, x, domain=s.ZZ))
    with pytest.raises(ExactQuotientFailed):
        ring.exquo(ring.one, ring(x))
    with pytest.raises(ZeroDivisionError):
        ring.exquo(ring.one, ring.zero)


@pytest.mark.parametrize("radicand", [2, 3, 5])
def test_seeded_quotient_reconstructs_known_element_in_irreducible_fields(radicand):
    x = s.Symbol("x")
    field = Extension(s.Poly(x**2 - radicand, x, domain=s.QQ))
    rng = random.Random(28468 + radicand)
    for _ in range(40):
        expected = field(rng.randint(-9, 9) * x + s.Rational(rng.randint(-9, 9), 3))
        divisor = field(rng.randint(-9, 9) * x + s.Rational(rng.randint(-9, 9), 5))
        if divisor == field.zero:
            continue
        numerator = divisor * expected
        assert field.exquo(numerator, divisor) == expected


def test_domain_from_monogenic_finite_extension_constants():
    from sympy_bela.sympy.polys.domains.domain import Domain

    x = s.Symbol("x")
    extension = Extension(s.Poly(x**2 - 2, x, domain=s.QQ))
    for value in (0, 1, -3):
        element = extension.convert(value)
        assert Domain.from_MonogenicFiniteExtension(s.QQ, element, extension) == value
