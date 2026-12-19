"""Live oracle checks for field calculus and dynamic-symbol printers."""

import builtins
import contextlib
import importlib
import io

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FIELD_CODES = [
    "curl(Vector(0),4)",
    "divergence(Vector(0),4)",
    "gradient(0,N)",
    "curl(0,N)",
    "divergence(0,N)",
    "gradient(0,4)",
    "curl(v,N)",
    "divergence(v,N)",
    "gradient(s,N)",
    "curl(A[0]*A.x+A[1]*A.y,N)",
    "divergence(A[0]*A.x+A[1]*A.y,N)",
    "gradient(A[0]**2+A[1],N)",
    "is_conservative(0)",
    "is_solenoidal(0)",
    "is_conservative(v)",
    "is_solenoidal(v)",
    "is_conservative(gradient(s,N))",
    "is_solenoidal(curl(v,N))",
    "scalar_potential(Vector(0),4)",
    "scalar_potential(gradient(s,N),N)",
    "scalar_potential(v,N)",
    "scalar_potential_difference(s,N,P,Q,O)",
    "scalar_potential_difference(gradient(s,N),N,P,Q,O)",
    "scalar_potential_difference(0,N,P,Q,O)",
]
PRINT_CODES = [
    "vsprint(q)",
    "vsprint(q.diff(t))",
    "vsprint(q.diff(t,5))",
    'vsprint(M.Function("f")(x,t))',
    "vsprint(M.sin(q))",
    'vsstrrepr("q")',
    'vsstrrepr([q,"a"])',
    "vsprint(v)",
    "vlatex(v)",
    "vpprint(v,use_unicode=False,wrap_line=False)",
    "vpprint(v,use_unicode=True,wrap_line=False)",
    "vlatex(q.diff(t)**x*N.x)",
    "vlatex(q.diff(t,2)**x*N.x)",
    "vlatex(q.diff(t,3)**x*N.x)",
    "vlatex(q.diff(t,4)**x*N.x)",
    "vlatex(q.diff(t,5))",
    "vlatex(q**x)",
    "vlatex(M.sin(q)**2)",
    'vlatex(M.Function("r^2")(t).diff(t))',
    'vlatex(M.Function("r__a")(t).diff(t,2))',
    'vlatex(M.Derivative(M.Function("f")(x),x,evaluate=False))',
    "vpprint(q.diff(t,4),use_unicode=True,wrap_line=False)",
    "vpprint(q.diff(t,5),use_unicode=True,wrap_line=False)",
    "vpprint(q.diff(t),use_unicode=False,wrap_line=False)",
]


def run(M, code):
    m = importlib.import_module(M.__name__ + ".physics.vector")
    N = m.ReferenceFrame("N")
    q = m.dynamicsymbols("q")
    t = m.dynamicsymbols._t
    A = N.orientnew("A", "Axis", [q, N.z])
    x = M.Symbol("x")
    s = N[0] ** 2 * N[1] + N[2] ** 3
    v = N[1] * N[2] * N.x + N[0] * N.y + q * N.z
    O = m.Point("O")
    P = O.locatenew("P", N.x + 2 * N.y)
    Q = O.locatenew("Q", 3 * N.x + N.z)

    def norm(value):
        if isinstance(value, (bool, str, int)) or value is None:
            return type(value).__name__, value
        if isinstance(value, m.Vector):
            return str(value), [(M.srepr(mat), str(f)) for mat, f in value.args]
        return M.srepr(value), str(value)

    try:
        value = eval(code, vars(m) | locals())
    except (TypeError, ValueError, AttributeError) as error:
        return type(error).__name__, str(error).replace("sympy_bela.", "sympy.")
    return norm(value)


@pytest.mark.parametrize("code", FIELD_CODES + PRINT_CODES)
def test_fields_and_printing(code):
    assert run(sympy_bela, code) == run(sympy, code)


@pytest.mark.parametrize("value", ("dynamic", "none"))
def test_vprint(value):
    def run(M):
        m = importlib.import_module(M.__name__ + ".physics.vector")
        sentinel = object()
        old = getattr(builtins, "_", sentinel)
        try:
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                result = m.vprint(m.dynamicsymbols("q") if value == "dynamic" else None)
            return (
                result,
                buf.getvalue(),
                getattr(builtins, "_", sentinel) == old
                if value == "none"
                else builtins._,
            )
        finally:
            if old is sentinel:
                if hasattr(builtins, "_"):
                    del builtins._
            else:
                builtins._ = old

    assert run(sympy_bela) == run(sympy)


def test_init_vprinting_callbacks(monkeypatch):
    def run(M):
        module = importlib.import_module(M.__name__ + ".physics.vector.printing")
        captured = {}

        def init(**kwargs):
            captured.update(kwargs)

        with monkeypatch.context() as patch:
            patch.setattr(module, "init_printing", init)
            module.init_vprinting(pretty_print=False, custom=123)
        return {k: (v.__name__ if callable(v) else v) for k, v in captured.items()}

    assert run(sympy_bela) == run(sympy)
