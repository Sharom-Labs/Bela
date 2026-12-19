import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.physics import units


def test_catalogue_units_match_existing_si_dimensions():
    si = units.systems.SI
    dimensions = si.get_dimension_system()
    symbols = {
        "m": units.meter,
        "s": units.second,
        "J": units.joule,
        "Hz": units.hertz,
        "C": units.coulomb,
        "K": units.kelvin,
        "mol": units.mole,
        "kg": units.kilogram,
    }
    for spelling, quantity in [
        ("m s^-1", units.speed_of_light),
        ("J s", units.planck),
        ("C", units.elementary_charge),
        ("J K^-1", units.boltzmann_constant),
        ("mol^-1", units.avogadro_constant),
        ("m^3 kg^-1 s^-2", units.gravitational_constant),
    ]:
        expr = sympy_bela.S.One
        for token in spelling.split():
            base, separator, power = token.partition("^")
            expr *= symbols[base] ** (int(power) if separator else 1)
        actual = dimensions.get_dimensional_dependencies(si.get_dimensional_expr(expr))
        expected = dimensions.get_dimensional_dependencies(
            si.get_dimensional_expr(quantity)
        )
        assert actual == expected
