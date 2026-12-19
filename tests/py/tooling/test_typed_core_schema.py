"""Exercise the unchanged compatibility route for each schema example."""

import json
from pathlib import Path

import pytest
import sympy_bela.sympy as sympy_bela

ROOT = Path(__file__).resolve().parents[3]
ROWS = ROOT / "crates/bela-operation-schema/src/core_typed.tsv"


def fixture_rows():
    return [
        line.split("\t")
        for line in ROWS.read_text().splitlines()
        if line and not line.startswith("#")
    ]


def env(lib):
    from importlib import import_module

    namespace = dict(vars(lib))
    namespace.update(zip("xyzab", lib.symbols("x y z a b"), strict=True))
    for module, name in [
        ("utilities.lambdify", "lambdastr"),
        ("parsing.sympy_parser", "parse_expr"),
    ]:
        namespace[name] = getattr(import_module(f"{lib.__name__}.{module}"), name)
    return namespace


def represent(lib, value):
    if isinstance(value, (list, tuple)):
        return tuple(represent(lib, x) for x in value)
    if isinstance(value, (int, str)):
        return value
    return str(value), lib.srepr(value)


@pytest.mark.parametrize(
    "operation,expression",
    [(r[0], r[8]) for r in fixture_rows()],
    ids=[r[0] for r in fixture_rows()],
)
def test_typed_core_compatibility(operation, expression, stored_sympy_reference):
    def refresh():
        import sympy

        return represent(sympy, eval(expression, env(sympy)))

    expected = stored_sympy_reference(
        "represent(sympy, eval(expression))", {"expression": expression}, refresh
    )
    actual = represent(sympy_bela, eval(expression, env(sympy_bela)))
    # Stored answers are JSON: tuples come back as lists.
    assert json.loads(json.dumps(actual)) == expected, operation
