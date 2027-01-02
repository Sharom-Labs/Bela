"""Check the public surface of the installed, dialect-only bela wheel.

Run with the interpreter from a fresh wheel-installed venv, using -I.
"""

import importlib.metadata
import importlib.util
import json
import platform
import subprocess
import sys
import threading
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# Implementation modules shared with the dialect don't belong on this list.
NATIVE_MODULES = (
    "_advanced",
    "_native_api",
    "_numeric_function",
    "constants",
    "engine",
    "interop",
    "recognition",
    "sequence_guessing",
    "special",
    "summation",
    "symbolic_regression",
    "units",
    "verified",
)
NATIVE_EXPORTS = (
    "Expression",
    "Head",
    "Polynomial",
    "PolynomialRoot",
    "Symbol",
    "Vector",
    "groebner_basis",
    "to_native",
    "to_sympy",
    "trace_simplify",
)


def check_deep_expression(dialect):
    """A typical deep tree works; one beyond the recursion budget must not crash."""
    x = dialect.Symbol("stack_probe")
    e = x
    for _ in range(96):
        e = dialect.sin(e, evaluate=False)
    assert e.free_symbols == {x}
    assert str(e) == "sin(" * 96 + str(x) + ")" * 96

    try:
        for _ in range(1024):
            e = dialect.sin(e, evaluate=False)
        text = str(e)
    except RecursionError:
        # A bounded failure is part of the public contract, unlike overflow.
        assert str(dialect.sin(x)) == "sin(stack_probe)"
    else:
        assert text == "sin(" * 1120 + str(x) + ")" * 1120


def check_windows_stack_budget(dialect):
    """Exercise the installed wheel on a thread with the Windows stack budget."""
    previous = threading.stack_size(2 * 1024 * 1024)
    try:
        with ThreadPoolExecutor(max_workers=1) as pool:
            # Re-raise assertion failures/ordinary exceptions in the smoke test.
            # A native stack overflow terminates the isolated smoke interpreter.
            pool.submit(check_deep_expression, dialect).result()
    finally:
        threading.stack_size(previous)


def check():
    if importlib.util.find_spec("sympy") is not None:
        raise RuntimeError("use a clean environment without upstream SymPy")
    started = time.perf_counter()
    import sympy_bela
    import sympy_bela.sympy as s
    from sympy_bela import install_as_sympy

    import_seconds = time.perf_counter() - started
    assert (
        Path(sympy_bela.__file__).resolve().is_relative_to(Path(sys.prefix).resolve())
    )
    project = tomllib.loads((Path(__file__).parents[1] / "pyproject.toml").read_text())
    version = project["project"]["version"]
    assert importlib.metadata.version("sympy-bela") == version
    many = "diff dsolve expand factor integrate limit series simplify solve summation"
    public = {
        "LambdifyFallbackWarning",
        "from_bytes",
        "install_as_sympy",
        "owens_t",
        "set_num_threads",
        "sympy",
        "to_bytes",
    }
    assert set(sympy_bela.__all__) == public | {f"{name}_many" for name in many.split()}
    leaked = [name for name in NATIVE_EXPORTS if hasattr(sympy_bela, name)]
    assert not leaked, f"native root exports in the release: {leaked}"
    leaked = [
        name
        for name in NATIVE_MODULES
        if importlib.util.find_spec(f"sympy_bela.{name}")
    ]
    assert not leaked, f"native modules in the release: {leaked}"

    x = s.Symbol("x")
    assert s.diff(s.sin(x), x) == s.cos(x)
    assert s.integrate(x**2, (x, 0, 3)) == 9
    assert s.solve(x**2 - 4, x) == [-2, 2]
    assert s.factor(x**2 - 1) == (x - 1) * (x + 1)
    assert s.Matrix([[1, 2], [3, 4]]).det() == -2
    check_windows_stack_budget(s)
    assert "sympy" not in sys.modules
    subprocess.run(
        [
            sys.executable,
            "-I",
            "-c",
            """
import subprocess, sys
import sympy_bela.auto
subprocess.run([sys.executable, '-I', '-c',
                'import sys; assert "sympy_bela._sympy_bela" not in sys.modules; '
                'import sympy; assert sympy.__version__ == "1.14.0+bela"'], check=True)
""",
        ],
        check=True,
    )
    install_as_sympy()
    import sympy
    from sympy.core import Symbol

    assert sympy.__bela__ and Symbol is s.Symbol and sympy.Matrix is s.Matrix
    print(
        json.dumps(
            {
                "python": platform.python_version(),
                "arch": platform.machine(),
                "version": s.__version__,
                "import_seconds": import_seconds,
                "extension": sympy_bela._sympy_bela.__file__,
            }
        )
    )


if __name__ == "__main__":
    check()
