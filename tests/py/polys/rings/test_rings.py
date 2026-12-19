"""Sparse polynomial rings and fraction fields against SymPy: random
arithmetic, division and gcds compared through ``str``, then PolyRing and
PolyElement behaviour (construction, views, degrees, division, transforms)."""

import importlib
import inspect
import random

import pytest
import sympy
import sympy.polys.fields as s_fields
import sympy.polys.ring_series as s_rs
import sympy.polys.rings as s_rings
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.polys.fields as r_fields
import sympy_bela.sympy.polys.ring_series as r_rs
import sympy_bela.sympy.polys.rings as r_rings


def rand_poly(rng, gens, terms=4, deg=3):
    """A random polynomial in the generators (any ring)."""
    p = 0
    for _ in range(terms):
        t = rng.randint(-5, 5)
        for g in gens:
            t = t * g ** rng.randint(0, deg)
        p = p + t
    return p


def pair(dom, order="lex"):
    s = s_rings.ring("x,y,z", getattr(sympy, dom), order)
    r = r_rings.ring("x,y,z", getattr(sympy_bela.polys, dom), order)
    return s, r


@pytest.mark.parametrize("seed", range(8))
@pytest.mark.parametrize("dom", ["ZZ", "QQ"])
@pytest.mark.parametrize("order", ["lex", "grlex", "grevlex"])
def test_ring_arithmetic(seed, dom, order):
    (_, *sg), (_, *rg) = pair(dom, order)
    rng = random.Random(seed)
    state = rng.getstate()
    sf, sg2 = rand_poly(rng, sg), rand_poly(rng, sg)
    rng.setstate(state)
    rf, rg2 = rand_poly(rng, rg), rand_poly(rng, rg)
    assert str(rf) == str(sf)
    for op in ("__add__", "__sub__", "__mul__"):
        assert str(getattr(rf, op)(rg2)) == str(getattr(sf, op)(sg2))
    assert str(rf**3) == str(sf**3)
    assert str(rf.terms()) == str(sf.terms())
    if sg2:
        q, r = sf.div(sg2)
        rq, rr = rf.div(rg2)
        assert (str(rq), str(rr)) == (str(q), str(r))
        assert str(rf.gcd(rg2)) == str(sf.gcd(sg2))
        assert str((rf * rg2).factor_list()) == str((sf * sg2).factor_list())
    assert str(rf.diff(rg[0])) == str(sf.diff(sg[0]))
    assert str(rf.degrees()) == str(sf.degrees())


@pytest.mark.parametrize("seed", range(6))
def test_field_arithmetic(seed):
    _, *sx = s_fields.field("x,y", sympy.ZZ)
    _, *rx = r_fields.field("x,y", sympy_bela.polys.ZZ)
    rng = random.Random(seed)
    state = rng.getstate()
    sa, sb = rand_poly(rng, sx, 3, 2), rand_poly(rng, sx, 3, 2)
    rng.setstate(state)
    ra, rb = rand_poly(rng, rx, 3, 2), rand_poly(rng, rx, 3, 2)
    if not sb:
        return
    assert str(ra / rb) == str(sa / sb)
    assert str(ra / rb + rb / (ra + 1)) == str(sa / sb + sb / (sa + 1))
    assert str((ra / rb) ** 2) == str((sa / sb) ** 2)


@pytest.mark.parametrize(
    "fn",
    ["rs_exp", "rs_log", "rs_sin", "rs_cos", "rs_tan", "rs_atan", "rs_sinh", "rs_tanh"],
)
@pytest.mark.parametrize("prec", [3, 6, 9])
def test_ring_series(fn, prec):
    _, sx, sy = s_rings.ring("x,y", sympy.QQ)
    _, rx, ry = r_rings.ring("x,y", sympy_bela.polys.QQ)
    sp = sx * sy + sx**2 * sy**3 + (1 if fn == "rs_log" else 0)
    rp = rx * ry + rx**2 * ry**3 + (1 if fn == "rs_log" else 0)
    assert str(getattr(r_rs, fn)(rp, rx, prec)) == str(getattr(s_rs, fn)(sp, sx, prec))


LIBS = pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=["sympy", "sympy_bela"])


# Public signatures (and SymPy-private helpers kept as compatible surface).


