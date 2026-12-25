"""UnitSystem configuration, native dimensional computations and quantity
dimension, scale factor and dimensional-expression queries."""

import importlib
import subprocess
import sys
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import Symbol, cos
from sympy_bela.sympy.physics.units import (
    Dimension,
    DimensionSystem,
    Quantity,
    UnitSystem,
)


def run(M, code):
    d = importlib.import_module(M.__name__ + ".physics.units.dimensions")
    Q = importlib.import_module(M.__name__ + ".physics.units.quantities").Quantity
    US = importlib.import_module(M.__name__ + ".physics.units.unitsystem").UnitSystem
    saved = US._unit_systems.copy()
    US._unit_systems.clear()
    l, t = d.Dimension("length", "L"), d.Dimension("time", "T")
    q, r = Q("unit_length", "u"), Q("unit_time", "v")
    ds = d.DimensionSystem([l, t])
    sys = US((q, r), name="TEST", dimension_system=ds)
    US._unit_systems["SI"] = sys
    ds.set_quantity_dimension(q, l)
    ds.set_quantity_dimension(r, t)
    ds.set_quantity_scale_factor(q, 2)
    ds.set_quantity_scale_factor(r, 3)
    scope = {
        "M": M,
        "US": US,
        "DS": d.DimensionSystem,
        "D": d.Dimension,
        "Q": Q,
        "sys": sys,
        "ds": ds,
        "l": l,
        "t": t,
        "q": q,
        "r": r,
        "x": M.Symbol("x"),
    }
    try:
        try:
            value = eval(code, scope)
        except (TypeError, ValueError, AttributeError, KeyError) as error:
            return type(error).__name__, str(error)

        def normalize(v):
            if isinstance(v, dict):
                return sorted((normalize(k), normalize(i)) for k, i in v.items())
            if isinstance(v, (set, frozenset)):
                return type(v).__name__, sorted(normalize(i) for i in v)
            if isinstance(v, (tuple, list)):
                return tuple(normalize(i) for i in v)
            if not hasattr(v, "args"):
                return type(v).__name__, str(v), repr(v)
            return M.srepr(v), str(v), M.latex(v), M.pretty(v), type(v).__name__

        return normalize(value)
    finally:
        US._unit_systems.clear()
        US._unit_systems.update(saved)


