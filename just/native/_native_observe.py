"""Stable observations of default object reprs in cross-runtime tests.

Addresses are allocator history, not comparable values. This is observation
only: arguments still construct fresh objects and public reprs are unchanged.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


CLASS_HASH_OPERATIONS = {
    "MonomialOrder.__hash__": None,
    "ProductOrder.__hash__": "args",
    "InverseOrder.__hash__": "O",
}
CLASS_HASH_OBSERVATION = "<runtime class-identity hash>"

# Stored compatibility references for a series use the public expression
# view. The differential test compares the original polynomial instead.
RESULT_METHODS = {"rs_series": ("as_expr", "PolyElement.as_expr")}


def project_result(operation, result):
    """A shared structural observation, not a replacement result or oracle."""
    if operation in RESULT_METHODS:
        method, _native_operation = RESULT_METHODS[operation]
        return getattr(result, method)()
    return result


def class_hash_result(operation, receiver, result):
    """Check the hash law in its own runtime, not allocator-dependent integers."""
    field = CLASS_HASH_OPERATIONS[operation]
    data = receiver.__class__
    if field is not None:
        data = (data, getattr(receiver, field))
    assert type(result) is int and result == hash(data), (operation, result, data)
    return CLASS_HASH_OBSERVATION


def default_object_repr(value):
    cls = type(value)
    if cls.__repr__ is not object.__repr__ or cls.__str__ is not object.__str__:
        return None
    module = cls.__module__
    if module.startswith("sympy_bela."):
        module = "sympy." + module[len("sympy_bela.") :]
    return f"<{module}.{cls.__qualname__} object>"


def default_reprs_in_sequence(value):
    """Observe default repr leaves inside exact tuple/list results structurally.

    Unlike top-level str(), sequence repr uses each leaf's __repr__, even when
    that leaf defines a meaningful __str__. No public result is changed.
    """

    if type(value) not in (tuple, list):
        return None
    active = set()

    def contains_default(item):
        if type(item) not in (tuple, list):
            return type(item).__repr__ is object.__repr__
        if id(item) in active:
            return False
        active.add(id(item))
        try:
            return any(contains_default(child) for child in item)
        finally:
            active.remove(id(item))

    # Do not invoke a custom repr twice when no observation is needed.
    if not contains_default(value):
        return None

    def visit(item):
        if type(item) in (tuple, list):
            if id(item) in active:
                return "(...)" if type(item) is tuple else "[...]"
            active.add(id(item))
            try:
                text = ", ".join(visit(child) for child in item)
                if type(item) is tuple:
                    return "(" + text + ("," if len(item) == 1 else "") + ")"
                return "[" + text + "]"
            finally:
                active.remove(id(item))
        cls = type(item)
        if cls.__repr__ is object.__repr__:
            module = cls.__module__
            if module.startswith("sympy_bela."):
                module = "sympy." + module[len("sympy_bela.") :]
            return f"<{module}.{cls.__qualname__} object>"
        return repr(item)

    return visit(value)
