"""Evaluate a source string with bela and with SymPy in a namespace of
array expressions, matrices and indexed objects, for comparing results
(or errors) exactly."""

import importlib
import re
import warnings

from module_namespace import public

MODULES = (
    "tensor.array.expressions",
    "tensor.array.expressions.array_expressions",
    "tensor.array.expressions.from_array_to_matrix",
    "tensor.array.expressions.from_indexed_to_array",
    "tensor.array.expressions.arrayexpr_derivatives",
    "combinatorics",
    "matrices.expressions.hadamard",
    "tensor.functions",
)


def namespace(M):
    ns = public(M, "__")
    for mod in MODULES:
        m = importlib.import_module(f"{M.__name__}.{mod}")
        ns.update(public(m, "__"))
    k, m, n = M.symbols("k m n")
    i, j, l = M.symbols("i j l")
    ns.update(i=i, j=j, k=k, l=l, m=m, n=n)
    for s in "ABCDMNPQX":
        ns[s] = M.MatrixSymbol(s, k, k)
    for s in "abcdxy":
        ns[s] = M.MatrixSymbol(s, k, 1)
    ns.update(
        AS=M.tensor.array.expressions.ArraySymbol("AS", (k, k)),
        BS=M.tensor.array.expressions.ArraySymbol("BS", (k, k)),
        CS=M.tensor.array.expressions.ArraySymbol("CS", (3, 2)),
        VS=M.tensor.array.expressions.ArraySymbol("VS", (k,)),
        I_=M.Identity(k),
        IB=M.IndexedBase("IB"),
    )
    return ns


_DUMMY = re.compile(r"Dummy\('([^']*)', dummy_index=\d+\)")


def show(M, v):
    if isinstance(v, M.Basic):
        return _DUMMY.sub(r"Dummy('\1')", M.srepr(v))
    if isinstance(v, (set, frozenset)):
        return sorted(show(M, i) for i in v)
    if isinstance(v, dict):
        return sorted((show(M, k), show(M, w)) for k, w in v.items())
    if isinstance(v, (list, tuple)):
        return type(v).__name__, [show(M, i) for i in v]
    return repr(v)


def run(M, src):
    ns = namespace(M)
    with warnings.catch_warnings(record=True):
        warnings.simplefilter("always")
        try:
            v = eval(src, ns)
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}"
    return show(M, v)
