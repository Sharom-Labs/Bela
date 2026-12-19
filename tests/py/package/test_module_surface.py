"""SymPy submodules' public names stay on bela's twins: every ``module
name`` pair in tests/module_surface_present.txt (append-only, recorded by
``just module-surface --record``) resolves on ``sympy_bela.sympy.<same path>``, so
``from sympy.X.Y import name`` code keeps working. A submodule counts as
present when it is importable."""

import importlib
import importlib.util
import warnings
from collections import defaultdict
from pathlib import Path

GUARD = Path(__file__).resolve().parents[2] / "module_surface_present.txt"


def guarded() -> dict[str, list[str]]:
    by_module = defaultdict(list)
    for line in GUARD.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            module, name = line.split()
            by_module[module].append(name)
    return by_module


def is_submodule(package: str, name: str) -> bool:
    """Whether ``package.name`` is a module: bound as an attribute once
    imported (in SymPy as here), so present even if not imported yet."""
    try:
        return importlib.util.find_spec(f"{package}.{name}") is not None
    except (ImportError, ValueError):
        return False


def test_guarded_module_names_present():
    lost = []
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        for module, names in guarded().items():
            twin = "sympy_bela." + module
            try:
                mod = importlib.import_module(twin)
            except Exception as e:  # noqa: BLE001 - report, don't stop
                lost.append(f"{twin}: import fails ({type(e).__name__}: {e})")
                continue
            lost.extend(
                f"{twin}.{n}"
                for n in names
                if not hasattr(mod, n) and not is_submodule(twin, n)
            )
    assert not lost, f"{len(lost)} guarded names missing:\n" + "\n".join(lost[:100])


def test_power_reexports_core_classes():
    """The Mathics3 case: names a SymPy module imported, imported from it."""
    from sympy_bela import sympy as dialect
    from sympy_bela.sympy.core.mul import Mul as home_mul
    from sympy_bela.sympy.core.power import Mul, Pow

    assert Mul is home_mul is dialect.Mul
    assert Pow is dialect.Pow
    assert "Mul" in dir(importlib.import_module("sympy_bela.sympy.core.power"))


def test_typing_reexports_do_not_depend_on_cython():
    import subprocess
    import sys

    subprocess.run(
        [
            sys.executable,
            "-c",
            """
import sys
from typing import Any
sys.modules['Cython'] = None
from sympy_bela.sympy.core.sympify import Any as exported
assert exported is Any
""",
        ],
        check=True,
    )
