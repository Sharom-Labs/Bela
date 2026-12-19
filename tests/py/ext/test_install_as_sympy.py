"""Successful alias installations and real SymPy imports use fresh children."""

import os
import sys
import textwrap

import pytest
from pristine_python import PristinePython


@pytest.fixture(scope="module")
def run():
    runner = PristinePython(
        cold=True, force_exec=os.getenv("BELA_IMPORT_SUBPROCESS") == "1"
    )

    def isolated(source):
        result = runner.run(textwrap.dedent(source), timeout=60)
        assert result.returncode == 0, result.stdout + result.stderr

    try:
        yield isolated
    finally:
        runner.close()


def test_default_installation_identity_metadata_and_serialization(run):
    run("""
        import importlib
        import pickle
        import sys
        import types
        import sympy_bela.sympy as sympy_bela
        from sympy_bela import install_as_sympy

        version = sympy_bela.__version__
        original = importlib.import_module("sympy_bela.core.add")
        metadata = (original.__name__, original.__package__, original.__spec__, original.__loader__)
        before = list(sys.meta_path)
        twin_without_spec = types.ModuleType("sympy_bela._alias_fixture")
        sys.modules[twin_without_spec.__name__] = twin_without_spec
        install_as_sympy()
        assert len(sys.meta_path) == len(before) + 1
        install_as_sympy()
        assert len(sys.meta_path) == len(before) + 1
        import sympy
        install_as_sympy(fallback=("sympy.testing",))  # no change after installation
        assert len(sys.meta_path) == len(before) + 1
        from sympy.core.add import Add
        assert sympy is not sympy_bela
        assert sympy.Add is sympy_bela.Add is Add
        assert importlib.import_module("sympy.core") is sympy_bela.core
        assert importlib.import_module("sympy.core.add") is original
        assert sympy.core.add is sympy_bela.core.add
        assert metadata == (original.__name__, original.__package__, original.__spec__, original.__loader__)
        # A twin not already imported, including a nested package.
        twin = importlib.import_module("sympy.physics.vector.vector")
        assert twin is importlib.import_module("sympy_bela.physics.vector.vector")
        assert twin.__spec__.name == "sympy_bela.physics.vector.vector"
        assert sympy.Symbol("x") + sympy.Integer(1) == sympy_bela.Symbol("x") + 1

        assert sympy.__version__ == "1.14.0+bela"
        assert sympy_bela.__version__ == version != sympy.__version__
        assert sympy.__bela__ is True
        assert "bela" in repr(sympy)
        assert "__bela__" in dir(sympy)
        aliased, direct = {}, {}
        exec("from sympy import *", aliased)
        exec("from sympy_bela.sympy import *", direct)
        assert aliased.pop("__version__") == sympy.__version__
        assert direct.pop("__version__") == version
        assert aliased.keys() == direct.keys()
        assert all(aliased[name] is direct[name] for name in direct)

        assert importlib.import_module("sympy._alias_fixture") is twin_without_spec
        assert twin_without_spec.__spec__ is None
        assert twin_without_spec.__name__ == "sympy_bela._alias_fixture"

        for obj in (sympy_bela.Add, sympy_bela.Integer, sympy_bela.Symbol, sympy_bela.sin, sympy_bela.factor):
            assert pickle.loads(pickle.dumps(obj)) is obj
        x = sympy.Symbol("x")
        for obj in (x, sympy.Integer(2), sympy.sin(x) + x**2):
            restored = pickle.loads(pickle.dumps(obj))
            assert restored == obj and type(restored) is type(obj)
    """)


@pytest.mark.slow
@pytest.mark.skipif(
    sys.platform != "darwin", reason="requires retired-instruction counters"
)
def test_star_import_through_alias_has_small_overhead(run):
    run("""
        from just.benchmarks.speed_counters import delta, reader, stamp
        from sympy_bela import install_as_sympy

        install_as_sympy()
        import sympy
        assert sympy.Symbol is not None

        def cost(module):
            code = compile(f"from {module} import *", "<star import>", "exec")
            namespace = {}
            start = stamp(read)
            exec(code, namespace)
            return delta(start, read)["instructions"]

        read = reader()
        alias, direct = cost("sympy"), cost("sympy_bela.sympy")
        # Public exports should cost about the same through either name.
        assert alias < 2_200_000 and alias - direct < 350_000, (alias, direct)
    """)


def test_refuse_imported_sympy(run):
    run("""
        import sys
        import sympy
        from sympy_bela import install_as_sympy
        before = list(sys.meta_path)
        try:
            install_as_sympy()
        except ImportError as error:
            assert "already imported" in str(error)
        else:
            raise AssertionError("must not replace real SymPy")
        assert sys.modules["sympy"] is sympy
        assert sys.meta_path == before
    """)


