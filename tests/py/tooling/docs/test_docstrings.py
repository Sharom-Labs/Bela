"""bela's public objects carry SymPy's docstrings (``help()``, ``?``, IDE
hovers), compiled in from the tables ``just gen-docstrings`` writes, once
docstrings are wanted (here: ``pydoc``, which ``help()`` loads)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import inspect
import pydoc  # noqa: F401 - documents bela's objects (see sympy_bela._naming)
import subprocess
import types

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela._sympy_bela import naming

from just.reference.sympy_adoptions import documentation


def test_tables_match_installed_sympy():
    """The tables are SymPy's docstrings of the SymPy version targeted
    (regenerate with ``just gen-docstrings`` when it changes)."""
    assert naming.SYMPY_DOCS_VERSION == sympy.__version__


LAZY = """
import sys
import sympy
import sympy_bela.sympy as sympy_bela
# A Python function (native table functions carry compiled-in docstrings).
same = lambda: sympy_bela.init_printing.__doc__ == sympy.init_printing.__doc__
before = same()
import pydoc
print(before, same())
"""


def test_documented_when_docstrings_are_wanted():
    """``import sympy_bela`` alone doesn't pay for the docstrings; loading
    ``pydoc`` (``help()``) gives them."""
    out = subprocess.run(
        [sys.executable, "-c", LAZY], capture_output=True, text=True, check=True
    ).stdout.split()
    assert out == ["False", "True"]


def settable(obj):
    """Whether bela can give ``obj`` a docstring: a Python function or a
    class whose ``__doc__`` is writable (not a native function or an
    immutable native type)."""
    if isinstance(obj, types.FunctionType):
        return True
    return isinstance(obj, type) and not (
        obj.__flags__ & (1 << 8)  # Py_TPFLAGS_IMMUTABLETYPE
    )


def own_sympy(obj):
    return isinstance(obj, (type, types.FunctionType)) and str(
        getattr(obj, "__module__", "")
    ).partition(".")[0] == "sympy"


def root_pairs():
    for name in sympy.__all__:
        theirs, ours = getattr(sympy, name), getattr(sympy_bela, name, None)
        # A bela object standing for another SymPy class too (bela's
        # IntegerRing as SymPy's PythonIntegerRing) has the other's docstring.
        stand_in = getattr(ours, "__qualname__", None) != getattr(
            theirs, "__qualname__", None
        )
        if (
            own_sympy(theirs)
            # Native migrations compile docs instead of assigning them.
            # Keep checking these names rather than shrinking the root set.
            and (settable(ours) or inspect.isbuiltin(ours))
            and not stand_in
            and (theirs.__doc__ is None or isinstance(theirs.__doc__, str))
        ):
            yield name, theirs, ours


# Compiled functions (builtin) and lazy or decorated Python exports.
DOCSTRING_PATHS = [
    ("core.function.expand_mul", True),
    ("core.function.expand_trig", True),
    ("core.cache.cacheit", True),
    ("simplify.radsimp.numer", True),
    ("polys.densearith.dup_add", True),
    ("polys.euclidtools.dmp_gcd", True),
    ("polys.factortools.dup_factor_list", True),
    ("polys.galoistools.gf_Qmatrix", True),
    ("polys.ring_series.rs_exp", True),
    ("polys.subresultants_qq_zz.subresultants_sylv", True),
    ("series.gruntz.gruntz", True),
    ("polys.groebnertools.Sign", True),
    ("polys.ring_series.rs_LambertW", True),
    ("integrals.quadrature.gauss_legendre", True),
    ("plotting.experimental_lambdify.experimental_lambdify", True),
    ("assumptions.facts.get_known_facts", False),
    ("printing.precedence.precedence_Float", False),
    ("diffgeom.covariant_order", False),
    ("diffgeom.metric_to_Christoffel_1st", False),
]


@pytest.mark.parametrize(
    ("path", "builtin"), DOCSTRING_PATHS, ids=[path for path, _ in DOCSTRING_PATHS]
)
def test_native_docstrings(path, builtin):
    import importlib

    module, name = path.rsplit(".", 1)
    ours = getattr(importlib.import_module("sympy_bela." + module), name)
    theirs = getattr(importlib.import_module("sympy." + module), name)
    if builtin:
        assert inspect.isbuiltin(ours)
    assert ours.__doc__ == theirs.__doc__


def test_wigner_9j_compiled_documentation_and_original_examples():
    import doctest

    from sympy.physics.wigner import wigner_9j as reference
    from sympy_bela.sympy.physics.wigner import wigner_9j as native

    home = "sympy.physics.wigner.wigner_9j"
    assert native.__doc__ == documentation(home, reference.__doc__)
    assert "recoupling sum is evaluated exactly" in native.__doc__
    assert "drastically speed up" not in native.__doc__
    parser = doctest.DocTestParser()
    original = parser.get_doctest(reference.__doc__, {}, home, "reference", 0)
    current = parser.get_doctest(native.__doc__, {}, home, "native", 0)
    assert [e.source for e in current.examples] == [e.source for e in original.examples]
    # Import-only adapter: all original numeric arguments, call sequences,
    # expected output precision and options stay intact. No output normalization.
    for example in current.examples:
        example.source = example.source.replace("from sympy.", "from sympy_bela.")
    output = []
    result = doctest.DocTestRunner().run(current, out=output.append)
    assert result.attempted == len(original.examples) == 3
    assert result.failed == 0, "".join(output)


def test_root_names_have_sympys_docstrings():
    pairs = list(root_pairs())
    assert len(pairs) > 500
    differ = [
        n
        for n, theirs, ours in pairs
        if ours.__doc__
        != documentation(f"{theirs.__module__}.{theirs.__qualname__}", theirs.__doc__)
    ]
    assert differ == []


@pytest.mark.parametrize(
    ("cls", "member"),
    [
        ("Basic", "subs"),
        ("Expr", "series"),
        ("Expr", "as_coeff_Mul"),
        ("Add", "as_coeff_add"),
        ("Basic", "free_symbols"),
        ("Poly", "degree"),
    ],
)
def test_members_have_sympys_docstrings(cls, member):
    theirs = getattr(getattr(sympy, cls), member)
    ours = getattr(getattr(sympy_bela, cls), member)
    assert ours.__doc__ == theirs.__doc__


def test_modules_have_sympys_docstrings():
    from sympy.core import add as source_add
    from sympy_bela.sympy.core import add as dialect_add

    assert sympy_bela.__doc__ == sympy.__doc__
    assert dialect_add.__doc__ == source_add.__doc__
