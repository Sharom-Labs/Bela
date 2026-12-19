"""Isolate #28231's existing comparable-before-integer conversion guard."""

import hashlib
import inspect
import textwrap
from contextlib import contextmanager

from sympy import Expr
from sympy.core.cache import clear_cache


@contextmanager
def reference_integer_comparable():
    original = Expr.__int__
    source = inspect.getsource(original)
    assert hashlib.sha256(source.encode()).hexdigest() == (
        "5bc61e32205d5fcd2d0fda37d8679fec91df43562e4e029a056f9ed7f5688b83"
    ), "review #28231 after reference source drift"
    old = "        r = self.round(2)"
    new = (
        "        if not self.is_comparable:\n"
        '            raise TypeError("Cannot convert non-comparable expression to int")\n'
        + old
    )
    assert source.count(old) == 1
    namespace = dict(original.__globals__)
    # No adoption of master's separate round(15) refinement or renderers.
    # Only this original prerequisite, before the first round callback.
    exec(textwrap.dedent(source.replace(old, new)), namespace)  # noqa: S102
    clear_cache()
    Expr.__int__ = namespace["__int__"]
    try:
        yield
    finally:
        Expr.__int__ = original
        clear_cache()