@pytest.mark.parametrize(
    "owner,name",
    [
        ("PolyElement", "to_dict"),
        ("PolyElement", "listcoeffs"),
        ("PolyElement", "listmonoms"),
        ("PolyElement", "listterms"),
        ("PolyElement", "const"),
        ("PolyElement", "_get_coeff"),
        ("PolyElement", "_sorted"),
        ("PolyRing", "_gens"),
        ("PolyRing", "clone"),
        ("PolyRing", "index"),
        ("PolyRing", "is_element"),
    ],
)
def test_signatures_match_sympy(owner, name):
    ours = getattr(getattr(r_rings, owner), name)
    reference = getattr(getattr(s_rings, owner), name)
    assert inspect.signature(ours) == inspect.signature(reference)


# PolyRing construction, parents and generators.


@LIBS
def test_constructors_and_wide_exponents(lib):
    ring, x, y = lib.ring("x,y", lib.QQ)
    assert ring.term_new((2, 1), 3) == 3 * x**2 * y
    assert ring.from_dict({(2, 1): 3, (0, 0): 0}) == 3 * x**2 * y
    assert ring.from_terms([((2, 1), 3), ((2, 1), 5)]) == 5 * x**2 * y
    wide = ring.term_new((2**128 + 1, 0), 7)
    assert wide[(2**128 + 1, 0)] == 7
    assert ring.from_dict({(2**128 + 1, 0): 7}) == wide
    assert ring.from_terms([((2**128 + 1, 0), 7)]) == wide

    ring = lib.polys.rings.ring("x,y", lib.ZZ)[0]
    assert dict(ring.term_new((4, 0), 3)) == {(4, 0): ring.domain(3)}
    assert not ring.term_new((4, 0), 0)
    assert not ring.ground_new(0)
    assert dict(ring.ground_new(3)) == {(0, 0): ring.domain(3)}
    terms = [((2, 0), 1), ((2, 0), 3), ((1, 0), 0)]
    result = ring.from_terms(terms)
    assert dict(result) == {(2, 0): ring.domain(3)}
    assert result.ring is ring
    assert terms == [((2, 0), 1), ((2, 0), 3), ((1, 0), 0)]
    mapping = {(2, 0): 3, (1, 0): 0}
    result = ring.from_dict(mapping)
    assert dict(result) == {(2, 0): ring.domain(3)}
    assert mapping == {(2, 0): 3, (1, 0): 0}
    assert result.ring is ring


@LIBS
def test_constants_and_generators_have_independent_storage(lib):
    ring = lib.polys.rings.ring("x,y", lib.ZZ)[0]
    zero = ring.zero
    other = ring.zero
    assert zero is not other
    assert zero.ring is other.ring is ring
    zero[(2, 0)] = ring.domain.one
    assert not other
    assert dict(ring.one) == {(0, 0): ring.domain.one}
    assert [dict(element) for element in ring.gens] == [
        {(1, 0): ring.domain.one},
        {(0, 1): ring.domain.one},
    ]


@LIBS
def test_ring_generators_helper(lib):
    ring, x, y = lib.polys.rings.ring("x,y", lib.ZZ)
    assert ring._gens() == (x, y)


@LIBS
def test_parent_parser_rejects_objects_without_running_sympification(lib):
    class Operand:
        def _sympy_(self):
            return lib.Symbol("x")

    with pytest.raises(lib.polys.polyerrors.GeneratorsError):
        lib.polys.rings.PolyRing(Operand(), lib.QQ)


@LIBS
@pytest.mark.parametrize("names", ["", "x", "x,y", ["x", "y"], ("x", "y")])
def test_parent_symbols_and_clone(lib, names):
    ring = lib.polys.rings.PolyRing(names, lib.QQ)
    cloned = ring.clone()
    assert cloned == ring
    assert cloned is not ring
    assert cloned.symbols == ring.symbols
    assert cloned.domain is ring.domain
    assert cloned.order is ring.order
    assert ring.clone(None, None, None) == ring


@LIBS
def test_parent_overlap_keeps_generators_error_and_message(lib):
    x = lib.Symbol("x")
    ground = lib.QQ.poly_ring(x)
    with pytest.raises(lib.polys.polyerrors.GeneratorsError) as exc:
        lib.polys.rings.PolyRing(x, ground)
    assert str(exc.value) == "polynomial ring and it's ground domain share generators"


