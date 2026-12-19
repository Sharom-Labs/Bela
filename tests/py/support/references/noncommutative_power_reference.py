"""Isolate the existing #28893 adoption with 1.14's other algorithms intact."""

import hashlib
import inspect
import textwrap
from contextlib import contextmanager

from sympy import Pow
from sympy.core.cache import clear_cache


@contextmanager
def reference_noncommutative_power():
    original = Pow._eval_derivative
    source = inspect.getsource(original)
    assert hashlib.sha256(source.encode()).hexdigest() == (
        "e39cd8fd8ee9595ca5f5ebcf28e10e7ce54bf8edc03aeb0a6242e54e3b0673c5"
    ), "review #28893 after reference source drift"
    old = "        dbase = self.base.diff(s)"
    new = "        if not self.base.is_commutative:\n            return None\n" + old
    assert source.count(old) == 1
    namespace = dict(original.__globals__)
    # Exactly the pinned master guard. No output transformation and no Native
    # calls; the complete method AST was checked against master in batch69.
    exec(textwrap.dedent(source.replace(old, new)), namespace)  # noqa: S102
    clear_cache()
    Pow._eval_derivative = namespace["_eval_derivative"]
    try:
        yield
    finally:
        Pow._eval_derivative = original
        clear_cache()
