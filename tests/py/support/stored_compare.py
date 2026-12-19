"""Compare a bela outcome with SymPy's stored outcome of the same code.

``outcome(lib)`` runs the case with a library module (``sympy_bela.sympy`` or,
only when the reference is refreshed, ``sympy``) and returns JSON data:
tuples come back from storage as lists, so the bela side is compared
after the same round trip.
"""

import importlib
import json


def jsonable(value):
    return json.loads(json.dumps(value, allow_nan=False))


def tagged(value):
    """Reference inputs for case arguments: a ``str`` subclass (the case
    tables' ``E``, ``T``, ...) keeps its class name, a tuple its kind, and
    anything else not JSON becomes its repr."""
    if isinstance(value, str):
        return value if type(value) is str else [type(value).__name__, str(value)]
    if isinstance(value, tuple):
        return ["tuple", [tagged(v) for v in value]]
    if isinstance(value, list):
        return [tagged(v) for v in value]
    if isinstance(value, dict):
        return {str(k): tagged(v) for k, v in value.items()}
    if value is None or isinstance(value, (bool, int, float)):
        return value
    return repr(value)


def stored_outcome(stored_sympy_reference, expression, inputs, outcome):
    """SymPy's stored ``outcome(sympy)``, computed only in refresh mode."""
    return stored_sympy_reference(
        expression, inputs, lambda: outcome(importlib.import_module("sympy"))
    )


def assert_same_as_sympy(stored_sympy_reference, expression, inputs, outcome):
    expected = stored_outcome(stored_sympy_reference, expression, inputs, outcome)
    assert jsonable(outcome(importlib.import_module("sympy_bela.sympy"))) == expected
    return expected