@LIBS
def test_monomial_powers_preserve_large_exponents(lib):
    ring, *_ = lib.polys.rings.ring("x,y,z", lib.ZZ)
    exponent = 2**100
    assert ring.monomial_pow((2, 3, 5), exponent) == (
        2 * exponent,
        3 * exponent,
        5 * exponent,
    )
    assert ring.monomial_mulpow((1, 2, 3), (2, 3, 5), exponent) == (
        1 + 2 * exponent,
        2 + 3 * exponent,
        3 + 5 * exponent,
    )


@LIBS
def test_generator_lookup_values_and_failures(lib):
    module = lib.polys.rings
    ring, x, y = module.ring("x,y", lib.QQ)
    assert [ring.index(v) for v in (None, 0, 1, -1, -2, x, y)] == [0, 0, 1, 0, 1, 0, 1]
    assert ring.is_element(x) and not ring.is_element(3)
    assert ring.index(True) is True and ring.index(False) is False
    for value in (2, -3, 2**100, -(2**100)):
        with pytest.raises(ValueError, match="invalid generator index:"):
            ring.index(value)
    for value in (x + y, "x"):
        with pytest.raises(ValueError, match="invalid generator:"):
            ring.index(value)
    empty = module.PolyRing("", lib.QQ)
    assert empty.index(None) == -1


@LIBS
def test_drop_generator_values_and_domain(lib):
    ring, x, y = lib.polys.rings.ring("x,y", lib.QQ)
    assert ring.drop(x).symbols == (lib.Symbol("y"),)
    assert ring.drop(y).symbols == (lib.Symbol("x"),)
    assert ring.drop(-1).symbols == (lib.Symbol("y"),)
    assert ring.drop(0, 0) == ring.drop(0)
    assert ring.drop() == ring
    assert ring.drop(0, 1) == ring.domain


@LIBS
def test_parent_slicing_values_and_domain(lib):
    parent, _, _ = lib.polys.rings.ring("x,y", lib.QQ)
    assert parent[0].symbols == (lib.Symbol("x"),)
    assert parent[1:].symbols == (lib.Symbol("y"),)
    assert parent[::-1].symbols == (lib.Symbol("y"), lib.Symbol("x"))
    assert parent[:0] == parent.domain


@LIBS
def test_to_ground_mathematical_values(lib):
    parent, _ = lib.polys.rings.ring("x", lib.QQ.poly_ring("t"))
    assert parent.to_ground() == parent.clone(domain=lib.QQ)
    with pytest.raises(ValueError, match="^QQ is not a composite domain$"):
        parent.to_ground().to_ground()


@pytest.mark.parametrize("method", ["add", "mul"])
def test_parent_reduction_matches_sympy(method):
    def run(lib):
        ring, x, y = lib.ring("x,y", lib.QQ)
        values = [x + 1, (y + 2, (x**2 for _ in range(2)))]
        return str(getattr(ring, method)(values)), str(getattr(ring, method)())

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("element", [False, True])
def test_drop_to_ground_matches_sympy(element):
    def run(lib):
        ring, x, y = lib.ring("x,y", lib.QQ)
        result = (x + y).drop_to_ground(y) if element else ring.drop_to_ground(y)
        parent = result.ring if element else result
        return str(result), str(parent.domain), tuple(map(str, parent.symbols))

    assert run(sympy_bela) == run(sympy)


def test_parent_generator_union_keeps_binding_order():
    ring, _, _ = sympy_bela.ring("b,a", sympy_bela.QQ)
    other, _ = sympy_bela.ring("z", sympy_bela.QQ)
    assert ring.compose(ring) == ring
    assert tuple(map(str, ring.compose(other).symbols)) == ("b", "a", "z")
    assert tuple(map(str, ring.add_gens(sympy_bela.symbols("z,b")).symbols)) == (
        "b",
        "a",
        "z",
    )
    assert ring.drop_to_ground(*ring.gens) == ring


@LIBS
@pytest.mark.parametrize("n", [0, 1, 2, 1.5])
def test_symmetric_poly_values_and_parent(lib, n):
    parent, x, y = lib.ring("symmetric_poly_x,symmetric_poly_y", lib.QQ)
    result = parent.symmetric_poly(n)
    expected = [parent.one, x + y, x * y][int(n)]
    assert result == expected
    assert result.ring is parent


# PolyElement views, ordering, degrees and coefficients.


