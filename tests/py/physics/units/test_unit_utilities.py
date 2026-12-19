"""Live oracle checks for conversion, unification and dimension checking."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CONVERSIONS = [
    ("mile", "kilometer"),
    ("speed_of_light", "meter/second"),
    ("day", "second"),
    ("3*newton", "[centimeter,gram,second]"),
    ("atomic_mass_constant", "gram"),
    ("atomic_mass_constant", "[gravitational_constant,speed_of_light,hbar]"),
    ("meter+foot", "inch"),
    ("(meter+foot)**2", "centimeter"),
    ("meter+second", "meter"),
    ("1", "meter"),
    ("meter", "1"),
    ("meter", "[]"),
    ("meter", "[meter,centimeter]"),
    ("sin(meter/foot)", "1"),
    ("log(meter/foot)", "1"),
    ("f(meter)", "meter"),
    ("meter**x", "meter"),
    ("x*meter/foot", "1"),
    ("meter", "second"),
    ("kibibyte", "byte"),
    ("4*quart/inch**3", "meter"),
    ("electron_rest_mass", "kilogram"),
    ('"meter+second"', "meter"),
    ("0", "meter"),
]
SIMPLIFICATIONS = [
    "kilo*foot*inch",
    "foot-6*inch",
    "centimeter/millimeter",
    "x*(8*kilo*newton*meter+y)",
    "joule+newton*meter",
    "log(inch)-log(foot)",
    "ampere*ohm",
    "5*joule/coulomb",
    "meter/second",
    "1",
    "meter",
    "x",
    "0",
]
CHECKS = [
    "inch+x",
    "inch+meter",
    "meter+second",
    "meter+1",
    "meter+2*second+x",
    "sin(meter+second)",
    "meter**x+second",
    "x*meter+second",
    "1",
    "meter",
    'Dimension("length")+Dimension("time")',
    'Mul(2,Dimension("length"),evaluate=False)',
]


def run(M, operation, expression, target=None, across=False, system="SI"):
    u = importlib.import_module(M.__name__ + ".physics.units")
    util = importlib.import_module(M.__name__ + ".physics.units.util")
    namespace = (
        vars(M)
        | vars(u)
        | {"f": M.Function("f"), "x": M.Symbol("x"), "y": M.Symbol("y")}
    )
    value = eval(expression, namespace)
    try:
        if operation == "convert_to":
            value = util.convert_to(value, eval(target, namespace), system)
        elif operation == "quantity_simplify":
            value = util.quantity_simplify(value, across, system)
        else:
            value = util.check_dimensions(value, system)
    except (AttributeError, TypeError, ValueError) as error:
        # Set iteration order in the incompatible-dimensions diagnostic is
        # process/hash dependent, even between two calls in real SymPy.
        text = str(error).replace("sympy_bela.", "sympy.")
        return type(error).__name__, text if not text.startswith(
            "addends have incompatible dimensions:"
        ) else text.split(":")[0]
    return M.srepr(value), str(value)


# Conversions in another unit system (or SI, spelled out) carry the system.
SYSTEM_CONVERSIONS = [
    ("36*kilometer/hour", "meter/second", "SI"),
    ("centimeter**2", "meter**2", "SI"),
    ("newton", "gram*meter/second**2", "MKS"),
    ("ampere*second", "coulomb", "MKSA"),
    ("electronvolt", "joule", "SI"),
]


@pytest.mark.parametrize(
    "expression,target,system",
    [pytest.param(e, t, "SI", id=f"{e}-{t}") for e, t in CONVERSIONS]
    + SYSTEM_CONVERSIONS,
)
def test_conversion(expression, target, system):
    assert run(sympy_bela, "convert_to", expression, target, system=system) == run(
        sympy, "convert_to", expression, target, system=system
    )


@pytest.mark.parametrize("expression", SIMPLIFICATIONS)
@pytest.mark.parametrize("across,system", [(False, "SI"), (True, "SI"), (True, None)])
def test_quantity_simplify(expression, across, system):
    assert run(
        sympy_bela, "quantity_simplify", expression, across=across, system=system
    ) == run(sympy, "quantity_simplify", expression, across=across, system=system)


@pytest.mark.parametrize("expression", CHECKS)
def test_dimension_check(expression):
    assert run(sympy_bela, "check_dimensions", expression) == run(
        sympy, "check_dimensions", expression
    )


def test_composite_relative_reference_and_chained_alias():
    import sympy_bela.sympy as S
    from sympy_bela.sympy.physics.units import ft, meter
    from sympy_bela.sympy.physics.units.quantities import Quantity
    from sympy_bela.sympy.physics.units.util import convert_to

    acre = Quantity("adopted_acre_scale")
    acre.set_global_relative_scale_factor(43560, ft**2)
    alias = Quantity("adopted_acre_scale_alias")
    alias.set_global_relative_scale_factor(1, acre)
    expected = S.Rational(316160658, 78125) * meter**2
    assert convert_to(acre, meter**2) == expected
    assert convert_to(alias, meter**2) == expected
    assert S.Rational(43560) * S.Rational(381, 1250) ** 2 == S.Rational(
        316160658, 78125
    )


def test_joule_second_has_no_spurious_thousandth():
    import sympy_bela.sympy as S
    from sympy_bela.sympy.physics.units import joule, kilogram, meter, second
    from sympy_bela.sympy.physics.units.quantities import Quantity
    from sympy_bela.sympy.physics.units.util import convert_to

    quantity = Quantity("adopted_joule_second_scale")
    quantity.set_global_relative_scale_factor(S.Integer(1), joule * second)
    assert (
        convert_to(quantity, (meter, kilogram, second)) == meter**2 * kilogram / second
    )
