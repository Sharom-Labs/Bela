"""Dimension-system operations compared to the unredirected SymPy oracle."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def run(M, code):
    module = importlib.import_module(M.__name__ + ".physics.units.dimensions")
    defs = importlib.import_module(
        M.__name__ + ".physics.units.definitions.dimension_definitions"
    )
    D, DS = module.Dimension, module.DimensionSystem
    l, t, m, v, a = defs.length, defs.time, defs.mass, defs.velocity, defs.action
    sys = DS([l, m, t], [v, a], {v: {l: 1, t: -1}, a: {m: 1, l: 2, t: -1}})
    scope = {
        "M": M,
        "D": D,
        "DS": DS,
        "l": l,
        "t": t,
        "m": m,
        "v": v,
        "a": a,
        "sys": sys,
        "x": M.Symbol("x"),
    }
    try:
        value = eval(code, scope)
    except (TypeError, ValueError, IndexError, AttributeError) as error:
        return type(error).__name__, str(error)

    def normalize(value):
        if isinstance(value, dict):
            return sorted((normalize(k), normalize(v)) for k, v in value.items())
        if isinstance(value, (set, frozenset)):
            return type(value).__name__, sorted(normalize(v) for v in value)
        if isinstance(value, (tuple, list)):
            return type(value).__name__, tuple(normalize(v) for v in value)
        if not hasattr(value, "args"):
            return type(value).__name__, repr(value)
        return (
            M.srepr(value),
            str(value),
            repr(value),
            M.latex(value),
            M.pretty(value),
            type(value).__name__,
        )

    return normalize(value)


@pytest.mark.parametrize(
    "code",
    [
        "D('unknown').has_integer_powers(sys)",
        "sys.get_dimensional_dependencies(M.Symbol('unknown')*x)",
        "sys.get_dimensional_dependencies(M.Integral(x,x))",
        "D._from_dimensional_dependencies({x:2})",
        "DS([l], [], {l:{l:M.Float(1)}})",
        "DS([l], [], {l:{l:1.0}})",
        "DS([l], [], {l:{l:True}})",
        "DS([l], [], {l: None})",
        "DS([l], [], {l: {}})",
        'DS([l], [], {l: "unit"})',
        "DS([l], [], {l: 0})",
        "(sys==sys.func(*sys.args),hash(sys)==hash(sys.func(*sys.args)))",
        "DS([l],[],{v:[(l,1)]})",
        "DS([l],[],{l:[(l,1),(t,2)]})",
        "DS([l],[],{l:[(l,1)]})",
        "(sys.is_number, sys.is_commutative, sys.is_real, sys.is_positive, sys.is_Expr, sys.kind)",
        "sys.free_symbols",
        "D('x').kind",
        "sys+1",
        "1/sys",
        "-sys",
        "sys",
        "sys.args",
        "sys.func(*sys.args)",
        "sys.base_dims",
        "sys.derived_dims",
        "sys.dimensional_dependencies",
        'DS(["length", "time"])',
        "DS([x])",
        "DS([])",
        "DS([1])",
        "DS([l], [l])",
        "DS([l], [], {l: {t: 1}})",
        "DS([l], [], {l: {l: 2}})",
        "DS([l], [], {l: {l: 1}})",
        "DS([l], [], {v: {l: 1, t: -1}})",
        'DS([l], [], {"length": {"time": 2}})',
        "sys.get_dimensional_dependencies(l)",
        "sys.get_dimensional_dependencies(v)",
        "sys.get_dimensional_dependencies(a)",
        "sys.get_dimensional_dependencies(v**2/l)",
        "sys.get_dimensional_dependencies(1)",
        "sys.get_dimensional_dependencies(1, True)",
        'sys.get_dimensional_dependencies("unknown")',
        "sys.get_dimensional_dependencies(M.pi)",
        "sys.get_dimensional_dependencies(x**2)",
        "sys.get_dimensional_dependencies(l.name+t.name)",
        "sys.get_dimensional_dependencies(v.name+l.name/t.name)",
        "sys.get_dimensional_dependencies(l.name**x)",
        "sys.get_dimensional_dependencies(l.name**(t.name+1))",
        "sys.get_dimensional_dependencies(M.cos(l.name))",
        'sys.get_dimensional_dependencies(M.cos(M.Symbol("angle")))',
        "sys.get_dimensional_dependencies(M.exp(l.name))",
        'sys.get_dimensional_dependencies(M.Function("f")(l.name))',
        'sys.get_dimensional_dependencies(M.Function("f")(1))',
        "sys.equivalent_dims(v, l/t)",
        "sys.equivalent_dims(l,t)",
        "sys.is_dimensionless(l/l)",
        "sys.is_dimensionless(l)",
        "l.has_integer_powers(sys)",
        "(M.sqrt(l)).has_integer_powers(sys)",
        "D._from_dimensional_dependencies({})",
        "D._from_dimensional_dependencies({l: 2, t: -1})",
        "sys.list_can_dims",
        "sys.inv_can_transf_matrix",
        "sys.can_transf_matrix",
        "sys.dim_can_vector(v)",
        "sys.dim_vector(a)",
        "sys.print_dim_base(a)",
        "sys.dim",
        "sys.is_consistent",
        "DS([l.name*t.name])",
        "DS([D(l.name*t.name)]).is_consistent",
        "DS([D(l.name*t.name)]).can_transf_matrix",
        "DS([]).inv_can_transf_matrix",
        'sys.extend([D("current")])',
    ],
)
def test_dimension_system_matches_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)


def test_si_scale_factor_dimension_check_uses_instance_method():
    from sympy_bela.sympy.physics.units import Dimension
    from sympy_bela.sympy.physics.units.dimensions import DimensionSystem
    from sympy_bela.sympy.physics.units.systems import SI

    ds = SI.get_dimension_system()
    assert ds.equivalent_dims(Dimension("voltage"), Dimension("voltage")) is True
    assert ds.equivalent_dims(Dimension("voltage"), Dimension("current")) is False
    with pytest.raises(TypeError):
        DimensionSystem.equivalent_dims(Dimension("voltage"), Dimension("current"))
