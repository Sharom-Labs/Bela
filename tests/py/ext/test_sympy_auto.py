"""Exercise opt-in SymPy imports in processes with real SymPy installed."""

import subprocess
import sys
import textwrap

import pytest


@pytest.mark.parametrize(
    "program",
    [
        """
        import sympy
        x = sympy.Symbol('x')
        assert sympy.diff(sympy.sin(x)**2, x) == 2*sympy.sin(x)*sympy.cos(x)
        """,
        """
        from sympy import *
        assert expand((Symbol('x') + 1)**2) == Symbol('x')**2 + 2*Symbol('x') + 1
        """,
        """
        import sympy
        import sympy_bela.sympy as dialect
        assert sympy is dialect
        assert dir(sympy) == dir(dialect)
        assert not hasattr(sympy, 'auto')
        import sympy.abc
        import sympy.physics.mechanics
        import sympy.core.numbers
        import sympy_bela.abc
        import sympy_bela.physics.mechanics
        import sympy_bela.core.numbers
        assert sympy.abc is sympy_bela.abc
        assert sympy.physics.mechanics is sympy_bela.physics.mechanics
        assert sympy.core.numbers is sympy_bela.core.numbers
        assert sympy.core.numbers.Integer is sympy_bela.core.numbers.Integer
        """,
        """
        import sympy
        import sympy_bela.auto
        import sympy as again
        assert sympy is again
        """,
        """
        import importlib
        import sympy
        for name in ('sympy.testing', 'sympy.physics.not_a_module', 'sympy.auto', 'sympy._sympy_bela'):
            try:
                importlib.import_module(name)
            except ImportError as error:
                assert name in str(error), error
            else:
                raise AssertionError(f'{name} unexpectedly imported')
        assert not hasattr(sympy, 'auto')
        """,
        """
        import pickle
        from sympy import Integer, Symbol, sin
        x = Symbol('x')
        for expr in (Integer(123), x, sin(x) + x**2):
            restored = pickle.loads(pickle.dumps(expr))
            assert restored == expr and type(restored) is type(expr)
        """,
        """
        import sympy
        from sympy_bela._interop import to_sympy_package
        try:
            to_sympy_package(sympy.Symbol('x'))
        except ImportError as error:
            assert 'sympy_bela.auto' in str(error)
        else:
            raise AssertionError('interop requires the real SymPy package')
        """,
    ],
    ids=["program", "star", "twins", "twice", "missing", "pickle", "interop"],
)
def test_opt_in(run, program):
    run("import sympy_bela.auto\n" + textwrap.dedent(program))