@LIBS
def test_polynomial_views(lib):
    ring, x, y = lib.polys.rings.ring("x,y", lib.ZZ)
    polynomial = 2 * x**2 + 3 * y**3 - 1
    assert polynomial.terms() == [((2, 0), 2), ((0, 3), 3), ((0, 0), -1)]
    assert polynomial.coeffs() == [2, 3, -1]
    assert polynomial.monoms() == [(2, 0), (0, 3), (0, 0)]
    assert polynomial.leading_expv() == (2, 0)
    assert polynomial.sort_key() == (3, polynomial.terms())
    assert ring.zero.leading_expv() is None


@LIBS
@pytest.mark.parametrize("order", ["lex", "grlex", "grevlex"])
def test_leading_expv_per_order(lib, order):
    _ring, x, y = lib.polys.rings.ring("x,y", lib.ZZ, order=order)
    polynomial = -2 * x**2 + 3 * y**3
    assert polynomial.leading_expv() == ((2, 0) if order == "lex" else (0, 3))


@LIBS
@pytest.mark.parametrize("order", ["lex", "grlex", "grevlex"])
def test_ordering_matches_sort_key(lib, order):
    import operator

    _, x, y = lib.ring("x,y", lib.QQ, order=order)
    for a, b in ((x, y), (x + y, y + x), (-x, x), (x**2 + y, x + y**2)):
        for name in ("lt", "le", "gt", "ge"):
            function = getattr(operator, name)
            assert function(a, b) == function(a.sort_key(), b.sort_key())
        assert a == a.copy() and not (a != a.copy())  # noqa: SIM202 - check both richcmp slots
    assert lib.polys.rings.PolyElement.__lt__(x, object()) is NotImplemented


@LIBS
@pytest.mark.parametrize("name,expected", [("degree", (3, 2)), ("tail_degree", (1, 1))])
def test_degrees(lib, name, expected):
    ring, x, y = lib.ring("x,y", lib.ZZ)
    polynomial = 2 * x**3 * y + x * y**2
    method = getattr(polynomial, name)
    assert method(x) == expected[0]
    assert method(y) == expected[1]
    assert method(-1) == expected[0]
    assert getattr(ring.zero, name)() == float("-inf")
    with pytest.raises(ValueError):
        getattr(ring.zero, name)(lib.Symbol("z"))
    assert getattr(polynomial, name + "s")() == expected
    assert getattr(ring.zero, name + "s")() == (float("-inf"),) * 2
    assert getattr(ring.one, name + "s")() == (0, 0)


@LIBS
@pytest.mark.parametrize("order", ["lex", "grlex", "grevlex"])
def test_leading_monom_term_and_coeff(lib, order):
    ring, x, y = lib.ring("x,y", lib.QQ, order=order)
    polynomial = 3 * x**2 + 2 * y**3 - 1
    assert polynomial.leading_monom() == (x**2 if order == "lex" else y**3)
    assert polynomial.leading_term() == (3 * x**2 if order == "lex" else 2 * y**3)
    assert polynomial.coeff(x**2) == 3
    assert polynomial.coeff(y) == 0
    assert polynomial.coeff(1) == -1
    assert ring.zero.leading_monom() == ring.zero
    assert ring.zero.leading_term() == ring.zero
    for query in (x + y, 2 * x):
        with pytest.raises(ValueError, match="expected a monomial"):
            polynomial.coeff(query)


@LIBS
@pytest.mark.parametrize("method", ["leading_monom", "leading_term"])
def test_leading_results_shallow_copy(lib, method):
    import copy

    _ring, x, y = lib.ring("x,y", lib.QQ)
    source = 3 * x**2 + y
    value = getattr(source, method)()
    expected = x**2 if method == "leading_monom" else 3 * x**2
    assert value == expected
    duplicate = copy.copy(value)
    assert duplicate == expected
    duplicate[(0, 0)] = lib.QQ(7)
    assert value == expected
    assert source == 3 * x**2 + y


@LIBS
def test_leading_wide_exponent(lib):
    _ring, x = lib.ring("x", lib.ZZ)
    exponent = 2**40
    value = 3 * x**exponent + 2
    assert value.leading_monom() == x**exponent
    assert value.leading_term() == 3 * x**exponent


@LIBS
@pytest.mark.parametrize("key", [None, (-1,), (100,), ()])
def test_nonmatching_hashable_keys_return_domain_zero(lib, key):
    ring, _x = lib.polys.rings.ring("x", lib.QQ)
    assert ring.zero._get_coeff(key) == lib.QQ.zero


