"""Redirect ``sympy.*`` imports to bela inside a throwaway child process.

Shared by bench/sympy_suite.py (SymPy's test files) and
just/reference/sympy_doctests.py (SymPy's docstring examples). A name bela provides
resolves to the bela object, any other to a placeholder that fails when
used. ``sympy.testing``, ``sympy.utilities`` and ``sympy.external`` stay
SymPy's own (except ``sympy.utilities.lambdify`` and
``sympy.external.pythonmpq``, which are bela's).
"""

import importlib.util
import sys
import types

KEEP = ("sympy.testing", "sympy.utilities", "sympy.external")


def native_external_test_source(relative, source):
    """Transport only reviewed external tests to native imports.

    Other external modules remain real for the oracle's infrastructure. The
    test bodies, operands and expectations are unchanged, with a reversible
    AST check proving that only import-module names were transported.
    """
    routes = {
        "external/tests/test_importtools.py": (
            "sympy.external",
            "sympy.external.importtools",
        ),
        "external/tests/test_pythonmpq.py": ("sympy.external.pythonmpq",),
    }
    if relative not in routes:
        return None
    import ast
    import copy

    tree = ast.parse(source)
    original = ast.dump(tree, include_attributes=True)
    changes = []
    for index, node in enumerate(ast.walk(tree)):
        if isinstance(node, ast.ImportFrom) and node.module in routes[relative]:
            changes.append((index, node.module))
            node.module = "sympy_bela.sympy" + node.module[len("sympy") :]
    if not changes:
        raise ValueError("Reviewed external test has no native import to transport")
    restored = copy.deepcopy(tree)
    nodes = list(ast.walk(restored))
    for index, name in changes:
        nodes[index].module = name
    if ast.dump(restored, include_attributes=True) != original:
        raise ValueError("External test transport changed more than import names")
    return tree


# Importing a SymPy module runs its top level; the shim's loader runs bela's
# counterpart's, so import-time effects happen as in SymPy (`import
# sympy.core.compatibility` warns). The loader is compiled as part of the
# import machinery, whose frames warnings skip, so a warning's stacklevel
# still lands on the importing line rather than on this redirect.
_TWIN_LOADER = """
def _exec_twin(self, module):
    twin = "sympy_bela.sympy" + module.__name__[len("sympy"):]
    if twin in _modules:
        return
    try:
        spec = _find_spec(twin)
    except ModuleNotFoundError:  # no bela parent package (`sympy.core.tests`)
        return
    if spec is not None:
        _gcd_import(twin)
"""
_twin_ns = {
    "_modules": sys.modules,
    "_find_spec": importlib.util.find_spec,
    "_gcd_import": importlib._bootstrap._gcd_import,
}
exec(compile(_TWIN_LOADER, "<sympy_bela redirect importlib._bootstrap>", "exec"), _twin_ns)  # noqa: S102 - our own source
_exec_twin = _twin_ns["_exec_twin"]


