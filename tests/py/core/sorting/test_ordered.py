"""``ordered`` of sequences that are not all expressions (lists, tuples,
dicts, strings) against SymPy: ordered by ``_nodes`` and then
``default_sort_key``, the items kept as they are."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "list(ordered([[2], [1, 3], [1]]))",
    "list(ordered([(x, 1), (1,), (y,)]))",
    "list(ordered([{1: 2}, [3], 5, 'a']))",
    "list(ordered([2.5, x, 1]))",
    "list(ordered([[x + 1], [x], [2*x]]))",
    "list(ordered([frozenset([1, 2]), {3}]))",
    "list(ordered([x, y, 3, Rational(1, 2)]))",
    "list(ordered([[2], [1]], keys=len))",
    "list(ordered([x, [1], 'b', 5, (2,)]))",
    "list(ordered(['b', 'a', 'c']))",
    "sorted([[x], 'a', 2, (y,)], key=default_sort_key)",
    "[_nodes(e) for e in ([1, [2, x]], {1: x}, 'abc', 2.5, Float(2.5), x + 1)]",
    "(x**2 + 2*x*I + 3).as_ordered_terms(data=True)",
    "(x*sin(x) + pi*x + Float(2.5)).as_ordered_terms(data=True)",
    "(1 - x).as_ordered_terms(data=True)",
    "(x**2*y**2 + x*y**4 + y + 2).as_ordered_terms(order='rev-grlex', data=True)",
    "(x + O(x**2)).as_ordered_terms(data=True)",
]


def run(M, src):
    ns = dict(vars(M))
    ns["_nodes"] = __import__(f"{M.__name__}.core.sorting", fromlist=["_nodes"])._nodes
    ns.update({k: M.Symbol(k) for k in "xy"})
    try:
        return repr(eval(src, ns))
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
