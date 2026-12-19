"""Scoped exact real-domain metadata before tanh's numerical sign fallback."""

import inspect
import textwrap
from contextlib import contextmanager
from functools import wraps
from unittest.mock import patch

import sympy as S


@contextmanager
def reference_tanh_real_nonzero():
    original = S.tanh._eval_is_zero
    assert S.tanh._prop_handler["zero"] is original
    assert textwrap.dedent(inspect.getsource(original)).strip() == (
        "def _eval_is_zero(self):\n"
        "    arg = self.args[0]\n"
        "    if arg.is_zero:\n"
        "        return True"
    ), "source tanh zero handler drifted"
    hits = []

    @wraps(original)
    def zero(self):
        arg = self.args[0]
        if arg.is_extended_real is True and arg.is_zero is False:
            hits.append(self)
            return False
        return original(self)

    # Assumptions dispatch caches handlers at class creation, so changing
    # only the method attribute would not exercise the corrected algorithm.
    with (
        patch.object(S.tanh, "_eval_is_zero", zero),
        patch.dict(S.tanh._prop_handler, {"zero": zero}),
    ):
        yield hits