@LIBS
def test_coeff_wrt_keeps_parent_and_other_variables(lib):
    parent, x, y = lib.ring("coeff_wrt_x,coeff_wrt_y", lib.QQ)
    result = (3 * x**2 * y + y**3).coeff_wrt(x, 2)
    assert result == 3 * y
    assert result.ring is parent
    assert x.coeff_wrt(x, -1) == parent.zero


@LIBS
def test_clear_denoms_and_almosteq(lib):
    ring, x = lib.polys.rings.ring("x", lib.QQ)
    value = x / 2 + ring.domain(1, 3)
    assert value._check() is None  # SymPy-private helper
    common, scaled = value.clear_denoms()
    assert common == 6 and scaled == 3 * x + 2
    assert value.almosteq(x / 2 + ring.domain(1, 3)) is True
    assert value.almosteq(x / 2 + 1) is False


PROPERTIES = [
    "is_generator",
    "is_ground",
    "is_monomial",
    "is_term",
    "is_negative",
    "is_positive",
    "is_nonnegative",
    "is_nonpositive",
    "is_zero",
    "is_one",
    "is_monic",
    "is_primitive",
    "is_linear",
    "is_quadratic",
    "is_squarefree",
    "is_irreducible",
    "is_cyclotomic",
    "LC",
    "LM",
    "LT",
]


@pytest.mark.parametrize("name", PROPERTIES)
@pytest.mark.parametrize("source", ["0", "1", "x", "-2*x + 3", "x**2 - 1"])
def test_reference_properties(source, name):
    def observed(lib):
        ring, _x = lib.polys.rings.ring("x", lib.QQ)
        obj = ring.from_expr(lib.sympify(source))
        try:
            return str(getattr(obj, name))
        except Exception as exc:  # noqa: BLE001 - compare the exact public outcome
            return type(exc).__name__, str(exc)

    assert observed(sympy_bela) == observed(sympy)


@pytest.mark.parametrize("name", ["is_squarefree", "is_irreducible", "is_cyclotomic"])
@pytest.mark.parametrize("value", ["0", "1", "x", "x**2-1", "x**2+1", "(x-1)**2"])
def test_predicate_getters_match_sympy(name, value):
    ring, _ = sympy_bela.ring("x", sympy_bela.QQ)
    reference, _ = sympy.ring("x", sympy.QQ)
    p = ring.from_expr(sympy_bela.sympify(value))
    expected = getattr(reference.from_expr(sympy.sympify(value)), name)
    assert getattr(p, name) == expected


def test_sparse_string_precedence_for_nested_coefficients():
    def signature(lib):
        inner, t = lib.ring("t", lib.ZZ)
        _, x = lib.ring("x", inner)
        values = [(t + 1) * x + t, (-t - 1) * x**2 + 1, t * x + 1]
        return [(type(p).__name__, str(p), repr(p), lib.srepr(p)) for p in values]

    assert signature(sympy_bela) == signature(sympy)


# PolyElement arithmetic and division.


@LIBS
def test_subtraction_values_scalar_directions_and_parent(lib):
    parent, x, y = lib.ring("subtract_x,subtract_y", lib.QQ)
    f = x + y
    result = f - x
    assert result == y and result.ring is parent
    assert f == x + y
    assert f - 7 == x + y - 7
    assert 7 - f == -x - y + 7
    assert f - f == parent.zero


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("formula", ["0", "6", "6*x**2 + 4*y - 2", "-3*x + y"])
def test_ground_operations_match_sympy(domain, formula):
    def results(lib):
        ring, _x, _y = lib.ring("x,y", getattr(lib, domain))
        f = ring.from_expr(lib.sympify(formula))
        g = ring.from_expr(lib.sympify("10*x + 20*y"))
        output = [str(-f), str(f.monic()), str(f.primitive()), str(f.extract_ground(g))]
        for scalar in [0, 1, -2, 3]:
            output.append(str(f.mul_ground(scalar)))
            try:
                output.append(str(f.quo_ground(scalar)))
            except ZeroDivisionError as error:
                output.append((type(error).__name__, str(error)))
        return output

    assert results(sympy_bela) == results(sympy)


@LIBS
def test_ground_shortcuts(lib):
    ring, x = lib.ring("x", lib.ZZ)
    zero = ring.zero
    assert zero.monic() == zero
    assert zero.primitive()[1] == zero
    assert zero.quo_ground(2) == zero
    assert x.quo_ground(1) == x
    f, g = x + 1, 2 * x + 3
    _content, a, b = f.extract_ground(g)
    assert a == f and b == g
    with pytest.raises(ZeroDivisionError, match="polynomial division"):
        zero.quo_ground(0)


