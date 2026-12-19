"""Shared quantity mapping and registry setters compared against SymPy."""

import importlib
import inspect
from typing import ClassVar

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(M, code):
    d = importlib.import_module(M.__name__ + ".physics.units.dimensions")
    Q = importlib.import_module(M.__name__ + ".physics.units.quantities").Quantity
    kilo = importlib.import_module(M.__name__ + ".physics.units.prefixes").kilo
    mapper = d._QuantityMapper()
    q = Q("mapper_unit")
    other = Q("mapper_other")
    length = d.Dimension("length", "L")
    fields = [
        "_quantity_scale_factors_global",
        "_quantity_dimensional_equivalence_map_global",
        "_quantity_dimension_global",
    ]
    saved = {key: getattr(d._QuantityMapper, key).copy() for key in fields}
    scope = {
        "M": M,
        "D": d.Dimension,
        "DS": d.DimensionSystem,
        "mapper": mapper,
        "q": q,
        "other": other,
        "length": length,
        "kilo": kilo,
    }
    try:
        try:
            exec(code, scope)  # noqa: S102 - fixed oracle fixtures
            value = scope["result"]
        except (TypeError, ValueError, AttributeError) as error:
            return type(error).__name__, str(error)

        def normalize(v):
            if isinstance(v, dict):
                return sorted((normalize(k), normalize(i)) for k, i in v.items())
            if isinstance(v, (tuple, list)):
                return tuple(normalize(i) for i in v)
            if not hasattr(v, "args"):
                return type(v).__name__, repr(v)
            return M.srepr(v), str(v), M.latex(v), type(v).__name__

        return normalize(value)
    finally:
        for key, old in saved.items():
            target = getattr(d._QuantityMapper, key)
            target.clear()
            target.update(old)


@pytest.mark.parametrize(
    "code",
    [
        "result=mapper.get_quantity_dimension(q)",
        "result=mapper.get_quantity_dimension(1)",
        "result=mapper.get_quantity_scale_factor(q)",
        "mapper.set_quantity_dimension(q,length);result=mapper.get_quantity_dimension(q)",
        "mapper.set_quantity_dimension(q,1);result=mapper.get_quantity_dimension(q)",
        "mapper.set_quantity_dimension(q,2);result=None",
        "mapper.set_quantity_dimension(q,0);result=None",
        "mapper.set_quantity_dimension(q,None);result=None",
        'mapper.set_quantity_dimension(q,"z");result=None',
        "mapper.set_quantity_dimension(q,M.Float(1));result=None",
        "q.set_global_dimension(length);result=mapper.get_quantity_dimension(q)",
        "q.set_global_dimension(1);result=mapper.get_quantity_dimension(q)",
        'q.set_global_dimension(length);mapper.set_quantity_dimension(q,D("time"));result=mapper.get_quantity_dimension(q)',
        "mapper.set_quantity_scale_factor(q,kilo);result=mapper.get_quantity_scale_factor(q)",
        "mapper.set_quantity_scale_factor(other,2);mapper.set_quantity_scale_factor(q,3*other);result=mapper.get_quantity_scale_factor(q)",
        "other.set_global_dimension(length);q.set_global_relative_scale_factor(kilo,other);result=(mapper.get_quantity_dimension(q),mapper.get_quantity_scale_factor(q),q.is_prefixed)",
        "q.set_global_relative_scale_factor(2*kilo,other);result=(mapper.get_quantity_scale_factor(q),q.is_prefixed)",
        "q.set_global_relative_scale_factor(2,other);other.set_global_relative_scale_factor(3,1);result=mapper.get_quantity_scale_factor(q)",
        "q.set_global_relative_scale_factor(2,other);mapper.set_quantity_scale_factor(q,7);result=mapper.get_quantity_scale_factor(q)",
        "mapper=DS([length]);mapper.set_quantity_dimension(q,length);mapper.set_quantity_scale_factor(q,2);result=(mapper.get_quantity_dimension(q),mapper.get_quantity_scale_factor(q))",
        'mapper=DS([length]);mapper.set_quantity_dimension(q,length);mapper.set_quantity_scale_factor(q,2);new=mapper.extend([D("time")]);result=(new.get_quantity_dimension(q),new.get_quantity_scale_factor(q))',
    ],
)
def test_quantity_mapper_matches_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)


