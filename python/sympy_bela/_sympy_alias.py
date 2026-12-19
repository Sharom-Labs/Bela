"""Opt-in import-system aliases; never load real SymPy implicitly."""

import importlib
import importlib.util
import sys
from importlib.machinery import ModuleSpec, PathFinder
from types import ModuleType

COMPAT_VERSION = "1.14.0+bela"


class _Root(ModuleType):
    """Only the root is a proxy, so the two version values remain distinct."""

    def __dir__(self):
        return sorted(
            set(super().__dir__()) | set(dir(sys.modules["sympy_bela.sympy"]))
        )

    def __repr__(self):
        return f"<module 'sympy' (bela alias; API {COMPAT_VERSION})>"


# A virtual package path lets pkgutil discover compatibility modules without
# letting PathFinder load a second copy of a canonical module under `sympy`.
ALIAS_PATH = "bela-alias:sympy"
_SHELLS = {"containers", "kind", "lambda_function", "relational", "strings"}


def _has_compatibility_head(head):
    from sympy_bela._sympy_all import SYMPY_SUBMODULES

    return head in SYMPY_SUBMODULES or head in _SHELLS


class _AliasPath:
    def __init__(self, path):
        if path != ALIAS_PATH:
            raise ImportError

    def find_spec(self, fullname, target=None):
        # Meta-path lookup owns loading; this path is only for enumeration.
        return None

    def iter_modules(self, prefix=""):
        import pkgutil
        from pathlib import Path

        import sympy_bela

        for info in pkgutil.iter_modules([str(Path(sympy_bela.__file__).parent)]):
            if _has_compatibility_head(info.name):
                yield prefix + info.name, info.ispkg


def _publish_shadowed_children(fullname, source, owner, fallback=()):
    # Importlib would overwrite existing exports on the first alias import
    # of a loaded child (e.g. a function or the natural unit system).
    for name, value in list(vars(owner).items()):
        alias = f"{fullname}.{name}"
        child = sys.modules.get(f"{source}.{name}")
        if child is not None and child is not value and alias not in fallback:
            published = sys.modules.setdefault(alias, child)
            if published is child and "__path__" in vars(child):
                _publish_shadowed_children(alias, child.__name__, child, fallback)


class _AliasLoader:
    """Publish twins without letting importlib overwrite their metadata."""

    def __init__(self, fullname, twin, fallback, *, direct_root):
        self.fullname = fullname
        self.twin = twin
        self.direct_root = direct_root
        self.fallback = fallback

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        if self.fullname == "sympy" and not self.direct_root:
            module.__class__ = _Root
            module.__version__ = COMPAT_VERSION
            module.__bela__ = True
            root = importlib.import_module(self.twin)
            module.__path__ = [ALIAS_PATH]
            # Bind the public exports once so IMPORT_STAR uses dictionary
            # lookups, not two Python-level proxy lookups per name. Keep the
            # alias metadata and forward other attributes (e.g. lazy modules).
            exports = vars(root)
            module.__all__ = root.__all__
            module.__dict__.update(
                (name, exports[name])
                for name in module.__all__
                if name != "__version__"
            )
            module.__getattr__ = root.__getattribute__
            _publish_shadowed_children(self.fullname, self.twin, root, self.fallback)
            # Alias consumers can read __doc__ without importing a doc tool.
            from sympy_bela import _naming

            _naming.document_all()
        else:
            # Import into its original name first. Returning the twin from
            # create_module would overwrite its __spec__ with the alias spec.
            __import__(self.twin)
            twin = sys.modules[self.twin]
            if self.fullname == "sympy":
                # Package-version checks in existing clients refer to the
                # SymPy API, not the bela distribution version.
                release = importlib.import_module("sympy_bela.release")
                release.__version__ = twin.__version__ = COMPAT_VERSION
                twin.__path__ = [ALIAS_PATH]
            if "__path__" in vars(twin):
                source = "sympy_bela" if self.fullname == "sympy" else twin.__name__
                _publish_shadowed_children(self.fullname, source, twin, self.fallback)
            sys.modules[self.fullname] = twin