def test_default_installation_rejects_missing_twins(run):
    run("""
        import importlib
        import sys
        from sympy_bela import install_as_sympy
        install_as_sympy()
        import sympy
        for name in ("sympy.testing", "sympy.utilities.codegen", "sympy.no_such_module"):
            try:
                importlib.import_module(name)
            except ModuleNotFoundError as error:
                assert error.name == name
            else:
                raise AssertionError(f"{name}: must not fall back implicitly")
            assert name not in sys.modules
    """)


def test_explicit_fallback(run):
    run("""
        import importlib
        import sympy_bela.sympy as sympy_bela
        from sympy_bela import install_as_sympy
        # SymPy's testing package also imports its missing gmpy helper.
        install_as_sympy(fallback=("sympy.testing", "sympy.external.gmpy"))
        import sympy
        import sympy.testing.pytest as testing
        assert testing.__spec__.name == "sympy.testing.pytest"
        from pathlib import Path
        assert Path(testing.__file__).parts[-3:] == ("sympy", "testing", "pytest.py")
        with testing.raises(ZeroDivisionError):
            1 / 0
        assert sympy.Add is sympy_bela.Add
        # The package allowance does not permit unrelated real modules.
        try:
            importlib.import_module("sympy.utilities.codegen")
        except ModuleNotFoundError as error:
            assert error.name == "sympy.utilities.codegen"
        else:
            raise AssertionError("fallback must be restricted")
    """)


def test_fallback_without_installed_sympy(run):
    run("""
        import importlib
        from importlib.machinery import PathFinder
        from sympy_bela import install_as_sympy
        find = PathFinder.find_spec
        def missing(name, path=None, target=None):
            return None if name == "sympy" else find(name, path, target)
        PathFinder.find_spec = missing
        install_as_sympy(fallback=("sympy.testing",))
        import sympy
        from sympy.core.add import Add
        assert Add is sympy.Add
        try:
            importlib.import_module("sympy.testing")
        except ImportError as error:
            assert "bela fallback" in str(error) and "sympy.testing" in str(error)
        else:
            raise AssertionError("must report unavailable fallback")
    """)


@pytest.mark.parametrize(
    "fallback", ("sympy.testing", ("sympy",), ("other.testing",), (1,))
)
def test_invalid_fallback_is_atomic(fallback, monkeypatch):
    from sympy_bela import install_as_sympy

    # A suite worker may have imported real SymPy. Test fallback rejection,
    # not the separate refusal to replace an already-imported package.
    monkeypatch.delitem(sys.modules, "sympy", raising=False)
    before = sys.meta_path.copy()
    monkeypatch.setattr(sys, "meta_path", before.copy())
    with pytest.raises((TypeError, ValueError)):
        install_as_sympy(fallback=fallback)
    assert sys.meta_path == before


def test_fallback_does_not_execute_real_ancestors_or_allow_dependencies(run):
    run("""
        import importlib
        import pathlib
        import sys
        import tempfile
        import sympy_bela.sympy as sympy_bela
        from sympy_bela import install_as_sympy
        with tempfile.TemporaryDirectory() as directory:
            package = pathlib.Path(directory) / "sympy"
            utilities = package / "utilities"
            utilities.mkdir(parents=True)
            for folder in (package, utilities):
                (folder / "__init__.py").write_text("raise AssertionError('real ancestor executed')")
            (utilities / "_allowed_fixture.py").write_text("sentinel = 42")
            (utilities / "_blocked_fixture.py").write_text("sentinel = 43")
            (utilities / "_with_dependency.py").write_text("import sympy.utilities._blocked_fixture")
            sys.path.insert(0, directory)
            install_as_sympy(fallback=("sympy.utilities._allowed_fixture", "sympy.utilities._with_dependency"))
            allowed = importlib.import_module("sympy.utilities._allowed_fixture")
            assert allowed.sentinel == 42
            assert importlib.import_module("sympy.utilities") is sympy_bela.utilities
            try:
                importlib.import_module("sympy.utilities._with_dependency")
            except ModuleNotFoundError as error:
                assert error.name == "sympy.utilities._blocked_fixture"
            else:
                raise AssertionError("transitive fallback must not be implicit")
    """)


def test_affine_solve_is_guarded_across_import_paths(run):
    run("""
        import sympy_bela.sympy as sympy_bela
        import sympy_bela.sympy as direct_alias
        from sympy_bela import install_as_sympy
        a, b, x = sympy_bela.symbols('a b x')
        eq = a*x - b
        expected = [sympy_bela.Piecewise((b/a, sympy_bela.Ne(a, 0)))]
        assert sympy_bela.solve(eq, x) == direct_alias.solve(eq, x) == expected
        install_as_sympy()
        import sympy
        from sympy.solvers import solve as package_solve
        from sympy.solvers.solvers import solve as module_solve
        for solve in (sympy.solve, package_solve, module_solve, sympy_bela.solve):
            assert solve(eq, x) == expected
            assert solve(eq, x, check=False) == expected
    """)