@pytest.mark.parametrize(
    "code",
    [
        "sys._collect_factor_and_dimension(2)",
        "sys._collect_factor_and_dimension('x')",
        "sys.get_dimensional_expr('x')",
        "US([q])._collect_factor_and_dimension(M.Integer(2))",
        "US([q])._collect_factor_and_dimension(q)",
        "US([q])._collect_factor_and_dimension(q**2)",
        "sys",
        "US([q])",
        "US([q],dimension_system=ds)",
        "(sys.name,sys.descr,sys.dim,sys.is_consistent,sys.derived_units,sys.get_dimension_system())",
        "US.get_unit_system(sys)",
        'US.get_unit_system("TEST")',
        "US.get_default_unit_system()",
        'US.get_unit_system("missing")',
        "sys.get_quantity_dimension(q)",
        "sys.get_quantity_scale_factor(q)",
        "(q.dimension,q.scale_factor,r.dimension,r.scale_factor)",
        'sys.extend([Q("third")])',
        "sys.get_units_non_prefixed()",
        "sys.get_dimensional_expr(q)",
        "sys.get_dimensional_expr(q/r)",
        "sys.get_dimensional_expr(q+r)",
        "sys.get_dimensional_expr(M.sin(q))",
        "sys.get_dimensional_expr(M.sin(x))",
        "sys.get_dimensional_expr(M.Derivative(q,r,evaluate=False))",
        "sys.get_dimensional_expr(x)",
        "sys.get_dimensional_expr(l)",
        "sys._collect_factor_and_dimension(q)",
        "sys._collect_factor_and_dimension(q/r)",
        "sys._collect_factor_and_dimension(2*q)",
        "sys._collect_factor_and_dimension(q**x)",
        "sys._collect_factor_and_dimension(q+r)",
        "sys._collect_factor_and_dimension(q+q**2)",
        "sys._collect_factor_and_dimension(M.sin(q))",
        'sys._collect_factor_and_dimension(M.Function("f")(q,r))',
        'sys._collect_factor_and_dimension(M.Function("f")(q,r)*q)',
        "sys._collect_factor_and_dimension(M.Derivative(q,r,evaluate=False))",
        "sys._collect_factor_and_dimension(l)",
        "sys._collect_factor_and_dimension(x)",
        "sys._collect_factor_and_dimension(q**r)",
    ],
)
def test_unit_system_matches_sympy(code):
    # PR #30133 deliberately replaces malformed tuples/unpack errors with a
    # dimensional consistency error. Keep BOTH old inputs and the full literal
    # 1.14 observations; no generic normalization/masking of the changed result.
    old_function = (
        (
            "Function('f')(Integer(2), Integer(3))",
            "f(2, 3)",
            r"f{\left(2,3 \right)}",
            "f(2, 3)",
            "f",
        ),
        (
            "Dimension(Symbol('length'))",
            "Dimension(length, L)",
            r"\operatorname{Dimension}\left(length\right)",
            "Dimension(length, L)",
            "Dimension",
        ),
        (
            "Dimension(Symbol('time'))",
            "Dimension(time, T)",
            r"\operatorname{Dimension}\left(time\right)",
            "Dimension(time, T)",
            "Dimension",
        ),
    )
    old_unpack = (
        "ValueError",
        "too many values to unpack (expected 2, got 3)"
        if sys.version_info >= (3, 14)
        else "too many values to unpack (expected 2)",
    )
    adopted = {
        'sys._collect_factor_and_dimension(M.Function("f")(q,r))': old_function,
        'sys._collect_factor_and_dimension(M.Function("f")(q,r)*q)': old_unpack,
    }
    if code in adopted:
        assert run(sympy, code) == adopted[code]
        assert run(sympy_bela, code) == (
            "ValueError",
            'Dimension of "f(unit_length, unit_time)" is Dimension(time, T), but it should be Dimension(length, L)',
        )
    else:
        assert run(sympy_bela, code) == run(sympy, code)


def test_collect_factor_and_dimension_multiarg_function():
    from sympy_bela.sympy import Function, atan2, besselj
    from sympy_bela.sympy.physics.units import Dimension, length, meter
    from sympy_bela.sympy.physics.units.systems import SI

    assert SI._collect_factor_and_dimension(besselj(1, 2)) == (
        besselj(1, 2),
        Dimension(1),
    )
    assert SI._collect_factor_and_dimension(2 * besselj(1, 2)) == (
        2 * besselj(1, 2),
        Dimension(1),
    )
    assert SI._collect_factor_and_dimension(atan2(1, 2)) == (atan2(1, 2), Dimension(1))
    f = Function("f")
    _, dim = SI._collect_factor_and_dimension(f(meter, 2 * meter))
    assert SI.get_dimension_system().equivalent_dims(dim, length)
    with pytest.raises(ValueError):
        SI._collect_factor_and_dimension(besselj(1, meter))


def test_collect_factor_and_dimension_min_max():
    from sympy_bela.sympy import Max, Min
    from sympy_bela.sympy.physics.units import kilometer as km
    from sympy_bela.sympy.physics.units import length, meter, second
    from sympy_bela.sympy.physics.units.systems import SI

    assert SI._collect_factor_and_dimension(Min(meter, km)) == (1, length)
    assert SI._collect_factor_and_dimension(Max(meter, km)) == (1000, length)
    assert SI._collect_factor_and_dimension(meter + Min(meter, km)) == (2, length)
    with pytest.raises(ValueError):
        SI._collect_factor_and_dimension(Min(meter, second))


