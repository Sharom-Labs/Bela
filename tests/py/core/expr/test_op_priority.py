"""``_op_priority`` and ``call_highest_priority``: SymPy's test_priority
Integer subclasses (built by ``Expr.__new__``, given ``p`` afterwards)
against SymPy, beyond the operator results SymPy's own tests assert."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome


def priority_classes(M):
    """test_priority's Integer subclasses: built by ``Expr.__new__`` and
    given ``p`` afterwards, with ``call_highest_priority`` methods."""
    from importlib import import_module

    chp = import_module(M.__name__ + ".core.decorators").call_highest_priority

    class Higher(M.Integer):
        _op_priority = 20.0
        result = M.S.One

        def __new__(cls):
            obj = M.Expr.__new__(cls)
            obj.p = 1
            return obj

        @chp("__rmul__")
        def __mul__(self, other):
            return self.result

        @chp("__mul__")
        def __rmul__(self, other):
            return 2 * self.result

        @chp("__rmod__")
        def __mod__(self, other):
            return self.result

        @chp("__mod__")
        def __rmod__(self, other):
            return 2 * self.result

        @chp("__rfloordiv__")
        def __floordiv__(self, other):
            return self.result

        @chp("__floordiv__")
        def __rfloordiv__(self, other):
            return 2 * self.result

    class Lower(Higher):
        _op_priority = 5.0
        result = M.S.NegativeOne

        def __new__(cls):
            obj = M.Expr.__new__(cls)
            obj.p = -1
            return obj

    return Higher(), Lower()


PRIORITY = [
    "(h.p, h.q, l.p, l.q)",
    "(l**x).args == ((-1)**x).args",
    "divmod(x, l)",
    "x._op_priority",
]  # fmt: skip


def priority(M, src):
    h, l = priority_classes(M)
    try:
        r = eval(src, {"h": h, "l": l, "x": M.Symbol("x")})
        return M.srepr(r) if isinstance(r, M.Basic) else repr(r)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", PRIORITY)
def test_priority_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(
        sympy_reference, "priority " + src, lambda: priority(sympy, src)
    )
    assert priority(sympy_bela, src) == expected
