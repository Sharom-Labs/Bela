"""Scoped source correction for a numeric real-decomposition no-progress loop."""

import inspect
import textwrap
from contextlib import contextmanager
from functools import wraps
from unittest.mock import patch

import sympy as S


@contextmanager
def reference_round_real_projection():
    original = S.Expr.round
    source = textwrap.dedent(inspect.getsource(original))
    needle = "if i.equals(0):\n            return r.round(n)"
    assert source.count(needle) == 1, "source round real-decomposition step drifted"
    source = source.replace(
        needle,
        "if i.equals(0):\n"
        "            if r == x:\n"
        "                _projection_hits.append(x)\n"
        "                r = _reference_re(x, evaluate=False)\n"
        "            return r.round(n)",
    )
    # Do not shadow the builtin round used by the original method's body.
    source = source.replace("def round(", "def reference_round(", 1)
    hits = []
    namespace = dict(original.__globals__)
    namespace.update(_projection_hits=hits, _reference_re=S.re)
    # Only the locally inspected library method, never fixture/user code.
    exec(compile(source, "<round-real-projection-reference>", "exec"), namespace)  # noqa: S102
    replacement = wraps(original)(namespace["reference_round"])
    with patch.object(S.Expr, "round", replacement):
        yield hits
