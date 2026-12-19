"""bela's classes carry SymPy's names (``__module__``/``__qualname__``),
its module paths export the same objects as SymPy's, and renamed classes
still pickle and copy without SymPy."""

import copy
import importlib
import pickle
import subprocess
import sys

import sympy_bela.sympy as sympy_bela
import pytest
import sympy
from bela_pickle import load_bela
from case_batches import case_batches, run_cases

# Packages whose submodules bela mirrors (out of scope: physics, stats, ...).
PACKAGES = [
    "",
    ".core",
    ".core.numbers",
    ".core.function",
    ".core.kind",
    ".core.backend",
    ".core.containers",
    ".core.symbol",
    ".logic.boolalg",
    ".sets",
    ".sets.sets",
    ".sets.fancysets",
    ".sets.conditionset",
    ".sets.contains",
    ".polys",
    ".polys.polytools",
    ".polys.polyerrors",
    ".polys.polyclasses",
    ".polys.rings",
    ".polys.fields",
    ".polys.orthopolys",
    ".polys.multivariate_resultants",
    ".polys.domains",
    ".polys.domains.groundtypes",
    ".polys.domains.expressiondomain",
    ".polys.matrices",
    ".polys.numberfields",
    ".matrices",
    ".tensor",
    ".tensor.array",
    ".functions",
    ".functions.combinatorial.numbers",
    ".integrals.risch",
    ".diffgeom",
    ".assumptions",
    ".assumptions.assume",
    ".printing",
    ".printing.printer",
]


def _pairs():
    for sub in PACKAGES:
        theirs = importlib.import_module("sympy" + sub)
        ours = importlib.import_module("sympy_bela.sympy" + sub)
        for name in sorted(vars(theirs)):
            a = getattr(theirs, name)
            if isinstance(a, type) and a.__module__.startswith("sympy."):
                b = getattr(ours, name, None)
                # not where bela has one class for several of SymPy's
                # (PythonIntegerRing is IntegerRing)
                if isinstance(b, type) and a.__name__ == b.__name__ == name:
                    yield sub, name, a, b


PAIRS = list(_pairs())


@pytest.mark.parametrize("batch", case_batches(PAIRS))
def test_class_names_match_sympy(batch):
    run_cases(batch, lambda row: _check_class_name(*row), case_id=_qualified_name)


def _qualified_name(row):
    return f"sympy{row[0]}.{row[1]}"


def _check_class_name(sub, name, a, b):
    # Compared as they stand now: importing physics.quantum renames
    # `adjoint` to `Dagger` process-wide in both libraries alike (and the
    # conftest fixture sets both per test file).
    assert (b.__module__, b.__qualname__, b.__name__) == (
        a.__module__,
        a.__qualname__,
        a.__name__,
    )
    if type(a).__repr__ is type.__repr__:  # (FunctionClass prints the name)
        assert repr(b) == repr(a)


def test_type_repr_of_values():
    x, y = sympy_bela.symbols("x y")
    X, Y = sympy.symbols("x y")
    for ours, theirs in [
        (sympy_bela.Integer(1), sympy.Integer(1)),
        (x + y, X + Y),
        (sympy_bela.And(x, y), sympy.And(X, Y)),
        (sympy_bela.FiniteSet(1, 2), sympy.FiniteSet(1, 2)),
        (sympy_bela.Poly(x**2), sympy.Poly(X**2)),
        (sympy_bela.Lambda(x, x), sympy.Lambda(X, X)),
        (sympy_bela.Matrix([[1]]), sympy.Matrix([[1]])),
        (sympy_bela.QQ, sympy.QQ),
        (sympy_bela.S, sympy.S),
        (sympy_bela.srepr, sympy.srepr),
    ]:
        a, b = type(theirs), type(ours)
        assert (b.__module__, b.__qualname__) == (a.__module__, a.__qualname__)


@pytest.mark.parametrize(
    "module_name,source",
    [
        (
            "polys.multivariate_resultants",
            "MacaulayResultant([x,y],[x,y])",
        ),
        (
            "polys.multivariate_resultants",
            "DixonResultant([x+y,x**2+y**3,x**2+y],[x,y])",
        ),
        ("polys.domains.gaussiandomains", "ZZ_I.dtype(1,2)"),
        ("polys.domains.gaussiandomains", "QQ_I.dtype(1,2)"),
        ("polys.matrices.domainmatrix", "DomainMatrix.from_Matrix(Matrix([[1]]))"),
    ],
)
def test_missing_native_attribute_names(module_name, source):
    def run(module):
        namespace = vars(importlib.import_module(module.__name__ + "." + module_name))
        x, y = module.symbols("x y")
        obj = eval(source, namespace | {"x": x, "y": y, "Matrix": module.Matrix})
        with pytest.raises(AttributeError) as error:
            _ = obj._missing_for_name_test
        return str(error.value), error.value.name, error.value.obj is obj

    assert run(sympy_bela) == run(sympy)


