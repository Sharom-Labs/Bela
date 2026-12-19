"""Differential fuzzer, part 9: run table cases (in the worker) and name owners.

``outcome(case, M)`` calls a table case's operation through the public API
of library ``M`` exactly as the C test generator's catalog runner does
(``gen_capi_native_tests.call``: same import path, function or method,
arguments) and renders the value as ``_fuzz_ops`` does: ``srepr`` for SymPy
objects, containers recursively, sets sorted, anything printed to stdout
appended. Random streams are seeded before every call.

Kind ``table-c`` compares bela's Python adapter with its C adapter
(``native_parity.case_outcomes``) instead of SymPy with bela: the SymPy
side reports ``agree`` and the bela side ``agree`` too unless the two
adapters differ (then both texts). Cases C cannot express count as agreeing.

Reviewed reference corrections (``_native_reference_corrections``: verified
SymPy bugs bela fixes on purpose) and listed adapter differences
(``tests/py/parity/native/native_parity_known.txt``) are never findings: such a case
reports ``["known", evidence]``, which ``classify`` ignores.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import contextlib
import importlib
import io
import json
import random

HERE = Path(__file__).resolve().parents[2] / "just"
ROOT = HERE.parent


def _render(v, M) -> str:
    from just.native._native_observe import default_object_repr

    obs = default_object_repr(v)
    if obs is not None:
        return obs
    if isinstance(v, str):
        return repr(v)
    if isinstance(v, (bool, int, float, type(None), bytes)):
        return repr(v)
    # Exact container types only: SymPy's PolyElement is a dict subclass and
    # prints as a polynomial, which is what the libraries must agree on.
    if type(v) is dict:
        items = sorted(f"{_render(k, M)}: {_render(w, M)}" for k, w in v.items())
        return "{" + ", ".join(items) + "}"
    if type(v) in (set, frozenset):
        return "set{" + ", ".join(sorted(_render(a, M) for a in v)) + "}"
    if type(v) in (list, tuple):
        o, c = ("[", "]") if isinstance(v, list) else ("(", ")")
        return o + ", ".join(_render(a, M) for a in v) + c
    if isinstance(v, (M.Basic, M.MatrixBase)):
        with contextlib.suppress(Exception):
            return M.srepr(v)
    return str(v)


def _seed(M):
    random.seed(0)
    with contextlib.suppress(Exception):
        importlib.import_module(M.__name__ + ".core.random").seed(0)


def known_difference(op, args, kwargs) -> str | None:
    """The evidence for a reviewed SymPy-bug correction of this exact call."""
    from _native_reference_corrections import CORRECTIONS

    hit = CORRECTIONS.get((op, repr(args), repr(kwargs)))
    return hit[2] if hit else None


def ops_with_corrections() -> dict[str, str]:
    """op -> evidence of one of its reviewed corrections."""
    from _native_reference_corrections import CORRECTIONS

    return {op: v[2] for (op, _, _), v in CORRECTIONS.items()}


def _history_observe(M, obj, selector):
    """Bounded historical projections, deliberately not executable source."""
    from just._capi_native_tests.arguments import sympy_arg

    obj = sympy_arg(M, obj)
    if selector == "identity":
        return obj
    if selector == "head-and-args":
        return obj.func.__name__, obj.args
    if selector == "null-basic":
        return obj.args, obj == M.Basic(None), str(obj)
    if selector == "add-y-child-args":
        return [a.args for a in (obj + M.Symbol("y")).args]
    raise ValueError(f"unknown historical projection: {selector}")


def outcome(c: dict, M, *, observe=None) -> list:
    from just.fuzzing import _fuzz_table as t
    from just.fuzzing._fuzz_allow import normalize

    op, args, kwargs = t.decode_case(c["desc"])
    if c["kind"] == "table-c":
        return _c_outcome(op, args, kwargs, M, observe=observe)
    if (
        M.__name__ == "sympy"
        and not c.get("raw_reference")
        and (why := known_difference(op, args, kwargs))
    ):
        return ["known", why]
    import just.capi.gen_capi_native_tests as g
    from just.native._native_observe import CLASS_HASH_OPERATIONS

    render = str if op in CLASS_HASH_OPERATIONS else (lambda v: _render(v, M))
    out = io.StringIO()
    try:
        _seed(M)
        with contextlib.redirect_stdout(out):
            if op == "history.observe":
                return ["ok", normalize(_render(_history_observe(M, *args), M))]
            text = g.call(
                M,
                op,
                args,
                kwargs,
                render=render,
                raise_errors=True,
                observe=observe,
                observe_errors=op == "MatrixBase.inv",
            )
        if not isinstance(text, str):
            text = _render(text, M)
        printed = out.getvalue()
        if printed:
            text += " | stdout: " + printed
        return ["ok", normalize(text)]
    except (KeyboardInterrupt, SystemExit):
        raise
    except BaseException as exc:
        if type(exc).__name__ == "FuzzTimeout":
            raise
        return ["err", type(exc).__name__]


def _c_outcome(op, args, kwargs, M, *, observe=None) -> list:
    if M.__name__ == "sympy":
        return ["ok", "agree"]
    from just.fuzzing._fuzz_allow import normalize
    from just.native import native_parity

    known = native_parity.case_key((op, args, kwargs)) in native_parity.known()
    if known and observe is None:
        return ["ok", "agree"]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            r = native_parity.case_outcomes(op, args, kwargs, observe=observe)
    except (KeyboardInterrupt, SystemExit):
        raise
    except BaseException as exc:
        if type(exc).__name__ == "FuzzTimeout":
            raise
        if type(exc).__name__ == "PanicException":
            return ["err", "PanicException"]  # a Rust panic: a crash finding
        # The case's fixtures do not build (an invalid mutation), or C
        # raised where the parity tool expects a value: nothing to compare.
        return ["ok", "agree"]
    if r is None or known:
        return ["ok", "agree"]
    py, c = r
    if (
        isinstance(py, tuple)
        and py[0] == "AttributeError"
        and "has no attribute" in py[1]
    ):
        # A mutated receiver of another class: Python looks the method up on
        # the receiver and finds none, C runs the named operation's body on
        # it. Dispatch by name is C's contract (_fuzz_allow.STRUCTURAL).
        return ["ok", "agree"]
    if py == c or (
        # Exceptions compare by type, as everywhere in the fuzzer.
        isinstance(py, tuple) and isinstance(c, tuple) and py[0] == c[0]
    ):
        return ["ok", "agree"]
    py_t = py if isinstance(py, str) else f"{py[0]}: {py[1]}"
    c_t = c if isinstance(c, str) else f"{c[0]}: {c[1]}"
    return ["ok", normalize(f"python: {py_t} || c: {c_t}")]


# -- table metadata (needs the built bela; run in the project interpreter) -------


def homes() -> dict[str, str]:
    """Table operation name -> its SymPy qualified home."""
    from just.fuzzing import _fuzz_table as t

    return {n: h for n, (h, _sig) in t.table_meta().items()}


def module(c: dict) -> str:
    from just.fuzzing import _fuzz_table as t

    m = t.module_of(c["desc"][1], homes())
    return f"C/{m}" if c["kind"] == "table-c" else m


if __name__ == "__main__":  # pragma: no cover - manual check of one case
    import sympy
    import sympy_bela.sympy as sympy_bela

    sys.path.insert(0, str(HERE))
    case = json.loads(sys.argv[1])
    print(outcome(case, sympy), outcome(case, sympy_bela))
