"""FracField and FracElement (``polys.fields``) behaviour, against SymPy."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy import EXRAW, S, symbols


def test_fracfield_from_expr_exraw_does_not_recurse():
    s = symbols("s")
    domain = EXRAW.frac_field(s)
    assert domain.field.from_expr(S.One) == domain.field.one
    assert domain.from_sympy(S.One) == domain.one
    assert domain.field.from_expr(s + 1).as_expr() == s + 1


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"])
def test_actual_ground_conversion_matches_live_sympy(domain):
    answers = []
    for lib in (sympy, sympy_bela):
        field, x = lib.field("x", domain)
        results = []
        for formula in ("3", "2/3", "sqrt(2)", "t"):
            value = lib.sympify(formula)
            status, n, d = x._extract_ground(value)
            if status == 1:
                n = field.domain.to_sympy(n)
            elif status == -1:
                associated = field.domain.get_field()
                n = associated.to_sympy(associated.convert(n))
                d = associated.to_sympy(associated.convert(d))
            results.append((status, str(n), str(d)))
        answers.append(results)
    assert answers[0] == answers[1]


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize(
    ("field", "ring", "formula"),
    [("QQ", "ZZ", "2/3"), ("QQ_I", "ZZ_I", "2/3+4*I/5"), ("QQ(x)", "QQ[x]", "x/(x+1)")],
)
def test_field_components_have_source_ring_container(lib, field, ring, formula):
    Domain = importlib.import_module(lib.__name__ + ".polys.polyoptions").Domain
    field, ring = Domain.preprocess(field), Domain.preprocess(ring)
    value = field.from_sympy(lib.sympify(formula))
    for method in ("numer", "denom"):
        part = getattr(field, method)(value)
        assert ring.of_type(part)
        assert not field.of_type(part)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF(7)", "QQ<sqrt(2)>"])
def test_actual_fields_and_component_aliases(lib, domain):
    module = importlib.import_module(lib.__name__ + ".polys.fields")
    field, x, y = module.field("x,y", domain)
    f = (x + 1) / (y + 1)
    args = f.__getnewargs__()
    assert args[0] is f.field and args[1] is f.numer and args[2] is f.denom
    assert f.sort_key() == (f.denom.sort_key(), f.numer.sort_key())
    for name in ("__lt__", "__le__", "__gt__", "__ge__"):
        assert getattr(f, name)(1) is NotImplemented
    assert (f < f) is False  # noqa: PLR0124 -- exercise the slot
    assert (f <= f) is True  # noqa: PLR0124 -- exercise the slot
    assert (f > f) is False  # noqa: PLR0124 -- exercise the slot
    assert (f >= f) is True  # noqa: PLR0124 -- exercise the slot
    args[1][field.ring.zero_monom] = 3
    assert f.numer[field.ring.zero_monom] == 3


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_ground_new_preserves_the_integer_field_and_associated_denominator(backend):
    api = import_compat(backend)
    parent, _ = api.field("x", api.ZZ)
    value = parent.ground_new(api.Rational(1, 2))
    assert value.field is parent
    assert value.numer.ring is parent.ring
    assert value.denom.ring is parent.ring
    assert value.numer == 1
    assert value.denom == 2


@pytest.mark.parametrize("backend", ["sympy", "sympy_bela"])
def test_fraction_derivative_quotient_rule_and_parent(backend):
    api = import_compat(backend)
    parent, x = api.field("frac_derivative_x", api.QQ)
    result = (x / (x + 1)).diff(x)
    assert result == 1 / (x + 1) ** 2
    assert result.field is parent


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
@pytest.mark.parametrize("wide", [False, True])
def test_fraction_hash_is_stable_and_usable_as_a_mapping_key(lib, wide):
    if wide:
        # Use the existing arbitrary-exponent coefficient construction route;
        # the retained field.raw_new adapter only accepts machine-word input.
        construct_domain = importlib.import_module(
            lib.__name__ + ".polys.constructor"
        ).construct_domain
        x = lib.Symbol("x")
        _, (value,) = construct_domain([x ** (2**65 + 7)], field=True)
    else:
        _, x = lib.field("x", lib.QQ)
        value = (x + 1) / (x - 1)
    rebuilt = value.copy()
    assert rebuilt == value
    assert isinstance(hash(value), int)
    assert hash(value) == hash(rebuilt)
    marker = object()
    assert {value: marker}[rebuilt] is marker


def test_field_index_signature_matches_sympy():
    ours = importlib.import_module("sympy_bela.sympy.polys.fields").FracField.index
    theirs = importlib.import_module("sympy.polys.fields").FracField.index
    assert str(inspect.signature(ours)) == str(inspect.signature(theirs))


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_field_generator_values_and_conversion_failures(lib):
    module = importlib.import_module(lib.__name__ + ".polys.fields")
    field, x, y = module.field("x,y", lib.QQ)
    assert field.index(x) == 0
    assert field.index(y) == 1
    with pytest.raises(ValueError, match="f.denom should be 1"):
        field.index(1 / x)
    with pytest.raises(ValueError, match="invalid generator"):
        field.index(x + y)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_fraction_substitution_consumes_replacements_in_order(lib):
    field, x, y = importlib.import_module(lib.__name__ + ".polys.fields").field(
        "x,y", lib.QQ
    )
    value = (x + 1) / (y + 1)

    class Replacements(list):
        def __iter__(self):
            yield x, lib.QQ(2)
            yield y, lib.QQ(3)

    assert value.subs(Replacements()) == field(lib.QQ(3, 4))
    assert value.subs(x, lib.QQ(2)) == field(3) / (y + 1)
    smaller, remaining = importlib.import_module(lib.__name__ + ".polys.fields").field(
        "y", lib.QQ
    )
    assert value.evaluate(x, lib.QQ(2)) == smaller(3) / (remaining + 1)


@pytest.mark.parametrize(
    "make_pairs,error,message",
    [
        (lambda x: [[x, 2]], TypeError, "'list' object is not an instance of 'tuple'"),
        (
            lambda x: [(x,)],
            ValueError,
            "expected tuple of length 2, but got tuple of length 1",
        ),
        (
            lambda x: [(x, 2, 3)],
            ValueError,
            "expected tuple of length 2, but got tuple of length 3",
        ),
        (lambda x: [3], TypeError, "'int' object is not an instance of 'tuple'"),
    ],
)
def test_fraction_substitution_retains_binding_decode_errors(
    make_pairs, error, message
):
    # These are the installed CPP baseline's decoding errors, not SymPy's
    # more general iterable-unpacking policy.
    _, x = importlib.import_module("sympy_bela.sympy.polys.fields").field("x", sympy_bela.QQ)
    with pytest.raises(error) as caught:
        (x + 1).subs(make_pairs(x))
    assert str(caught.value) == message


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_field_rebuild_handles_power_and_reciprocal_generators(backend):
    api = import_compat(backend)
    symbol = api.Symbol("expr_power_t")
    field, root = api.field([api.sqrt(symbol)], api.QQ)
    assert field.from_expr(symbol ** api.Rational(3, 2)) == root**3
    reciprocal, inverse = api.field([1 / symbol], api.QQ)
    assert reciprocal.from_expr(symbol) == 1 / inverse


@pytest.mark.parametrize("backend", ["sympy_bela", "sympy"])
def test_field_rebuild_uses_the_associated_field_for_ground_fractions(backend):
    api = import_compat(backend)
    field, _ = api.field("expr_associated_x", api.ZZ)
    result = field.from_expr(api.Rational(1, 2))
    assert result.field == field
    assert result.numer == 1
    assert result.denom == 2
