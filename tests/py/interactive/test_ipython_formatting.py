"""Optional IPython formatter interoperability against the real oracle."""

import contextlib
import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.fixture(scope="module", autouse=True)
def require_ipython():
    pytest.importorskip("IPython")


@pytest.fixture(scope="module", autouse=True)
def restore_display_methods():
    """``init_printing`` replaces display methods for the whole process."""
    from sympy.printing.defaults import Printable as SymPyPrintable
    from sympy_bela._print_helpers import Printable

    names = ("_repr_latex_", "_repr_png_", "_repr_svg_")
    saved = [(c, n, c.__dict__[n]) for c in (SymPyPrintable, Printable) for n in names]
    yield
    for cls, name, method in saved:
        setattr(cls, name, method)


@pytest.mark.parametrize(
    "code",
    ["Symbol('pi')", "Symbol('pi')**2", "sin(Symbol('x'))", "Eq(Symbol('x'), 1)"],
)
def test_ipython_plain_formatter_matches_sympy(code):
    def run(M):
        session = importlib.import_module(M.__name__ + ".interactive.session")
        app = session.init_ipython_session()
        M.init_printing(ip=app, use_unicode=True, use_latex=False)
        value = eval(code, {name: getattr(M, name) for name in ("Symbol", "sin", "Eq")})
        return app.display_formatter.format(value)[0]["text/plain"]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "code",
    [
        "Matrix([[1, x], [x**2, 3]])",
        "Poly(x**2 + 1, x)",
        "PurePoly(x**2 + 1, x)",
        "Permutation([1, 0, 2])",
        "MutableDenseNDimArray([x, 1])",
        "TWave(Symbol('A'), Symbol('f'))",
        "ring('x', QQ)[0]",
        "ring('x', QQ)[1]**2 + 1",
        "field('x', QQ)[0]",
        "field('x', QQ)[1] / (field('x', QQ)[1] + 1)",
    ],
)
def test_ipython_plain_formatter_reaches_own_repr_classes(code):
    """Classes owning a __repr__ get SymPy's pretty text/plain, not repr."""

    def run(M):
        session = importlib.import_module(M.__name__ + ".interactive.session")
        app = session.init_ipython_session()
        M.init_printing(ip=app, use_unicode=True, use_latex=False)
        combinatorics = importlib.import_module(M.__name__ + ".combinatorics")
        names = {
            n: getattr(M, n)
            for n in ("Matrix", "Poly", "PurePoly", "ring", "field", "QQ")
        }
        names["MutableDenseNDimArray"] = M.MutableDenseNDimArray
        names["Permutation"] = combinatorics.Permutation
        names["Symbol"] = M.Symbol
        names["TWave"] = importlib.import_module(
            M.__name__ + ".physics.optics.waves"
        ).TWave
        names["x"] = M.Symbol("x")
        return app.display_formatter.format(eval(code, names))[0]["text/plain"]

    assert run(sympy_bela) == run(sympy)


def _repr_owners(printable):
    owners, todo, seen = set(), [printable], set()
    while todo:
        for cls in todo.pop().__subclasses__():
            if cls not in seen:
                seen.add(cls)
                if "__repr__" in cls.__dict__:
                    owners.add((cls.__module__, cls.__name__))
                todo.append(cls)
    return owners


def test_repr_owners_registered_for_ipython():
    """IPython needs a printer for each bela-only __repr__ owner."""
    from sympy.printing.defaults import Printable as SymPyPrintable
    from sympy_bela._print_helpers import Printable
    from sympy_bela.sympy.core import Basic
    from sympy_bela.sympy.interactive.printing import REPR_OWNERS
    from sympy_bela.sympy.interactive.session import init_ipython_session

    for M in (sympy, sympy_bela):
        for module in (
            "combinatorics",
            "tensor.array",
            "geometry",
            "sets",
            "polys",
            "physics.optics",
        ):
            importlib.import_module(f"{M.__name__}.{module}")
    # Modules other tests in this process loaded on bela's side only
    # (`physics.secondquant`): load SymPy's same modules, so the comparison
    # doesn't depend on test order.
    for module in {o[0] for o in _repr_owners(Printable) if o[0].startswith("sympy.")}:
        with contextlib.suppress(ImportError):
            importlib.import_module(module)
    app = init_ipython_session()
    sympy_bela.init_printing(ip=app, use_latex=False)
    plaintext = app.display_formatter.formatters["text/plain"]
    # Basic is registered by type, not by name, since it is already imported.
    assert Basic in plaintext.type_printers
    owners = {*REPR_OWNERS, (Basic.__module__, Basic.__name__)}
    theirs = _repr_owners(SymPyPrintable)
    extra = _repr_owners(Printable) - theirs
    assert {o for o in extra if not o[0].startswith("sympy_bela")} <= owners
    # A SymPy class that owns its __repr__ shows that repr in IPython.
    assert not owners & theirs


def test_repr_owners_independent_of_loaded_bela_modules():
    # A bela module whose SymPy twin nothing loaded (as an earlier test in
    # the process can leave it): the owners still compare with SymPy's.
    importlib.import_module("sympy_bela.sympy.physics.secondquant")
    test_repr_owners_registered_for_ipython()