def test_exception_names():
    from sympy_bela.sympy.polys.polyerrors import CoercionFailed, PolynomialError

    for ours, theirs in [
        (CoercionFailed, sympy.polys.polyerrors.CoercionFailed),
        (PolynomialError, sympy.polys.polyerrors.PolynomialError),
        (sympy_bela.PoleError, sympy.PoleError),
    ]:
        assert repr(ours) == repr(theirs)


def _identity_paths():
    """Each bela module mirroring SymPy's: (module, name) pairs whose
    SymPy object is SymPy's top-level object of that name."""
    for sub in PACKAGES + [
        ".polys.partfrac",
        ".polys.domainmatrix",
        ".polys.domains.gmpyintegerring",
        ".polys.domains.pythonrationalfield",
        ".simplify.cse_main",
    ]:
        theirs = importlib.import_module("sympy" + sub)
        ours = importlib.import_module("sympy_bela.sympy" + sub)
        for name in getattr(ours, "__all__", ()):
            if hasattr(theirs, name) and hasattr(sympy, name):
                yield sub, name, getattr(theirs, name) is getattr(sympy, name)


@pytest.mark.parametrize("batch", case_batches(_identity_paths()))
def test_same_identity_as_sympy(batch):
    run_cases(batch, lambda row: _check_identity(*row), case_id=_qualified_name)


def _check_identity(sub, name, same):
    ours = getattr(importlib.import_module("sympy_bela.sympy" + sub), name)
    assert (ours is getattr(sympy_bela, name, None)) == same


def test_printing_functions_are_the_printing_packages():
    for name in ["srepr", "sstr", "latex", "pretty"]:
        assert type(getattr(sympy_bela, name)) is type(getattr(sympy_bela.printing, name))
        assert getattr(sympy_bela, name) is getattr(sympy_bela.printing, name)
        assert repr(type(getattr(sympy_bela, name))) == repr(type(getattr(sympy, name)))


def _examples():
    x = sympy_bela.Symbol("x")
    return [
        x + sympy_bela.sin(x),
        sympy_bela.Integer(3),
        sympy_bela.Rational(1, 3),
        sympy_bela.pi,
        sympy_bela.oo,
        sympy_bela.S.true,
        sympy_bela.Poly(x**2 + 1),
        sympy_bela.FiniteSet(1, 2),
        sympy_bela.Interval(0, 1),
        sympy_bela.And(x > 1, x < 3),
        sympy_bela.QQ,
        sympy_bela.ZZ[x],
        sympy_bela.Function("f")(x),
        sympy_bela.Derivative(x**2, x),
        sympy_bela.Eq(x, 1),
    ]


@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_pickle_roundtrip_with_renamed_classes(protocol):
    for e in _examples():
        if protocol < 2 and isinstance(e, (sympy_bela.Basic, sympy_bela.Poly)):
            # As SymPy's Basic.__reduce_ex__
            with pytest.raises(NotImplementedError, match="protocol 2 or higher"):
                pickle.dumps(e, protocol)
            continue
        if protocol < 2 and e == sympy_bela.ZZ[sympy_bela.Symbol("x")]:
            # its generators are Basic; SymPy fails too (RuntimeError)
            continue
        data = pickle.dumps(e, protocol)
        assert load_bela(data) == e


def test_copy_with_renamed_classes():
    for e in _examples():
        assert copy.copy(e) == e
        assert copy.deepcopy(e) == e


def test_pickle_function_classes():
    assert pickle.loads(pickle.dumps(sympy_bela.sin)) is sympy_bela.sin
    assert pickle.loads(pickle.dumps(sympy_bela.Q.positive)) == sympy_bela.Q.positive


def test_pickle_loads_without_sympy():
    data = pickle.dumps([e for e in _examples() if not isinstance(e, sympy_bela.Poly)])
    code = (
        "import pickle, sys\n"
        "sys.modules['sympy'] = None\n"
        "import sympy_bela\n"
        f"print(len(pickle.loads({data!r})))\n"
    )
    out = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    assert out.stdout.strip() == str(len(_examples()) - 1)


def test_bela_objects_still_bela_own():
    x = sympy_bela.Symbol("x")
    # sympify must not take a renamed bela object for a SymPy one
    assert sympy_bela.sympify(x + 1) is (x + 1)
    assert sympy_bela.sympify(sympy_bela.Poly(x)) == sympy_bela.Poly(x)
    assert type(sympy_bela.sympify(sympy.Symbol("y"))) is sympy_bela.Symbol