@pytest.fixture
def run(tmp_path):
    def isolated(program):
        result = subprocess.run(
            [sys.executable, "-c", textwrap.dedent(program)],
            cwd=tmp_path,
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
        assert result.returncode == 0, result.stdout + result.stderr

    return isolated


def test_late_import_does_not_replace_real_sympy(run):
    run("""
        import sympy
        try:
            import sympy_bela.auto
        except ImportError as error:
            assert 'sympy_bela.auto must be imported before sympy' in str(error)
        else:
            raise AssertionError('must not replace real SymPy')
        import sympy as again
        assert again is sympy
    """)


def test_dependency_imports_use_bela(run, tmp_path):
    (tmp_path / "client.py").write_text(
        """
import sympy
from sympy.physics.mechanics import ReferenceFrame
from sympy.core.numbers import Integer
from sympy.release import __version__

assert sympy.__version__ == __version__ == '1.14.0+bela'
answer = sympy.integrate(sympy.Symbol('x'), (sympy.Symbol('x'), 0, 2))
""",
        encoding="utf-8",
    )
    run("""
        import sys
        import sympy_bela.auto
        import client
        from sympy_bela.core.numbers import Integer
        from sympy_bela.physics.mechanics import ReferenceFrame
        assert client.answer == 2
        assert client.Integer is Integer
        assert client.ReferenceFrame is ReferenceFrame
        assert sys.modules['sympy'] is client.sympy
    """)


def test_loading_a_child_preserves_non_callable_export(run):
    run("""
        import importlib
        import sympy_bela.auto
        from sympy.physics.units import systems
        from sympy.physics.units.unitsystem import UnitSystem
        natural = systems.natural
        assert isinstance(natural, UnitSystem)
        child = importlib.import_module('sympy.physics.units.systems.natural')
        assert child.natural is systems.natural is natural
    """)


def test_module_discovery_does_not_import_unknown_twins(run):
    run("""
        import importlib.util
        import pkgutil
        import sympy_bela.auto
        import sympy
        names = {m.name for m in pkgutil.iter_modules(sympy.__path__, 'sympy.')}
        assert {'sympy.core', 'sympy.physics'} <= names
        assert 'sympy.auto' not in names
        assert importlib.util.find_spec('sympy.not_there') is None
        assert importlib.util.find_spec('sympy.physics.not_there') is None
        assert importlib.util.find_spec('sympy.core') is not None
    """)


def test_reload_preserves_the_alias_version_and_discovery(run):
    run("""
        import importlib
        import pkgutil
        import sympy_bela.auto
        import sympy
        from sympy.release import __version__
        assert importlib.reload(sympy) is sympy
        assert sympy.__version__ == __version__ == '1.14.0+bela'
        assert 'core' in {m.name for m in pkgutil.iter_modules(sympy.__path__)}
    """)


def test_class_and_instance_pickles_keep_the_same_engine(run):
    run("""
        import pickle
        import sympy_bela.auto
        from sympy import Integer, Symbol, Matrix
        with open('payload', 'wb') as f:
            pickle.dump((Integer, Integer(2), Symbol, Symbol('x'), Matrix, Matrix([[2]])), f)
    """)
    run("""
        import pickle
        import sympy
        from sympy_bela import sympy as bela
        with open('payload', 'rb') as f:
            number, two, symbol, x, matrix, entry = pickle.load(f)
        assert number is bela.Integer and number is not sympy.Integer
        assert symbol is bela.Symbol and symbol is type(x)
        assert matrix is bela.Matrix and matrix is type(entry)
        assert isinstance(two, number) and number(3) + two == number(5)
        assert entry + matrix([[3]]) == matrix([[5]])
    """)


def test_auto_is_inherited_by_python_subprocesses_and_workers(tmp_path):
    # An editable Maturin install exposes the package but omits wheel data.
    # Install the actual wheel startup hook in an isolated test environment.
    import shutil
    import sysconfig
    import venv
    from pathlib import Path

    import sympy_bela

    root = tmp_path / "env"
    # Standalone macOS Python finds libpython relative to its executable;
    # copying that executable alone into a venv would break startup.
    builder = venv.EnvBuilder(with_pip=False, symlinks=sys.platform != "win32")
    context = builder.ensure_directories(root)
    builder.create(root)
    site = Path(
        subprocess.check_output(
            [
                context.env_exe,
                "-c",
                "import sysconfig; print(sysconfig.get_path('purelib'))",
            ],
            text=True,
        ).strip()
    )
    (site / "aa_test_packages.pth").write_text(
        f"{Path(sympy_bela.__file__).resolve().parents[1]}\n{sysconfig.get_path('purelib')}\n",
        encoding="utf-8",
    )
    startup = Path(__file__).resolve().parents[3] / "packaging/wheel/purelib"
    for name in ("zz_sympy_bela_auto.pth", "_sympy_bela_startup.py"):
        shutil.copyfile(startup / name, site / name)
    program = textwrap.dedent("""
        import multiprocessing as mp
        import os
        import subprocess
        import sys
        import sympy_bela.auto
        import sympy

        code = (
            'import sys; assert "sympy_bela._sympy_bela" not in sys.modules; '
            'import sympy; assert sympy.Symbol.__module__.startswith("sympy_bela.")'
        )
        subprocess.run([sys.executable, '-c', code], check=True)
        env = os.environ.copy()
        del env['BELA_AUTO']
        subprocess.run([sys.executable, '-c',
                        'import sympy; assert sympy.__version__ == "1.14.0"'],
                       env=env, check=True)
        for start in ('spawn', 'forkserver'):
            if start in mp.get_all_start_methods():
                with mp.get_context(start).Pool(1) as pool:
                    got = pool.apply(eval, ("__import__('sympy').Symbol('x') + 1",))
                    assert type(got) is sympy.Add and got == sympy.Symbol('x') + 1
    """)
    subprocess.run(
        [context.env_exe, "-c", program], cwd=tmp_path, check=True, timeout=60
    )
