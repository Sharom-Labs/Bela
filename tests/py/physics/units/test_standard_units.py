"""Standard data tables are declarations over native quantity algorithms."""

import importlib
from fractions import Fraction

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.physics.units import definitions as reference
from sympy.physics.units.quantities import Quantity
from sympy_bela.sympy.physics.units import convert_to, elementary_charge, ohm, volt
from sympy_bela.sympy.physics.units.systems import SI

NAMES = [
    name for name in reference.__all__ if isinstance(getattr(reference, name), Quantity)
]


@pytest.mark.parametrize("name", NAMES)
def test_standard_quantity_matches_sympy(name):
    def run(M):
        definitions = importlib.import_module(M.__name__ + ".physics.units.definitions")
        q = getattr(definitions, name)
        return (
            str(q),
            M.srepr(q),
            M.srepr(q.dimension),
            str(q.dimension),
            M.srepr(q.scale_factor),
            str(q.scale_factor),
            M.latex(q),
            M.pretty(q),
            q.is_prefixed,
            q.is_physical_constant,
        )

    actual, old = run(sympy_bela), run(sympy)
    # PR #30133 changes ONLY the two incorrect scale declarations. Every
    # remaining field (including 1.14 dimension srepr ordering) stays checked.
    adopted_scales = {
        "josephson_constant": (
            ("Float('2.0678338484619294e-12', precision=53)", "2.06783384846193e-12"),
            ("Float('483597848416.98358', precision=53)", "483597848416.984"),
        ),
        "von_klitzing_constant": (
            (
                "Mul(Float('12906403.729652256', precision=53), Pow(pi, Integer(-1)))",
                "12906403.7296523/pi",
            ),
            ("Float('25812807.459304512', precision=53)", "25812807.4593045"),
        ),
    }
    if name in adopted_scales:
        previous, corrected = adopted_scales[name]
        assert old[4:6] == previous
        assert actual[4:6] == corrected
        assert actual[:4] + actual[6:] == old[:4] + old[6:]
    else:
        assert actual == old


@pytest.mark.parametrize(
    "query",
    [
        "coulomb",
        "charge",
        "ampere",
        "angstrom",
        "volt",
        "missing",
        "inch**3",
        "charge_dim",
    ],
)
def test_find_unit_matches_sympy(query):
    def run(M):
        units = importlib.import_module(M.__name__ + ".physics.units")
        arg = (
            units.inch**3
            if query == "inch**3"
            else units.charge
            if query == "charge_dim"
            else query
        )
        try:
            return units.find_unit(arg)
        except (AttributeError, ValueError) as error:
            return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)


def test_find_unit_observes_namespace_and_dimension_changes(monkeypatch):
    """A lookup must not retain an index of aliases or quantity metadata."""
    from sympy_bela.sympy.physics import units

    quantity = units.Quantity("lookup_dynamic_quantity")
    quantity.set_global_dimension(units.length)
    monkeypatch.setattr(units, "lookup_dynamic_alias", quantity, raising=False)
    assert "lookup_dynamic_alias" in units.find_unit(units.meter)
    assert "lookup_dynamic_alias" in units.find_unit(3 * units.meter)

    quantity.set_global_dimension(units.time)
    assert "lookup_dynamic_alias" not in units.find_unit(units.meter)
    assert "lookup_dynamic_alias" in units.find_unit(units.second)

    monkeypatch.delattr(units, "lookup_dynamic_alias")
    assert "lookup_dynamic_alias" not in units.find_unit(units.second)


@pytest.mark.parametrize(
    "path,name",
    [
        ("mks", "MKS"),
        ("mksa", "MKSA"),
        ("si", "SI"),
        ("natural", "natural"),
        ("cgs", "cgs_gauss"),
    ],
)
def test_standard_system_matches_sympy(path, name):
    def run(M):
        system = getattr(
            importlib.import_module(M.__name__ + ".physics.units.systems." + path), name
        )
        derived = sorted(
            (M.srepr(k), M.srepr(v)) for k, v in system.derived_units.items()
        )
        units = sorted(M.srepr(v) for v in system.get_units_non_prefixed())
        dims = system.get_dimension_system()
        return (
            str(system),
            repr(system),
            system.dim,
            derived,
            units,
            None if dims is None else M.srepr(dims),
        )

    assert run(sympy_bela) == run(sympy)


# Josephson and von Klitzing constants: corrected scales (PR 30133, after
# SymPy 1.14), checked against independent exact SI definitions.


def test_josephson_von_klitzing_constants():
    # Complete upstream original, PR #30133 (imports alone use bela).
    from sympy_bela.sympy.physics.units import (
        hbar,
        hertz,
        josephson_constant,
        planck,
        von_klitzing_constant,
    )

    assert convert_to(von_klitzing_constant, ohm) == convert_to(
        planck / elementary_charge**2, ohm
    )
    assert convert_to(von_klitzing_constant, ohm) != convert_to(
        hbar / elementary_charge**2, ohm
    )
    assert convert_to(josephson_constant, hertz / volt) == convert_to(
        2 * elementary_charge / planck, hertz / volt
    )
    assert abs(float(convert_to(von_klitzing_constant, ohm) / ohm) - 25812.807) < 1e-2
    assert (
        abs(
            float(convert_to(josephson_constant, hertz / volt) / (hertz / volt))
            - 4.835978e14
        )
        < 1e9
    )
    from sympy_bela.sympy.physics.units.definitions.dimension_definitions import (
        frequency,
        voltage,
    )

    factor, dim = SI._collect_factor_and_dimension(josephson_constant)  # noqa: RUF059 - upstream original
    assert SI.get_dimension_system().equivalent_dims(dim, frequency / voltage)


def test_exact_si_definitions_and_signed_dimension_certificates():
    from sympy_bela.sympy.physics.units import (
        hertz,
        josephson_constant,
        planck,
        von_klitzing_constant,
    )

    # Independent exact SI definitions; do not change the library's CODATA table
    # or rely on converting either suspect constant to derive its expected value.
    h = Fraction(662607015, 10**42)
    e = Fraction(1602176634, 10**28)
    rk, kj = h / e**2, 2 * e / h
    assert rk == Fraction(5521725125000000000000, 213914163877964163)
    assert Fraction(25812807, 1000) < rk < Fraction(25812808, 1000)
    assert 483597848416983 < kj < 483597848416985
    assert kj * h == 2 * e
    assert rk * e**2 == h
    actual_rk = float(convert_to(von_klitzing_constant, ohm) / ohm)
    actual_kj = float(convert_to(josephson_constant, hertz / volt) / (hertz / volt))
    assert abs(actual_rk / float(rk) - 1) < 1e-14
    assert abs(actual_kj / float(kj) - 1) < 1e-14

    ds = SI.get_dimension_system()

    def powers(expression):
        dimension = SI.get_dimensional_expr(expression)
        return {
            str(key.name): int(value)
            for key, value in ds.get_dimensional_dependencies(dimension).items()
        }

    resistance = {"mass": 1, "length": 2, "time": -3, "current": -2}
    josephson = {"mass": -1, "length": -2, "time": 2, "current": 1}
    flux_quantum = {"mass": 1, "length": 2, "time": -2, "current": -1}
    assert (
        powers(von_klitzing_constant)
        == powers(planck / elementary_charge**2)
        == resistance
    )
    assert (
        powers(josephson_constant)
        == powers(2 * elementary_charge / planck)
        == josephson
    )
    assert powers(planck / (2 * elementary_charge)) == flux_quantum
    assert flux_quantum == {key: -value for key, value in josephson.items()}
