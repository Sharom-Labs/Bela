"""manualintegrate trig-power patterns (make_wilds, sincos/tansec/cotcsc_pattern):
wild exclusions and predicates, pattern matches and argument binding vs SymPy."""

import importlib
import inspect

import pytest
from compat_imports import import_compat

FAMILIES = [
    ("sincos_pattern", "sin", "cos"),
    ("tansec_pattern", "tan", "sec"),
    ("cotcsc_pattern", "cot", "csc"),
]


def module(lib):
    return importlib.import_module(f"{lib}.integrals.manualintegrate")


def raw(lib, name):
    fn = getattr(module(lib), name)
    return getattr(fn, "__wrapped__", fn)


def outcome(fn, *args, **kwargs):
    try:
        return "ok", fn(*args, **kwargs)
    except Exception as exc:  # noqa: BLE001 -- differential public exceptions
        return type(exc).__name__, str(exc)


@pytest.mark.parametrize("name", ["make_wilds", *(name for name, _, _ in FAMILIES)])
def test_signatures(name):
    assert str(inspect.signature(getattr(module("sympy_bela"), name))) == str(
        inspect.signature(getattr(module("sympy"), name))
    )


@pytest.mark.parametrize("name", ["make_wilds", *(name for name, _, _ in FAMILIES)])
@pytest.mark.parametrize("symbol", ["x", "y", "x + y"])
def test_real_wilds_and_patterns(name, symbol):
    def run(lib):
        root = import_compat(lib)
        mod = module(lib)
        x = root.sympify(symbol)
        values = getattr(mod, name)(x)
        wilds = values if name == "make_wilds" else values[1:]
        assert len(wilds) == 4
        snapshot = []
        for i, w in enumerate(wilds):
            assert w.exclude == (x,)
            properties = w.properties
            assert len(properties) == (0 if i < 2 else 1)
            if properties:
                pred = properties[0]
                assert pred.__name__ == "<lambda>"
                assert str(inspect.signature(pred)) == "(n)"
                snapshot.append(
                    [
                        pred(value)
                        for value in [root.Integer(2), root.Rational(1, 2), 2, True, x]
                    ]
                )
        if name != "make_wilds":
            return str(values[0]), [str(w) for w in wilds], snapshot
        return [str(w) for w in wilds], snapshot

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("family", FAMILIES, ids=lambda f: f[0])
@pytest.mark.parametrize("powers", [(2, 3), (-3, 2)])
def test_actual_pattern_matching(family, powers):
    name, left, right = family

    def run(lib):
        root = import_compat(lib)
        x = root.Symbol("matching_x")
        pattern = getattr(module(lib), name)(x)[0]
        expression = (
            getattr(root, left)(2 * x) ** powers[0]
            * getattr(root, right)(3 * x) ** powers[1]
        )
        match = expression.match(pattern)
        assert match is not None
        return sorted((str(k), str(v)) for k, v in match.items())

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("name", ["make_wilds", *(name for name, _, _ in FAMILIES)])
@pytest.mark.parametrize(
    "args,kwargs",
    [([], {}), ([None, None], {}), ([], {"unknown": None}), ([None], {"symbol": None})],
)
def test_binding(name, args, kwargs):
    assert outcome(raw("sympy_bela", name), *args, **kwargs) == outcome(
        raw("sympy", name), *args, **kwargs
    )
