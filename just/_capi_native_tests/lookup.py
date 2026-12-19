"""Resolve function homes and declared method owners."""

from __future__ import annotations

import importlib
import inspect
from types import ModuleType

from .homes import HOMES

FUNCTION_HOMES = (
    "functions.combinatorial.numbers",
    "functions.elementary.miscellaneous",
    "functions.elementary.trigonometric",
    "functions.elementary.hyperbolic",
    "functions.special.bessel",
    "functions.special.error_functions",
    "functions.special.gamma_functions",
    "functions.special.hyper",
    "functions.special.polynomials",
    "functions.special.tensor_functions",
    "functions.special.zeta_functions",
)


DENSE_HOMES = (
    "polys.densebasic",
    "polys.galoistools",
    "polys.euclidtools",
    "polys.sqfreetools",
    "polys.factortools",
    "polys.rootisolation",
    "ntheory.primetest",
    "ntheory.generate",
    "ntheory.factor_",
    "ntheory.residue_ntheory",
    "ntheory.digits",
    "ntheory.modular",
    "ntheory.egyptian_fraction",
    "ntheory.multinomial",
    "ntheory.continued_fraction",
    "ntheory.ecm",
    "ntheory.qs",
    "ntheory.bbp_pi",
    "ntheory.partitions_",
    "logic.boolalg",
    "polys.subresultants_qq_zz",
    "polys.dispersion",
    "logic.inference",
)


_TABLE_HOMES: dict[str, str] = {}


_TABLE_QUALIFIED_HOMES = None


_METHOD_OWNERS = {}


def home_of(lib, op: str) -> str | None:
    """The module (under sympy/bela) of a function that is not a
    top-level name."""
    if op in HOMES:
        return HOMES[op]
    # Imported package attributes can be modules with the same name as a
    # table function (notably core.evalf.evalf). A module is not the oracle
    # callable; continue to the function's declared home instead.
    if hasattr(lib, op) and not isinstance(getattr(lib, op), ModuleType):
        return None
    for home in DENSE_HOMES:
        if hasattr(importlib.import_module(f"{lib.__name__}.{home}"), op):
            return home
    return table_homes().get(op)


def declared_function(lib, op):
    """Resolve namespaced table aliases from their declared module function.

    A dotted operation name is not necessarily a class method: intervalmath
    and similar modules need aliases to avoid colliding with scalar names.
    """
    global _TABLE_QUALIFIED_HOMES
    if "." not in op:
        return None
    if _TABLE_QUALIFIED_HOMES is None:
        import sympy_bela

        _TABLE_QUALIFIED_HOMES = {
            name: home for name, home, _signature in sympy_bela._sympy_bela._native_ops()
        }
    home = _TABLE_QUALIFIED_HOMES.get(op, "")
    if not home.startswith("sympy."):
        return None
    module, _, short = home.rpartition(".")
    try:
        owner = importlib.import_module(lib.__name__ + module[len("sympy") :])
    except ImportError:
        # The owner is a class rather than an importable module.
        return None
    return getattr(owner, short, None)


def method_owner(lib, op, *, static_only=False):
    """Resolve the declared source owner, including disambiguated table names."""
    global _TABLE_QUALIFIED_HOMES
    if _TABLE_QUALIFIED_HOMES is None:
        import sympy_bela

        _TABLE_QUALIFIED_HOMES = {
            name: home for name, home, _signature in sympy_bela._sympy_bela._native_ops()
        }
    key = (lib.__name__, op, static_only)
    if key not in _METHOD_OWNERS:
        _METHOD_OWNERS[key] = None
        home = _TABLE_QUALIFIED_HOMES.get(op, "")
        # CO2 wire endpoints retain the original public carriers, rather than
        # installing themselves as their descriptors. Resolve the oracle owner
        # from the canonical source suffix, not from the private wire module.
        if home.startswith("sympy_bela._runtime.co2."):
            home = "sympy." + home.removeprefix("sympy_bela._runtime.co2.")
        parts = home.split(".") if home.startswith("sympy.") else []
        for cut in range(len(parts) - 1, 1, -1):
            try:
                owner = importlib.import_module(".".join([lib.__name__, *parts[1:cut]]))
            except ImportError:
                continue
            try:
                for part in parts[cut:-1]:
                    owner = getattr(owner, part)
                descriptor = inspect.getattr_static(owner, parts[-1])
            except AttributeError:
                break
            if isinstance(owner, type) and (
                not static_only or isinstance(descriptor, staticmethod)
            ):
                _METHOD_OWNERS[key] = (parts[1:cut], parts[cut:-1])
            break
    location = _METHOD_OWNERS[key]
    if location is None:
        return None
    module, path = location
    owner = importlib.import_module(".".join([lib.__name__, *module]))
    for part in path:
        owner = getattr(owner, part)
    return owner


def static_method_owner(lib, op):
    """Static methods consume all case arguments, not a synthetic receiver."""
    return method_owner(lib, op, static_only=True)


def table_homes() -> dict[str, str]:
    """Each table function's SymPy module (``ntheory.factor_``), from the
    descriptors' qualified names: a new operation needs no HOMES entry."""
    if not _TABLE_HOMES:
        import sympy_bela

        for name, home, _signature in sympy_bela._sympy_bela._native_ops():
            module, _, short = home.rpartition(".")
            if "." not in name and short == name and module.startswith("sympy."):
                _TABLE_HOMES[name] = module.removeprefix("sympy.")
    return _TABLE_HOMES
