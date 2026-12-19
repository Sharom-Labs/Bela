"""Prefixed quantity factory and its shared registry side effects."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def test_prefix_unit_matches_sympy():
    def run(M):
        p = importlib.import_module(M.__name__ + ".physics.units.prefixes")
        q = importlib.import_module(M.__name__ + ".physics.units.quantities")
        mapper = importlib.import_module(
            M.__name__ + ".physics.units.dimensions"
        )._QuantityMapper
        fields = (
            "_quantity_scale_factors_global",
            "_quantity_dimensional_equivalence_map_global",
            "_quantity_dimension_global",
        )
        saved = {name: getattr(mapper, name).copy() for name in fields}
        try:
            unit = q.Quantity("factory_unit", "u")
            prefixes = {"m": p.milli, "c": p.centi, "d": p.deci}
            result = p.prefix_unit(unit, prefixes)
            return [
                (
                    M.srepr(v),
                    str(v.abbrev),
                    v.is_prefixed,
                    M.srepr(mapper().get_quantity_scale_factor(v)),
                    M.srepr(mapper().get_quantity_dimension(v)),
                )
                for v in result
            ]
        finally:
            for name, value in saved.items():
                target = getattr(mapper, name)
                target.clear()
                target.update(value)

    assert run(sympy_bela) == run(sympy)
