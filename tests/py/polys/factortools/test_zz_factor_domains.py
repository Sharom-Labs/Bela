"""dup_zz_factor preserves non-ZZ source branches and late failures."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

SOURCES = [
    "[]",
    "[0]",
    "[1]",
    "[1,1]",
    "[-1,1]",
    "[0,1]",
    "[True,2]",
    "[1,0,1]",
    "[1,0,-1]",
    "[2,4,2]",
    "[1,2,1]",
    "[1,0,2]",
    "[3,0,0,8,3,0]",
    "[1,0,0,1]",
    "(1,1)",
    "(-1,1)",
    "(2,4)",
]


def domain(module, name):
    return module.GF(int(name[2:])) if name.startswith("GF") else getattr(module, name)


def normalize(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, [normalize(item) for item in value]
    # The shared native dtype is one ModularInteger class; the reference
    # generates subclasses per modulus. Keep the dtype family and exact
    # repr (including modulus and symmetry), not that class-cache detail.
    if any(cls.__name__ == "ModularInteger" for cls in type(value).__mro__):
        return "ModularInteger", repr(value)
    return type(value).__name__, repr(value)


def observe(module, name, source, raw, flags=None):
    k = domain(module, name)
    f = eval(source)
    if not raw:
        # Canonical domain integers: QQ(True)'s raw-numerator constructor
        # metadata is a separate finding, not part of the factor call.
        f = type(f)(k(int(c)) for c in f)
    tools = importlib.import_module(module.__name__ + ".polys.factortools")
    config = importlib.import_module(module.__name__ + ".polys.polyconfig")
    try:
        with config.using(**(flags or {})):
            return "ok", normalize(tools.dup_zz_factor(f, k))
    except Exception as error:  # noqa: BLE001 - compare exact exception protocols
        return type(error).__name__, str(error)
    finally:
        # Both implementations intentionally lack finally in using(). Keep
        # each observation isolated even when the factor operation raises.
        for key in flags or {}:
            config.setup(key)


@pytest.mark.parametrize("name", ["ZZ", "QQ", "GF11", "GF5"])
@pytest.mark.parametrize("source", SOURCES)
@pytest.mark.parametrize("raw", [False, True])
def test_factor_source_domains(name, source, raw):
    assert observe(sympy_bela, name, source, raw) == observe(sympy, name, source, raw)


@pytest.mark.parametrize("name", ["GF11", "GF5"])
@pytest.mark.parametrize("source", ["[0,0,0]", "[0,0,1]"])
@pytest.mark.parametrize("raw", [True, False])
def test_modular_conversion_strips_before_squarefree_part(name, source, raw):
    assert observe(sympy_bela, name, source, raw) == observe(sympy, name, source, raw)


@pytest.mark.parametrize("source", ["[1,0,1]", "[1,1,1]"])
def test_characteristic_two_cyclotomic_collision(source):
    assert observe(sympy_bela, "GF2", source, True) == observe(sympy, "GF2", source, True)


@pytest.mark.parametrize("name", ["QQ", "GF11"])
@pytest.mark.parametrize(
    ("source", "flags"),
    [
        ("[1,0,1]", {"USE_CYCLOTOMIC_FACTOR": False}),
        ("[1,2,2]", {"USE_IRREDUCIBLE_IN_FACTOR": True}),
    ],
)
def test_factor_domain_configuration_paths(name, source, flags):
    assert observe(sympy_bela, name, source, True, flags) == observe(
        sympy, name, source, True, flags
    )


@pytest.mark.parametrize("name", ["ZZ", "QQ", "GF11"])
@pytest.mark.parametrize("source", ["[1.0,1]", "[[1],1]", "[None,1]"])
def test_content_reads_domain_specific_scalar_protocols(name, source):
    assert observe(sympy_bela, name, source, True) == observe(sympy, name, source, True)