@LIBS
def test_ground_operations_wide_exponent(lib):
    _ring, x = lib.ring("x", lib.ZZ)
    f = 6 * x ** (2**40) + 4
    assert -f == -6 * x ** (2**40) - 4
    assert f.mul_ground(3) == 18 * x ** (2**40) + 12
    assert f.quo_ground(2) == 3 * x ** (2**40) + 2


@LIBS
def test_mul_term_values_and_parent(lib):
    parent, x = lib.ring("term_x", lib.QQ)
    result = x.mul_term(((2,), lib.QQ(3)))
    assert result.ring is parent
    assert result == 3 * x**3
    assert x.mul_term(((0,), lib.QQ(2))) == 2 * x
    assert parent.zero.mul_term((object(), object())) == parent.zero


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(
    "monomial,coefficient", [((1,), 2), ((0,), 2), ((4,), 2), ((1,), 0)]
)
def test_term_quotient_matches_sympy(domain, monomial, coefficient):
    def run(lib):
        _, x = lib.ring("x", getattr(lib, domain))
        try:
            return str((2 * x**3 + 6 * x + 1).quo_term((monomial, coefficient)))
        except Exception as error:  # noqa: BLE001 - compare the exact public outcome
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


@LIBS
def test_division_slots_values_and_zero(lib):
    parent, x = lib.ring("division_slot_x", lib.QQ)
    f = x**2 - 1
    g = x - 1
    assert f / g == x + 1
    assert f // g == x + 1
    assert f % g == parent.zero
    assert divmod(f, g) == (x + 1, parent.zero)
    assert 6 / parent(2) == parent(3)
    assert 6 // parent(2) == parent(3)
    assert 6 % parent(2) == parent.zero
    assert divmod(6, parent(2)) == (parent(3), parent.zero)
    for method in ["__truediv__", "__floordiv__", "__mod__", "__divmod__"]:
        with pytest.raises(ZeroDivisionError, match="polynomial division"):
            getattr(f, method)(0)
    for method in ["__rtruediv__", "__rfloordiv__", "__rmod__", "__rdivmod__"]:
        assert getattr(x, method)(2 * x) is NotImplemented


def test_failed_exact_division_prints_sparse_operands_exactly():
    def signature(lib):
        _, x, y = lib.ring("x,y", lib.QQ)
        numerator = x**2 + 2 * x * y + lib.QQ(1, 3)
        denominator = x - y
        with pytest.raises(lib.ExactQuotientFailed) as caught:
            numerator / denominator
        error = caught.value
        return (
            type(error).__name__,
            str(error),
            lib.srepr(numerator),
            lib.srepr(denominator),
        )

    assert signature(sympy_bela) == signature(sympy)


@pytest.mark.parametrize("name", ["div", "rem", "quo", "exquo"])
@pytest.mark.parametrize("kind", ["int", "none", "integer_list", "mixed_list"])
def test_division_rejects_non_polynomial_arguments(name, kind):
    _, x = sympy_bela.ring("x", sympy_bela.QQ)
    p = x * x + 1
    value = {"int": 1, "none": None, "integer_list": [1], "mixed_list": [x, 1]}[kind]
    with pytest.raises(TypeError):
        getattr(p, name)(value)


@pytest.mark.parametrize("exponent", [2**63 - 1, 2**63])
@LIBS
def test_sparse_division_on_both_sides_of_machine_bound(lib, exponent):
    ring, x = lib.ring("division_bound_x", lib.ZZ)
    f = ring({(exponent,): 3})
    expected = ring({(exponent - 1,): 3})
    q, r = divmod(f, x)
    assert q == expected and r == ring.zero
    assert q.ring is ring and r.ring is ring
    assert f / x == expected


@LIBS
def test_pseudo_division_values_and_parent(lib):
    parent, x, y = lib.ring("pseudo_value_x,pseudo_value_y", lib.ZZ)
    f, g = x**2 + x * y, 2 * x + 2 * y
    assert f.pdiv(g) == (2 * x, parent.zero)
    assert f.pquo(g) == 2 * x
    assert f.pexquo(g) == 2 * x
    assert f.prem(g) == parent.zero
    h = 2 * x + 2
    q, r = f.pdiv(h)
    assert q == 2 * x + 2 * y - 2
    assert r == -4 * y + 4
    assert q.ring is parent and r.ring is parent
    with pytest.raises(lib.ExactQuotientFailed):
        f.pexquo(h)
    with pytest.raises(ZeroDivisionError, match="polynomial division"):
        f.prem(parent.zero)


