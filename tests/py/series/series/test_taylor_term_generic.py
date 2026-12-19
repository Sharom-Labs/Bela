"""`Function.taylor_term`'s general method (differentiating n times) for
functions without their own taylor_term, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public


def user_functions(M):
    class my_sin(M.Function):
        def fdiff(self, argindex=1):
            return M.cos(self.args[0])

        @classmethod
        def eval(cls, arg):
            if M.sympify(arg) == 0:
                return M.S.Zero

    class my_tanh(M.Function):
        def fdiff(self, argindex=1):
            return 1 - my_tanh(self.args[0]) ** 2

        @classmethod
        def eval(cls, arg):
            if M.sympify(arg) == 0:
                return M.S.Zero

    return my_sin, my_tanh


CASES = [
    "factorial(x).series(x, 0, 3)",
    "factorial(x).series(x, 0, 4)",
    "factorial(2*x).series(x, 0, 3)",
    "my_sin(x).series(x, 0, 8)",
    "my_tanh(x).series(x, 0, 6)",
    "my_sin(x**2).series(x, 0, 7)",
]


def run(M, c):
    ns = public(M)
    ns["x"] = M.Symbol("x")
    ns["my_sin"], ns["my_tanh"] = user_functions(M)
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