def install_redirect(importing: list) -> None:
    """Replace loaded ``sympy.*`` modules with shims and add a finder for
    the rest. ``importing[0]`` is True while a module's top level runs:
    calling a missing name then returns an inert stand-in instead of
    failing."""
    import sympy_bela.sympy as sympy_bela

    class Missing:
        """A SymPy name bela doesn't provide: fails when used."""

        def __init__(self, name):
            self._name = name

        def _fail(self, *a, **k):
            raise NotImplementedError(f"sympy_bela has no {self._name}")

        def __call__(self, *a, **k):
            # Called by the module's top level (test_args builds
            # NormalDistribution(0, 1) there): give back an inert stand-in
            # so the file imports and only the tests that use it fail.
            if importing[0]:
                return Missing(self._name + "(...)")
            self._fail()

        def __getattr__(self, attr):
            # AttributeError, so hasattr() answers False instead of failing.
            raise AttributeError(f"sympy_bela has no {self._name} (no {attr})")

        def __mro_entries__(self, bases):
            # A test module may subclass a missing class at import time;
            # give it an inert base so the other tests can still run.
            return (type(self._name, (), {}),)

    # The names each already-imported real SymPy module has: a name it
    # lacks fails to import here too, as `from sympy import Pi` does.
    real = {
        name: mod
        for name, mod in sys.modules.items()
        if (name == "sympy" or name.startswith("sympy.")) and mod is not None
    }

    def keeps_sympys(key: str) -> bool:
        """Whether root name ``key`` is a subpackage that stays SymPy's own
        (``sympy.utilities``), so the shim must not bind bela's there."""
        name = getattr(getattr(real.get("sympy"), key, None), "__name__", "")
        return isinstance(name, str) and name.startswith(KEEP)

    class Shim(types.ModuleType):
        def __init__(self, name):
            super().__init__(name)
            self.__path__ = []
            # inspect.stack() (SymPy's warns()) reads every module's
            # __file__: answered here instead of by the slow __getattr__.
            self.__file__ = None
            if name == "sympy":
                self.__all__ = list(sympy_bela.__all__)
            # (A module the real SymPy hasn't loaded gets its `__all__`
            # on the first star import: see _star_names.)
            if name != "sympy" and name in real:
                # A star import takes what the real module exports.
                mod = real[name]
                self.__all__ = list(
                    getattr(mod, "__all__", None)
                    or [n for n in vars(mod) if not n.startswith("_")]
                )
            if name == "sympy":
                # The real root module already has these concrete exports.
                # Copy existing bindings in bulk rather than resolve/cache
                # each one through Python callbacks on the first star import.
                # Missing/lazy names still follow the normal fallback below.
                namespace = vars(sympy_bela)
                self.__dict__.update(
                    {
                        key: namespace[key]
                        for key in self.__all__
                        if key in namespace and not keeps_sympys(key)
                    }
                )

        def __getattr__(self, name):
            # Resolve once and keep it on the module: SymPy's helpers look
            # names up inside hot loops, and resolving each time (imports
            # included) made the harness itself dominate some timings.
            value = self._resolve(name)
            setattr(self, name, value)
            return value

        def _star_names(self):
            """What `from <module> import *` takes from a module the real
            SymPy hasn't loaded: the exports of bela's counterpart, else
            the root's public names."""
            import importlib

            try:
                ours = importlib.import_module(
                    "sympy_bela.sympy" + self.__name__.removeprefix("sympy")
                )
            except ImportError:
                ours = None
            names = getattr(ours, "__all__", None)
            if names is None:
                names = [n for n in sympy_bela.__all__ if not n.startswith("__")]
            return list(names)

        def _resolve(self, name):
            if name == "__all__":
                return self._star_names()
            if name.startswith("__"):
                raise AttributeError(name)
            mod = real.get(self.__name__)
            if mod is not None and not hasattr(mod, name):
                raise AttributeError(name)
            if isinstance(getattr(mod, name, None), types.ModuleType):
                # A submodule (`from sympy import abc`): its shim.
                import importlib

                return importlib.import_module(f"{self.__name__}.{name}")
            if self.__name__ == "sympy":
                # Root exports need no submodule routing. In particular,
                # `from sympy import *` must not run every family-specific
                # prefix check for each of its hundreds of public names.
                try:
                    return getattr(sympy_bela, name)
                except AttributeError:
                    return Missing(name)
            if (
                self.__name__
                in (
                    "sympy.concrete.tests.test_sums_products",
                    "sympy.core.tests.test_evalf",
                )
                and name == "NS"
            ):
                # Cross-test formatting helper, not a SymPy computation
                # fallback: both sympification and evalf use bela.
                # test_evalf's prints with full_prec=True.
                full = self.__name__ == "sympy.core.tests.test_evalf"

                def NS(e, n=15, **options):
                    value = sympy_bela.sympify(e).evalf(n, **options)
                    return sympy_bela.sstr(value, full_prec=True) if full else str(value)

                return NS
            if ".tests.test_" in self.__name__:
                # A helper another test file defines (test_relational's
                # rel_check): that file's own code, run against bela as
                # the importing test file is.
                helper = test_module(self.__name__)
                if helper is not None and hasattr(helper, name):
                    return getattr(helper, name)
            if self.__name__ == "sympy.abc":
                import importlib

                abc = importlib.import_module("sympy_bela.sympy.abc")
                return getattr(abc, name, None) or sympy_bela.Symbol(name)
            if self.__name__ in (
                "sympy.core.sympify",
                "sympy.core.decorators",
                "sympy.core.intfunc",
            ) and hasattr(sympy_bela.core, name):
                return getattr(sympy_bela.core, name)
            if self.__name__.startswith("sympy.parsing"):
                import importlib

                sub = self.__name__.removeprefix("sympy.parsing")
                mod = importlib.import_module("sympy_bela.sympy.parsing" + sub)
                if hasattr(mod, name):
                    return getattr(mod, name)
            if self.__name__ == "sympy.core.kind":
                import importlib

                kind = importlib.import_module("sympy_bela.sympy.kind")
                if hasattr(kind, name):
                    return getattr(kind, name)
            if self.__name__ == "sympy.core.random":
                # SymPy's random helpers are pure Python over `random`;
                # the seeded generators (`_randint`) are sympy_bela._random's.
                import importlib
                import random

                ours = importlib.import_module("sympy_bela._random")
                if hasattr(ours, name):
                    return getattr(ours, name)
                if hasattr(random, name):
                    return getattr(random, name)
            if self.__name__.startswith("sympy.functions"):
                import importlib

                sub = self.__name__.removeprefix("sympy.functions")
                try:
                    mod = importlib.import_module("sympy_bela.sympy.functions" + sub)
                except ImportError:
                    mod = None
                if mod is not None and hasattr(mod, name):
                    return getattr(mod, name)
            if self.__name__ == "sympy.series.gruntz":
                import importlib

                gz = importlib.import_module("sympy_bela.series.gruntz")
                if hasattr(gz, name):
                    return getattr(gz, name)
            if self.__name__.startswith("sympy.printing."):
                import importlib

                sub = self.__name__.removeprefix("sympy.printing.")
                try:
                    mod = importlib.import_module("sympy_bela.sympy.printing." + sub)
                except ImportError:
                    mod = None
                if mod is not None and hasattr(mod, name):
                    return getattr(mod, name)
            if self.__name__.startswith("sympy.polys"):
                import importlib

                # A polys submodule bela mirrors wins (its names, e.g.
                # polyoptions.Domain, can differ from the package's).
                if self.__name__ != "sympy.polys":
                    try:
                        sub = importlib.import_module(
                            "sympy_bela.sympy" + self.__name__.removeprefix("sympy")
                        )
                    except ImportError:
                        sub = None
                    if sub is not None and hasattr(sub, name):
                        return getattr(sub, name)
                polys = importlib.import_module("sympy_bela.sympy.polys")
                if hasattr(polys, name):
                    return getattr(polys, name)
            if self.__name__.startswith("sympy.simplify."):
                import importlib

                sub = self.__name__.removeprefix("sympy.simplify.")
                try:
                    mod = importlib.import_module("sympy_bela.sympy.simplify." + sub)
                except ImportError:
                    mod = None
                if mod is not None and hasattr(mod, name):
                    return getattr(mod, name)
            if self.__name__.startswith("sympy.polys."):
                import importlib

                polys = importlib.import_module("sympy_bela.sympy.polys")
                if hasattr(polys, name):
                    return getattr(polys, name)
            if self.__name__.startswith("sympy.solvers."):
                import importlib

                sub = self.__name__.removeprefix("sympy.solvers.")
                try:
                    mod = importlib.import_module("sympy_bela.sympy.solvers." + sub)
                except ImportError:
                    mod = None
                if mod is not None and hasattr(mod, name):
                    return getattr(mod, name)
            # Any other sympy.X.Y: sympy_bela.X.Y if bela has that module. A
            # package or nested module mirrors SymPy's layout, so it wins
            # over the top-level names; a flat top-level module only fills
            # gaps, as its names may differ.
            sub = self.__name__.removeprefix("sympy")
            mod = None
            if sub:
                import importlib

                try:
                    mod = importlib.import_module("sympy_bela.sympy" + sub)
                except ImportError:
                    pass
            if (
                mod is not None
                and hasattr(mod, name)
                and (
                    hasattr(mod, "__path__")
                    or sub.count(".") > 1
                    or not hasattr(sympy_bela, name)
                )
            ):
                return getattr(mod, name)
            if hasattr(sympy_bela, name):
                return getattr(sympy_bela, name)
            if mod is not None and hasattr(mod, "__path__"):
                # A submodule not imported yet (`from sympy.physics import
                # hydrogen`, which SymPy's import system resolves): its
                # shim, if bela has the module.
                import importlib.util

                twin = f"sympy_bela.sympy{sub}.{name}"
                try:
                    spec = importlib.util.find_spec(twin)
                except ModuleNotFoundError as error:
                    if error.name != twin:
                        raise
                    spec = None
                if spec is not None:
                    return importlib.import_module(f"{self.__name__}.{name}")
            return Missing(name)

    # Real SymPy modules: the test framework and pure-Python helpers.
    keep = KEEP
    for name in list(sys.modules):
        if (name == "sympy" or name.startswith("sympy.")) and not name.startswith(keep):
            sys.modules[name] = Shim(name)
    # Import the twins without rebinding the root dialect captured by Shim.
    sys.modules["sympy.utilities.lambdify"] = importlib.import_module(
        "sympy_bela.sympy.utilities.lambdify"
    )
    # PythonMPQ is pickled by reference: this path must find bela's class.
    sys.modules["sympy.external.pythonmpq"] = importlib.import_module(
        "sympy_bela.sympy.external.pythonmpq"
    )

    from pathlib import Path

    real_root = Path(real["sympy"].__file__).parent
    test_modules = {}

    def test_module(name):
        """SymPy's test module ``name`` run with the redirected imports
        (None if it fails to load)."""
        if name not in test_modules:
            test_modules[name] = None
            path = real_root.joinpath(*name.split(".")[1:]).with_suffix(".py")
            spec = importlib.util.spec_from_file_location(f"_bela_suite.{name}", path)
            if spec is not None and spec.loader is not None:
                mod = importlib.util.module_from_spec(spec)
                was = importing[0]
                importing[0] = True
                try:
                    spec.loader.exec_module(mod)
                except Exception:  # noqa: BLE001 - only the helper matters
                    mod = None
                finally:
                    importing[0] = was
                test_modules[name] = mod
        return test_modules[name]

    def real_module_exists(name: str) -> bool:
        base = real_root.joinpath(*name.split(".")[1:])
        return (
            name in real
            or base.with_suffix(".py").is_file()
            or (base / "__init__.py").is_file()
        )

    class Finder:
        """Shims for sympy modules that weren't imported yet."""

        def find_spec(self, name, path=None, target=None):
            if (name == "sympy" or name.startswith("sympy.")) and not name.startswith(
                keep
            ):
                # Only modules real SymPy has: `from sympy import X` falls
                # back to importing `sympy.X`, which must fail as in SymPy.
                if not real_module_exists(name):
                    return None
                return importlib.util.spec_from_loader(name, self)
            return None

        def create_module(self, spec):
            return Shim(spec.name)

        exec_module = _exec_twin

    sys.meta_path.insert(0, Finder())