@LIBS
def test_pseudo_division_low_degree_keeps_integer_quotient(lib):
    _, x, y = lib.ring("pseudo_low_x,pseudo_low_y", lib.ZZ)
    assert x.prem(y**2, y) == x
    q, r = x.pdiv(y**2, y)
    assert type(q) is int and q == 1
    assert r == x


@LIBS
def test_subresultants_keep_original_prefix_and_zero_special_cases(lib):
    parent, x, y = lib.ring("subres_x,subres_y", lib.ZZ)
    f, g = x**2 * y + x * y, x + y
    result = f.subresultants(g)
    assert result == [f, g, y**3 - y**2]
    assert result[2].ring is parent
    zero = parent.zero
    result = zero.subresultants(f)
    assert result[0] == f and result[1] == 1
    assert zero.subresultants(zero) == [0, 0]


def test_subresultant_dialect_on_both_generator_orders():
    def snapshot(lib):
        parent, x, y = lib.ring("x,y", lib.ZZ)
        f, g = x**2 * y + x * y, x + y
        outputs = [f.subresultants(g, variable) for variable in (x, y)]
        for output in outputs:
            assert output[0] == f and output[1] == g
            assert all(value.ring is parent for value in output)
        return [
            [(type(value).__name__, str(value), lib.srepr(value)) for value in output]
            for output in outputs
        ]

    assert snapshot(sympy_bela) == snapshot(sympy)


@LIBS
def test_monomial_cofactors(lib):
    ring, x = lib.polys.rings.ring("x", lib.ZZ)
    f = ring({(2,): lib.ZZ(2)})
    g = ring({(3,): lib.ZZ(4), (2,): lib.ZZ(6)})
    assert f.cofactors(g) == (2 * x**2, ring.one, 2 * x + 3)


# PolyElement transformations: calls, substitution, deflation, rings.


@LIBS
def test_polynomial_call_preserves_partial_and_scalar_values(lib):
    _, x, y = lib.polys.rings.ring("call_value_x,call_value_y", lib.QQ)
    polynomial = x + y
    assert str(polynomial(2)) == "call_value_y + 2"
    assert polynomial(2, 3) == lib.QQ(5)
    with pytest.raises(
        ValueError, match="expected at least 1 and at most 2 values, got 0"
    ):
        polynomial()


@LIBS
def test_evaluation_and_substitution_results_and_parent(lib):
    parent, x, y = lib.ring("evaluation_x,evaluation_y", lib.QQ)
    f = x + y
    assert str(f.evaluate(x, 2)) == "evaluation_y + 2"
    assert f.evaluate([(x, 2), (y, 3)]) == lib.QQ(5)
    substituted = f.subs(x, 2)
    assert substituted.ring is parent
    assert str(substituted) == "evaluation_y + 2"
    with pytest.raises(IndexError):
        f.evaluate([])


@LIBS
def test_composition_replacements_and_parent(lib):
    parent, x, y = lib.ring("compose_x,compose_y", lib.QQ)
    f = x + 2 * y
    result = f.compose(x, y)
    assert result == 3 * y and result.ring is parent
    assert f.compose([(x, y), (y, x)]) == y + 2 * x
    assert f.compose({y: x, x: y}) == y + 2 * x
    assert f.compose([(x, y), (x, 1)]) == 3 * y


@LIBS
def test_polynomial_diff_values_and_parent(lib):
    parent, x, y = lib.ring("diff_x,diff_y", lib.QQ)
    result = (x**2 * y + y**3).diff(x)
    assert result == 2 * x * y
    assert result.ring is parent
    assert parent.one.diff(x) == parent.zero


@LIBS
def test_symmetrize_values_and_parent(lib):
    parent, x, y = lib.ring("symmetrize_x,symmetrize_y", lib.QQ)
    for kind, f in (
        ("symmetric", x**2 + y**2),
        ("remainder", x**2 - y**2),
        ("zero", parent.zero),
    ):
        symmetric, remainder, mapping = f.symmetrize()
        assert symmetric.compose(mapping) + remainder == f
        assert symmetric.ring is parent and remainder.ring is parent
        assert all(a.ring is parent and b.ring is parent for a, b in mapping)
        assert bool(remainder) == (kind == "remainder")


