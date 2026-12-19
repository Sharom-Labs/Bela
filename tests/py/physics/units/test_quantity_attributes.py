"""`Quantity` attributes as SymPy's: `is_prefixed` also on the objects of a
quantity that expressions hand back (SymPy's are the very same object),
`name`, `abbrev`, and the units without a prefix."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _units(m):
    return importlib.import_module(m.__name__ + ".physics.units")


CASES = {
    "pow_arg": lambda m, u: (u.kilometer**2).args[0].is_prefixed,
    "mul_args": lambda m, u: [
        (q.name, q.is_prefixed)
        for q in sorted((u.kilometer * u.gram * m.Symbol("x")).args, key=str)
        if isinstance(q, u.Quantity)
    ],
    "direct": lambda m, u: [
        u.kilometer.is_prefixed,
        u.meter.is_prefixed,
        u.planck.is_prefixed,
    ],
    "name_abbrev": lambda m, u: [
        u.volt.name,
        u.volt.abbrev,
        type(u.volt.name).__name__,
    ],
    "non_prefixed": lambda m, u: sorted(
        map(str, u.UnitSystem.get_unit_system("SI").get_units_non_prefixed())
    ),
}


@pytest.mark.parametrize("case", sorted(CASES))
def test_quantity_attributes_match_sympy(case):
    def run(m):
        return str(CASES[case](m, _units(m)))

    assert run(sympy_bela) == run(sympy)


def test_missing_attribute_is_attribute_error():
    for m in (sympy_bela, sympy):
        x = m.Symbol("x")
        assert not hasattr(x, "no_such_attribute")
        with pytest.raises(
            AttributeError, match="'Symbol' object has no attribute 'nope'"
        ):
            x.nope  # noqa: B018
