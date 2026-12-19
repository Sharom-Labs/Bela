"""Memoizing expressions with quantum objects: bela's own classes are
memoized (as SymPy's cacheit), a user's class with methods never is."""

from sympy_bela.sympy import expand, symbols
from sympy_bela.sympy.physics.quantum import Dagger, Operator, TensorProduct, qapply
from sympy_bela.sympy.physics.quantum.boson import BosonOp
from sympy_bela.sympy.physics.quantum.gate import CNOT, H, X
from sympy_bela.sympy.physics.quantum.qubit import Qubit


def test_builtin_results_repeat():
    a, b = symbols("a b")
    A = BosonOp("A_memo")
    e = (a * A + b * Dagger(A)) ** 2
    first = e.expand()
    assert e.expand() == first
    t = TensorProduct(a * A + b, A)
    assert t.expand(tensorproduct=True) == t.expand(tensorproduct=True)
    g = H(0) * CNOT(0, 1) * X(1) * Qubit("00")
    assert qapply(g) == qapply(g)


def test_user_hooks_are_called_each_time():
    state = {"n": 0}

    class Counting(Operator):
        def _eval_expand_basic(self, **hints):
            state["n"] += 1
            return self

    x = symbols("x")
    e = x * Counting("C_memo") + Counting("C_memo") * x
    expand(e)
    n = state["n"]
    assert n > 0
    expand(e)
    assert state["n"] == 2 * n
