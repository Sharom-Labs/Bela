"""Defer the child-process opt-in until the first actual SymPy import."""

import sys
from importlib.util import find_spec


class _StartupFinder:
    def find_spec(self, fullname, path=None, target=None):
        if fullname != "sympy":
            return None
        # CPython can execute .pth files before the extension runtime is
        # available. Load only Python code there, not the PyO3 extension.
        __import__("sympy_bela.auto")
        sys.meta_path.remove(self)
        return find_spec(fullname)


sys.meta_path.insert(0, _StartupFinder())