class _Finder:
    """Resolve only twins or explicitly allowed real module subtrees."""

    def __init__(self, fallback, *, direct_root=False):
        self.fallback = fallback
        self.direct_root = direct_root

    def _real_spec(self, fullname):
        """Find installed package files without importing real SymPy's root."""
        path = None
        parts = fullname.split(".")
        for i in range(1, len(parts) + 1):
            spec = PathFinder.find_spec(".".join(parts[:i]), path)
            if spec is None:
                break
            path = spec.submodule_search_locations
            if i < len(parts) and path is None:
                spec = None
                break
        if spec is None:
            raise ModuleNotFoundError(
                f"bela fallback cannot find installed real-SymPy module {fullname!r}",
                name=fullname,
            )
        return spec

    def find_spec(self, fullname, path=None, target=None):
        if fullname != "sympy" and not fullname.startswith("sympy."):
            return None
        if any(
            fullname == prefix or fullname.startswith(prefix + ".")
            for prefix in self.fallback
        ):
            return self._real_spec(fullname)
        return _twin_spec(
            fullname,
            "sympy_bela." + fullname,
            self.fallback,
            direct_root=self.direct_root,
        )


def _twin_spec(fullname, twin, fallback=(), *, direct_root=False):
    if twin != "sympy_bela.sympy":
        head = (
            twin.removeprefix("sympy_bela.sympy.")
            .removeprefix("sympy_bela.")
            .partition(".")[0]
        )
        if not _has_compatibility_head(head) and (
            direct_root or not head.startswith("_")
        ):
            return None
    loaded = sys.modules.get(twin)
    if loaded is not None:
        is_package = hasattr(loaded, "__path__")
    else:
        try:
            spec = importlib.util.find_spec(twin)
        except ModuleNotFoundError as error:
            if not error.name or (
                error.name != twin and not twin.startswith(error.name + ".")
            ):
                raise
            spec = None
        if spec is None:
            return None
        is_package = spec.submodule_search_locations is not None
    loader = _AliasLoader(fullname, twin, fallback, direct_root=direct_root)
    return ModuleSpec(fullname, loader, is_package=is_package)


def install_as_sympy(*, fallback=()):
    """Route future ``sympy`` imports to bela for this process.

    Call before importing SymPy. Repeated calls do nothing. Submodules and
    exported objects are identical to their bela twins; only the root is a
    proxy, reporting ``1.14.0+bela`` without changing bela's own version.
    Missing twins raise ImportError, never implicitly import real SymPy.

    ``fallback=("sympy.testing",)`` explicitly loads that installed real
    module and its descendants instead. Such modules mix the two libraries
    and may be incompatible. Dependencies without twins must also be listed
    explicitly (SymPy 1.14's testing package needs ``sympy.external.gmpy``).
    The first call fixes the fallback policy.
    """
    if any(isinstance(finder, _Finder) for finder in sys.meta_path):
        return
    if "sympy" in sys.modules:
        raise ImportError("bela cannot install aliases: sympy is already imported")
    if isinstance(fallback, str):
        raise TypeError(
            "fallback must be an iterable of sympy module names, not a string"
        )
    fallback = tuple(fallback)
    if any(
        not isinstance(name, str)
        or not name.startswith("sympy.")
        or not all(part.isidentifier() for part in name.split("."))
        for name in fallback
    ):
        raise ValueError("fallback entries must be sympy submodule names, not the root")
    _install_finder(_Finder(fallback))


def install_auto():
    """Install the strict policy used by ``import sympy_bela.auto``."""
    if any(
        isinstance(finder, _Finder) and finder.direct_root for finder in sys.meta_path
    ):
        return
    if any(name == "sympy" or name.startswith("sympy.") for name in sys.modules):
        raise ImportError("sympy_bela.auto must be imported before sympy")
    if any(isinstance(finder, _Finder) for finder in sys.meta_path):
        raise ImportError("sympy_bela.auto must be imported before install_as_sympy()")
    from sympy_bela._sympy_bela import naming

    naming.enable_canonical_pickle_globals()
    _install_finder(_Finder((), direct_root=True))


def _install_finder(finder):
    if _AliasPath not in sys.path_hooks:
        sys.path_hooks.insert(0, _AliasPath)
        sys.path_importer_cache.pop(ALIAS_PATH, None)
    sys.meta_path.insert(0, finder)
