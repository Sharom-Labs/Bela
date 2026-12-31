"""Every shared-table operation with a SymPy home has SymPy's public signature.

For each entry of ``sympy_bela._sympy_bela._native_ops()`` whose home is a SymPy path,
the object at that path in ``sympy_bela`` must be reachable and, where SymPy has
the same path, carry SymPy's signature: parameter names, kinds and defaults
(annotations ignored).

Operations are grouped by SymPy subpackage, one test per group, so the table's
~7,000 entries cost a few dozen test items. ``KNOWN_GAPS`` lists operations
that currently differ; remove an entry when it is fixed (the test says so).
"""

import importlib
import inspect
import re
from collections import defaultdict

import pytest
from sympy_bela import _sympy_bela

# Operation name -> what differs today. Keep sorted; delete entries as fixed.
KNOWN_GAPS = {
    "Basic.count_ops": "signature differs",
    "ComplexField.from_sympy": "signature differs",
    "ComplexField.is_negative": "signature differs",
    "ComplexField.is_nonnegative": "signature differs",
    "ComplexField.is_nonpositive": "signature differs",
    "ComplexField.is_positive": "signature differs",
    "ComplexField.to_sympy": "signature differs",
    "DDM.lll": "signature differs",
    "DDM.lll_transform": "signature differs",
    "ExpressionRawDomain.convert_from": "signature differs",
    "Float.__new__": "signature differs",
    "Float._new": "signature differs",
    "FracElement.__add__": "signature differs",
    "FracElement.__mul__": "signature differs",
    "FracElement.__radd__": "signature differs",
    "FracElement.__rmul__": "signature differs",
    "FracElement.__rsub__": "signature differs",
    "FracElement.__rtruediv__": "signature differs",
    "FracElement.__sub__": "signature differs",
    "FracElement.__truediv__": "signature differs",
    "FracElement.compose": "signature differs",
    "FracElement.evaluate": "signature differs",
    "FracElement.subs": "signature differs",
    "FracElement.to_poly": "signature differs",
    "FracField.__new__": "signature differs",
    "Integer.__new__": "signature differs",
    "MatrixBase.eigenvals": "signature differs",
    "MatrixBase.eigenvects": "signature differs",
    "MatrixBase.jordan_form": "signature differs",
    "MatrixBase.log": "signature differs",
    "MatrixBase.orthogonalize": "signature differs",
    "MatrixEigen.eigenvals": "signature differs",
    "MatrixEigen.eigenvects": "signature differs",
    "MatrixEigen.jordan_form": "signature differs",
    "MatrixSubspaces.orthogonalize": "signature differs",
    "NDimArray._get_tuple_index": "signature differs",
    "PolyElement.__call__": "signature differs",
    "PolyElement.cofactors": "signature differs",
    "PolyElement.deflate": "signature differs",
    "PolyElement.exquo": "signature differs",
    "PolyElement.gcd": "signature differs",
    "PolyElement.inflate": "signature differs",
    "PolyElement.mul_monom": "signature differs",
    "PolyElement.mul_term": "signature differs",
    "PolyElement.quo": "signature differs",
    "PolyElement.quo_term": "signature differs",
    "PolyElement.rem": "signature differs",
    "PolyRing.__getitem__": "signature differs",
    "PolyRing.__new__": "signature differs",
    "PolyRing.add": "signature differs",
    "PolyRing.drop": "signature differs",
    "PolyRing.drop_to_ground": "signature differs",
    "PolyRing.mul": "signature differs",
    "PolyRing.to_ground": "signature differs",
    "PuiseuxPoly.__pow__": "signature differs",
    "PuiseuxPoly.__str__": "signature differs",
    "PuiseuxRing.__str__": "signature differs",
    "PythonMPQ.__new__": "signature differs",
    "Rational.__new__": "signature differs",
    "RealField.from_sympy": "signature differs",
    "RealField.to_sympy": "signature differs",
    "Sieve.__new__": "signature differs",
    "SubModule.multiply_ideal": "signature differs",
    "Subs.evalf": "signature differs",
    "_atan": "signature differs",
    "_evalf_with_bounded_error": "signature differs",
    "_keep_coeff": "signature differs",
    "_monotonic_sign": "signature differs",
    "_slim_ph4_fu": "not reachable",
    "rl.flatten": "signature differs",
    "rl.rm_id": "signature differs",
    "rl.sort": "signature differs",
    "slim_pr2.pretty.is_combining": "signature differs",
    "strategies.greedy": "signature differs",
    "strategies.minimize": "signature differs",
    "treeapply": "signature differs",
}


def _public(lib, path):
    parts = path.split(".")
    for cut in range(len(parts) - 1, 0, -1):
        try:
            obj = importlib.import_module(".".join([lib, *parts[1:cut]]))
        except ImportError:
            continue
        for part in parts[cut:]:
            obj = getattr(obj, part)
        return obj
    raise LookupError(path)


def _parameters(obj):
    out = []
    for p in inspect.signature(obj).parameters.values():
        default = p.default
        if default is not inspect.Parameter.empty:
            default = re.sub(r" at 0x[0-9a-fA-F]+", "", repr(default))
        out.append((p.name, p.kind, default))
    return out


def _problem(home):
    """Return why the public object at ``home`` is wrong, or None."""
    try:
        obj = _public("sympy_bela", home)
    except (AttributeError, LookupError) as error:
        return f"not reachable: {error}"
    try:
        reference = _public("sympy", home)
    except (AttributeError, LookupError):
        return None
    if isinstance(reference, property) or not callable(reference):
        return None
    actual, expected = _parameters(obj), _parameters(reference)
    if actual[-1:] == [("bela", inspect.Parameter.KEYWORD_ONLY, "None")]:
        actual.pop()  # Bela's own options
    if actual != expected:
        return f"signature {actual} != SymPy {expected}"
    return None


def _groups():
    groups = defaultdict(list)
    for name, home, _signature in _sympy_bela._native_ops():
        if home.startswith("sympy.") and "<locals>" not in home:
            groups[home.split(".")[1]].append((name, home))
    return groups


GROUPS = _groups()


@pytest.mark.parametrize("group", sorted(GROUPS))
def test_public_homes_have_sympy_signatures(group):
    problems = []
    for name, home in GROUPS[group]:
        problem = _problem(home)
        if name in KNOWN_GAPS:
            if problem is None:
                problems.append(f"{name}: fixed; remove it from KNOWN_GAPS")
        elif problem is not None:
            problems.append(f"{name} ({home}): {problem}")
    assert not problems, "\n".join(problems)