@LIBS
@pytest.mark.parametrize("symbols", ["x", "x,y"])
def test_variadic_deflation_values_and_input_immutability(lib, symbols):
    ring, *gens = lib.polys.rings.ring(symbols, lib.ZZ)
    x, y = gens[0], gens[-1]
    f, g, h = x**6 + y**12, x**9, y**15
    original = [p.copy() for p in (f, g, h)]
    divisors, result = f.deflate(g, h)
    assert divisors == (3,) * len(gens)
    assert result == [x**2 + y**4, x**3, y**5]
    assert [f, g, h] == original
    assert ring.zero.deflate(ring.zero) == ((1,) * len(gens), [ring.zero, ring.zero])
    divisors, result = f.deflate()
    assert len(result) == 1
    assert result[0].inflate(divisors) == f


@pytest.mark.parametrize("value", [3, [], object()])
def test_deflate_rejects_non_polynomials(value):
    _, x = r_rings.ring("x", sympy_bela.ZZ)
    with pytest.raises(TypeError):
        x.deflate(value)


@LIBS
def test_inflation_values_and_truncated_multipliers(lib):
    _, x, y = lib.polys.rings.ring("x,y", lib.QQ)
    value = x**2 + 3 * y**3
    assert value.inflate([2, 3]) == x**4 + 3 * y**9
    assert value.inflate([1, 1]) == value
    assert value.inflate([2, 3, 4]) == x**4 + 3 * y**9
    assert value == x**2 + 3 * y**3


@pytest.mark.parametrize(
    "argument,error",
    [
        ([-1], OverflowError),
        ([1.0], TypeError),
        (None, TypeError),
        ([2**70], OverflowError),
        ("2", TypeError),
    ],
)
def test_inflate_rejects_invalid_multipliers(argument, error):
    _, x = r_rings.ring("x", sympy_bela.ZZ)
    with pytest.raises(error):
        x.inflate(argument)


@LIBS
def test_element_drop_preserves_values_and_univariate_ground_results(lib):
    _, x, y = lib.ring("element_drop_x,element_drop_y", lib.QQ)
    result = y.drop(x)
    assert str(result) == "element_drop_y"
    assert result.ring.ngens == 1
    with pytest.raises(ValueError, match="Cannot drop element_drop_x"):
        x.drop(x)
    parent, t = lib.ring("element_drop_t", lib.QQ)
    assert parent.one.drop(t) == lib.QQ.one


@LIBS
def test_set_ring_reorders_enlarges_and_drops(lib):
    module = lib.polys.rings
    ring, x, y = module.ring("x,y", lib.ZZ)
    value = x**2 + 3 * y
    assert value.set_ring(ring) == value
    target, a, b = module.ring("y,x", lib.QQ)
    assert value.set_ring(target) == b**2 + 3 * a
    enlarged, a, b, _ = module.ring("y,x,z", lib.QQ)
    assert value.set_ring(enlarged) == b**2 + 3 * a
    smaller, a = module.ring("x", lib.QQ)
    assert (x**2).set_ring(smaller) == a**2
    with pytest.raises(
        lib.polys.polyerrors.GeneratorsError, match="unable to drop generators"
    ):
        value.set_ring(smaller)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize(
    "method,message",
    [
        ("decompose", "polynomial decomposition"),
        ("shift", "shift: use shift_list instead"),
        ("sturm", "sturm sequence"),
    ],
)
def test_multivariate_only_univariate_methods_raise(lib, method, message):
    errors = importlib.import_module(lib.__name__ + ".polys.polyerrors")
    _, x, y = lib.ring("x,y", lib.ZZ)
    args = (1,) if method == "shift" else ()
    with pytest.raises(errors.MultivariatePolynomialError) as error:
        getattr(x + y, method)(*args)
    assert error.value.args == (message,)


@pytest.mark.parametrize("polynomial", [[1.5, 2.5], [-0.25, 0, -0.125], [1.5, 0, 2.5]])
def test_dense_ring_coercion_uses_dictionary_insertion_order(polynomial):
    def run(module):
        parent, _ = importlib.import_module(module.__name__ + ".polys.rings").ring(
            "x", module.ZZ
        )
        try:
            return "ok", str(parent.from_dense(polynomial))
        except Exception as error:  # noqa: BLE001 - compare public exception protocols
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
