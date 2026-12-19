"""The pretty_symbology helpers (xobj, vobj, hobj, xsym, pretty_atom,
pretty_symbol, annotated, center, ...) under both Unicode settings,
including their errors, against SymPy's."""

import importlib
import inspect

import pytest


def module(library):
    return importlib.import_module(library + ".printing.pretty.pretty_symbology")


@pytest.fixture(autouse=True)
def unicode_state():
    states = [
        (module(lib), module(lib).pretty_use_unicode()) for lib in ("sympy", "sympy_bela")
    ]
    yield
    for sym, value in states:
        sym.pretty_use_unicode(value)


def outcome(function, *args):
    try:
        return "ok", function(*args)
    except Exception as error:  # noqa: BLE001 - exact error parity is the assertion
        return type(error).__name__, str(error)


CASES = [
    ("xobj", ("|", 1)),
    ("xobj", ("(", 4)),
    ("xobj", ("?", 2)),
    ("vobj", ("{", 5)),
    ("vobj", ("|", 0)),
    ("hobj", ("-", 4)),
    ("hobj", ("?", 4)),
    ("hobj", ("-", -1)),
    ("xsym", ("==",)),
    ("xsym", ("?",)),
    ("pretty_atom", ("Pi", "pi")),
    ("pretty_atom", ("missing",)),
    ("pretty_symbol", ("alpha_12",)),
    ("pretty_symbol", ("x", True)),
    ("annotated", ("F",)),
    ("annotated", ("G",)),
    ("annotated", ("FF",)),
    ("is_combining", ("\u0302",)),
    ("is_combining", ("x",)),
    ("is_combining", ("",)),
    ("center_accent", ("abcd", "\u0302")),
    ("line_width", ("x\u0302y",)),
    ("is_subscriptable_in_unicode", ("123",)),
    ("is_subscriptable_in_unicode", (["1", "x"],)),
    ("center_pad", (2, 7, "--")),
    ("center_pad", (-2, -1, "")),
    ("center_pad", (4, 2)),
    ("center", ("x\u0302", 6, "ab")),
    ("center", ("long", 1)),
]


@pytest.mark.parametrize("unicode", [False, True])
@pytest.mark.parametrize(("name", "args"), CASES)
def test_reference_and_c_reach(name, args, unicode):
    reference, native = module("sympy"), module("sympy_bela")
    reference.pretty_use_unicode(unicode)
    native.pretty_use_unicode(unicode)
    expected = outcome(getattr(reference, name), *args)
    assert outcome(getattr(native, name), *args) == expected


# The other helpers' signatures are guarded by api_surface_conforming.txt.
@pytest.mark.parametrize(
    "name",
    [
        "center_accent",
        "is_combining",
        "is_subscriptable_in_unicode",
        "line_width",
        "pretty_atom",
        "xobj",
    ],
)
def test_public_signatures_and_table_identity(name):
    function = getattr(module("sympy_bela"), name)
    # The old PyO3 adapter spelled this parameter `s`, not SymPy's `sym`.
    expected = (
        "(s)"
        if name == "is_combining"
        else str(inspect.signature(getattr(module("sympy"), name)))
    )
    assert str(inspect.signature(function)) == expected