def test_collect_factor_and_dimension_nested_empty_and_mismatched():
    from sympy_bela.sympy import Function, Max, Min, exp
    from sympy_bela.sympy.physics.units import Dimension, length, meter, radian, second
    from sympy_bela.sympy.physics.units import kilometer as km
    from sympy_bela.sympy.physics.units.systems import SI

    f, g = Function("f"), Function("g")
    for expression in [
        f(),
        f(1, 2, 3),
        3 * g(f(1, 2), exp(1)),
        f(radian, 2),
        f(meter, km),
        Min(meter, Max(meter, km)),
    ]:
        result = SI._collect_factor_and_dimension(expression)
        assert type(result) is tuple and len(result) == 2
    assert SI._collect_factor_and_dimension(f()) == (f(), Dimension(1))
    assert SI._collect_factor_and_dimension(f(radian, 2)) == (f(1, 2), Dimension(1))
    assert SI._collect_factor_and_dimension(f(meter, km)) == (f(1, 1000), length)
    assert SI._collect_factor_and_dimension(3 * g(f(1, 2), exp(1)))[1] == Dimension(1)
    for expression in [
        f(meter, second),
        3 * g(1, f(meter, second)),
        Max(meter, second),
        f(1, meter, meter),
    ]:
        with pytest.raises(ValueError, match="Dimension of"):
            SI._collect_factor_and_dimension(expression)


def test_collect_factor_and_dimension_honours_user_functions():
    from sympy_bela.sympy import Function
    from sympy_bela.sympy.core.function import Application
    from sympy_bela.sympy.physics.units import kilometer as km
    from sympy_bela.sympy.physics.units import length, meter
    from sympy_bela.sympy.physics.units.systems import SI

    events = []

    class Applied(Application):
        pass

    class Evaluated(Function):
        @classmethod
        def eval(cls, *args):
            events.append(args)
            if args == (1, 1000):
                return 1001

    assert SI._collect_factor_and_dimension(Applied(meter, km)) == (
        Applied(1, 1000),
        length,
    )
    assert SI._collect_factor_and_dimension(Evaluated(meter, km)) == (1001, length)
    assert (1, 1000) in events
    failure = ValueError("unique reconstruction failure")

    class Broken(Function):
        @classmethod
        def eval(cls, *args):
            if args == (1, 1000):
                raise failure

    with pytest.raises(ValueError) as caught:
        SI._collect_factor_and_dimension(Broken(meter, km))
    assert caught.value is failure


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_registry_defaults_and_copy(lib, monkeypatch):
    import copy

    cls = importlib.import_module(lib.__name__ + ".physics.units.unitsystem").UnitSystem
    monkeypatch.setattr(cls, "_unit_systems", {})
    derived = {object(): object()}
    system = cls(
        [1, 2], [2, 3], name="SI", dimension_system=object(), derived_units=derived
    )
    assert system.derived_units is derived
    assert cls.get_unit_system("SI") is system
    assert cls.get_unit_system(system) is system
    assert cls.get_default_unit_system() is system
    duplicate = copy.copy(system)
    assert duplicate is not system
    assert duplicate.derived_units is derived
    assert duplicate.get_dimension_system() is system.get_dimension_system()
    duplicate.name = "detached"
    assert system.name == "SI"
    first = cls([], name="first")
    second = cls([], name="second")
    assert first.derived_units is second.derived_units
    extended = system.extend([4], units=[5], name="extended", derived_units={"new": 7})
    assert extended.derived_units == {**derived, "new": 7}
    assert extended.derived_units is not derived
    assert extended.get_dimension_system() is None


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_extend_rejects_non_mapping_derived_units(lib):
    cls = importlib.import_module(lib.__name__ + ".physics.units.unitsystem").UnitSystem
    owner = cls([], name="mapping_unpack")

    assert owner.extend([], derived_units={"a": 1}).derived_units == {"a": 1}

    class Missing(AttributeError):
        pass

    class Mapping:
        def keys(self):
            return ["a"]

        def __getitem__(self, key):
            raise Missing("subscript callback")

    with pytest.raises(TypeError, match="object is not a mapping"):
        owner.extend([], derived_units=[])
    # The caller's Python mapping-unpack protocol governs hook exceptions.
    with pytest.raises((TypeError, Missing)) as expected:
        {**Mapping()}
    with pytest.raises(type(expected.value)) as actual:
        owner.extend([], derived_units=Mapping())
    assert str(actual.value) == str(expected.value)