def mapper_class(lib):
    return importlib.import_module(
        f"{lib.__name__}.physics.units.dimensions"
    )._QuantityMapper


def test_mapper_signatures():
    for name in (
        "__init__",
        "set_quantity_dimension",
        "set_quantity_scale_factor",
        "get_quantity_dimension",
        "get_quantity_scale_factor",
    ):
        assert str(inspect.signature(getattr(mapper_class(sympy_bela), name))) == str(
            inspect.signature(getattr(mapper_class(sympy), name))
        )


def test_dimension_and_scale_and_ignored_constructor_arguments():
    def run(lib):
        units = importlib.import_module(f"{lib.__name__}.physics.units")
        owner = mapper_class(lib)(object(), unused=object())
        owner.set_quantity_dimension("q", 1)
        owner.set_quantity_scale_factor("q", 2 * units.meter)
        return (
            str(owner.get_quantity_dimension("q")),
            str(owner.get_quantity_scale_factor("q")),
            owner.get_quantity_scale_factor("unknown") == 1,
        )

    assert run(sympy_bela) == run(sympy)


def test_global_maps_recursive_dispatch_and_equivalence():
    def run(lib):
        events = []

        class Subclass(mapper_class(lib)):
            _quantity_dimension_global: ClassVar = {"global": 12}
            _quantity_dimensional_equivalence_map_global: ClassVar = {
                "dependent": lib.Symbol("a")
            }
            _quantity_scale_factors_global: ClassVar = {"scaled": (3, "local")}

            def get_dimensional_expr(self, value):
                events.append(str(value))
                return lib.Symbol("b")

        owner = Subclass()
        owner._quantity_scale_factors["local"] = 4
        return (
            owner.get_quantity_dimension("global"),
            str(owner.get_quantity_dimension("dependent")),
            owner.get_quantity_scale_factor("scaled"),
            events,
        )

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("value", [(), (2,), (2, "r", 4), 1, None])
def test_malformed_global_scale_unpacking(value):
    def run(lib):
        class Subclass(mapper_class(lib)):
            _quantity_scale_factors_global: ClassVar = {"q": value}

        try:
            Subclass().get_quantity_scale_factor("q")
        except Exception as error:  # noqa: BLE001 - exact Source error comparison
            return type(error).__name__, str(error)
        return "ok"

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("case", range(6))
def test_composite_si_scales(case):
    from sympy_bela.sympy.physics.units import kilogram, kilometer
    from sympy_bela.sympy.physics.units.systems import SI

    S = sympy_bela
    x = S.Symbol("x")
    expression, expected = [
        (kilometer * kilogram, S.Integer(10) ** 6),
        (kilometer**2, S.Integer(10) ** 6),
        (kilometer**-2, S.Rational(1, 10**6)),
        (2 * kilometer**2, S.Integer(10) ** 6),
        (kilometer**x, S.Integer(1000) ** x),
        (S.sqrt(kilometer), 10 * S.sqrt(10)),
    ][case]
    assert SI.get_quantity_scale_factor(expression) == expected


def test_composite_scale_preserves_dynamic_metadata_dispatch():
    a, b = sympy_bela.symbols("a b")
    _QuantityMapper = mapper_class(sympy_bela)

    class Mapper(_QuantityMapper):
        def get_quantity_scale_factor(self, unit):
            if unit == a**2:
                return 11
            if unit == a:
                return 7
            if unit == b:
                return 13
            return super().get_quantity_scale_factor(unit)

    assert Mapper().get_quantity_scale_factor(a**2 * b) == 143


def test_composite_scale_propagates_metadata_errors():
    a, b = sympy_bela.symbols("a b")
    _QuantityMapper = mapper_class(sympy_bela)
    failure = LookupError("unit metadata failed")

    class Mapper(_QuantityMapper):
        def get_quantity_scale_factor(self, unit):
            if unit == a:
                raise failure
            return super().get_quantity_scale_factor(unit)

    with pytest.raises(LookupError) as caught:
        Mapper().get_quantity_scale_factor(a * b)
    assert caught.value is failure
