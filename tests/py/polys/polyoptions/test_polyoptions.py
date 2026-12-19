"""Poly options (``polys.polyoptions``): preprocess errors, poly_from_expr and Options.clone."""

import importlib
import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as s
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy.polys import polyoptions as o

x, y = s.symbols("x y")
out = {}


def case(name, f):
    try:
        out[name] = ["value", repr(f())]
    except Exception as e:  # noqa: BLE001 - snapshot records exact exception type
        out[name] = ["error", type(e).__name__, str(e)]


for name, fn in {
    "bool_bad": lambda: o.Expand.preprocess(2),
    "gens_duplicate": lambda: o.Gens.preprocess((x, x)),
    "wrt_missing": lambda: o.Wrt.preprocess("x,"),
    "wrt_whitespace": lambda: o.Wrt.preprocess("  x, y  z"),
    "sort_int": lambda: o.Sort.preprocess(1),
    "domain_composite": lambda: o.Domain.preprocess("QQ[x,y]"),
    "defaults": lambda: o.Options((), {"defaults": {"field": True}}),
    "option_bad": lambda: o.Options((), {"not_an_option": True}),
    "option_key_int": lambda: o.Options((), {1: True}),
    "method_surrogate": lambda: o.Method.preprocess(chr(0xD800)),
    "wrt_surrogate": lambda: o.Wrt.preprocess(chr(0xD800)),
    "modulus": lambda: o.Options((), {"modulus": 5}),
    "extension_empty": lambda: o.Options((), {"extension": []}),
    "split": lambda: o.Options((), {"split": False}),
    "strict_flag": lambda: o.Options((), {"auto": False}, strict=True),
    "extension_sqrt2": lambda: o.Extension.preprocess([s.sqrt(2)]),
    "poly_const": lambda: s.polys.polytools.poly_from_expr("1+1"),
    "poly_expr": lambda: s.polys.polytools.poly_from_expr(x + y, x, y),
    "poly_domain": lambda: s.polys.polytools.poly_from_expr(s.Poly(x, x, domain="QQ")),
}.items():
    case(name, fn)


def test_option_preprocess_and_poly_from_expr_snapshot():
    expected = json.loads(
        (Path(__file__).with_name("data") / "polyoptions_behavior.json").read_text()
    )
    assert out == expected


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_real_options_and_subclass_clone(lib):
    options = importlib.import_module(lib.__name__ + ".polys.polyoptions").Options
    x = lib.Symbol("x")
    original = options((x,), {"expand": False})
    result = original.clone({"expand": True})
    assert type(result) is options
    assert original.expand is False and result.expand is True

    class Child(options):
        pass

    owner = Child((x,), {"expand": False})
    result = owner.clone({"expand": True})
    assert type(result) is Child
    assert owner.expand is False and result.expand is True