def test_empty_default_registry_raises_key_error(monkeypatch):
    module = importlib.import_module("sympy_bela.sympy.physics.units.unitsystem")
    monkeypatch.setattr(module.UnitSystem, "_unit_systems", {})
    with pytest.raises(KeyError) as caught:
        module.UnitSystem.get_default_unit_system()
    assert caught.value.args == ("SI",)


def make():
    length, time = Dimension("query_length"), Dimension("query_time")
    a, b = Quantity("query_a"), Quantity("query_b")
    dimensions = DimensionSystem((length, time))
    dimensions.set_quantity_dimension(a, length)
    dimensions.set_quantity_scale_factor(a, 7)
    system = UnitSystem((a,), (b,), name="query_fixture", dimension_system=dimensions)
    system.set_quantity_dimension(b, time)
    system.set_quantity_scale_factor(b, 3)
    return system, a, b, length, time


@pytest.mark.parametrize(
    "method, expression, expected",
    [
        ("get_quantity_dimension", "a", "length"),
        ("get_quantity_dimension", "b", "time"),
        ("get_quantity_dimension", "x", "one_dim"),
        ("get_quantity_scale_factor", "a", "seven"),
        ("get_quantity_scale_factor", "b", "three"),
        ("get_quantity_scale_factor", "composite", "ratio"),
        ("get_quantity_scale_factor", "x", "one"),
        ("get_dimensional_expr", "composite", "dimension_ratio"),
        ("get_dimensional_expr", "function", "dimension_function"),
        ("get_dimensional_expr", "plain", "one"),
    ],
)
def test_owned_queries(method, expression, expected):
    system, a, b, length, time = make()
    values = {
        "a": a,
        "b": b,
        "x": Symbol("query_x"),
        "composite": a / b**2,
        "function": cos(a),
        "plain": 17,
        "length": length,
        "time": time,
        "one_dim": Dimension(1),
        "seven": 7,
        "three": 3,
        "ratio": 7 / 9,
        "one": 1,
        "dimension_ratio": length.name / time.name**2,
        "dimension_function": cos(length.name),
    }
    if expected == "ratio":
        from sympy_bela.sympy import Rational

        values[expected] = Rational(7, 9)
    result = getattr(system, method)(values[expression])
    assert result == values[expected]


def test_global_relative_scale_and_equivalence():
    system, a, _b, length, _ = make()
    q = Quantity("query_global_reference")
    q.set_global_relative_scale_factor(5, a)
    try:
        assert system.get_quantity_dimension(q) == length
        assert system.get_quantity_scale_factor(q) == 35
    finally:
        del system._quantity_scale_factors_global[q]
        del system._quantity_dimensional_equivalence_map_global[q]


@pytest.mark.parametrize(
    "method, field, value",
    [
        (
            "get_quantity_dimension",
            "_quantity_dimensional_equivalence_map_global",
            "reference",
        ),
        ("get_quantity_scale_factor", "_quantity_scale_factors_global", "scale"),
    ],
)
def test_cyclic_registry_fails_without_overflow_and_resets(method, field, value):
    # This used to exhaust the native stack. A worker crash or deadlock must
    # fail this case, not strand every other test in the worker's queue.
    source = (
        "import runpy, sys\n"
        "check = runpy.run_path(sys.argv[1])['_assert_cyclic_registry']\n"
        "check(*sys.argv[2:])\n"
    )
    subprocess.run(
        [
            sys.executable,
            "-X",
            "faulthandler",
            "-c",
            source,
            str(Path(__file__).resolve()),
            method,
            field,
            value,
        ],
        check=True,
        timeout=45,
    )


def _assert_cyclic_registry(method, field, value):
    system, a, _, length, _ = make()
    q = Quantity("query_cycle")
    registry = getattr(system, field)
    registry[q] = q if value == "reference" else (1, q)
    try:
        with pytest.raises(RecursionError):
            getattr(system, method)(q)
    finally:
        del registry[q]
    assert system.get_quantity_dimension(a) == length
