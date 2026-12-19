"""Source exception classes raised with their own arguments (A6.6, G6):
`SingleODESolver` on the object model, side by side with live SymPy, and
from C (`_obj_*`, no runtime in the kernel)."""

import importlib

MODULES = {
    "sympy": importlib.import_module("sympy.solvers.ode.single"),
    "sympy_bela": importlib.import_module("sympy_bela.solvers.ode.single"),
}


def run(script):
    out = {}
    for name, m in MODULES.items():
        try:
            out[name] = ("ok", script(m))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out[name] = (type(e).__name__, type(e).__mro__[1].__name__, e.args)
    assert out["sympy_bela"] == out["sympy"]
    return out["sympy"]


class Problem:
    eq = "equation"
    order = 2


def test_failed_match_raises_odematcherror_with_its_message():
    def script(m):
        s = m.SingleODESolver(Problem())
        s._matched = False
        s.hint = "review"
        s.get_general_solution()

    r = run(script)
    assert r == (
        "ODEMatchError",
        "NotImplementedError",
        ("review solver cannot solve:\nequation",),
    )


def test_hooks_order_filter_and_caching():
    def script(m):
        class Solver(m.SingleODESolver):
            hint = "probe"

            def _matches(self):
                return True

            def _get_general_solution(self, *, simplify_flag=True):
                return ("solved", simplify_flag)

        s = Solver(Problem())
        r = [s.matches(), s.matches(), s.get_general_solution(simplify=False)]
        t = Solver(Problem())
        t.order = [1]
        r += [t.matches()]
        return r

    run(script)
