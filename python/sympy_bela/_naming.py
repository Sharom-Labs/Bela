"""SymPy's ``__module__`` for bela's classes: each ``sympy_bela`` module, once
loaded, has its classes renamed by ``sympy_bela._sympy_bela.naming.name_module``
(so ``type(Integer(1))`` is ``<class 'sympy.core.numbers.Integer'>``),
and gets the names its SymPy twin re-exports (``sympy_bela._reexports``).

The same hook gives bela's objects SymPy's docstrings, once they are
first wanted: when a module showing documentation (``pydoc`` for
``help()``, IPython, an editor's completion library) is loaded, or at the
end of ``import sympy_bela`` if one is already."""

import sys
from importlib.machinery import PathFinder

# Modules whose loading means docstrings will be shown.
DOC_READERS = frozenset({"pydoc", "IPython", "jedi", "sphinx"})


def _named(run):
    def exec_module(module):
        run(module)
        from sympy_bela import _reexports
        from sympy_bela._sympy_bela import naming

        naming.name_module(module)
        _reexports.install(module)

    return exec_module


def reuse_loaded_spec(module):
    # The rest loaded it: the import system, which goes on to load the
    # spec it is given, gets the module's own back, its loader made to
    # hand over the module as it is, once.
    loader = module.__spec__.loader
    saved = {
        k: loader.__dict__[k]
        for k in ("create_module", "exec_module")
        if k in loader.__dict__
    }

    def create_module(spec):
        return module

    def exec_module(m):
        for k in ("create_module", "exec_module"):
            if k in saved:
                setattr(loader, k, saved[k])
            else:
                delattr(loader, k)

    loader.create_module = create_module
    loader.exec_module = exec_module
    return module.__spec__


def document_all():
    """Give bela's objects SymPy's docstrings (see the module docs)."""
    from sympy_bela._sympy_bela import naming

    naming.document_all()


class _Finder:
    """Finds ``sympy_bela.*`` modules as the path finder does, then names the
    classes of each one it loads; documents bela's objects when a module
    in ``DOC_READERS`` is first imported."""

    @staticmethod
    def find_spec(name, path=None, target=None):
        if not name.startswith("sympy_bela."):
            if name in DOC_READERS and "sympy_bela._sympy_bela" in sys.modules:
                document_all()
            return None
        deferred = sys.modules.get("sympy_bela._deferred")
        if deferred is not None and (spec := deferred.gate_spec(name)) is not None:
            return spec
        if name.startswith("sympy_bela.sympy."):
            from sympy_bela._sympy_alias import _twin_spec

            return _twin_spec(name, "sympy_bela." + name.removeprefix("sympy_bela.sympy."))
        # Before 3.14, importlib does not recheck sys.modules after reading
        # a parent's __path__. That read can complete bela's deferred import
        # and load this very child. Do not execute the child's loader twice.
        if sys.version_info < (3, 14) and target is None:
            module = sys.modules.get(name)
            if module is not None:
                return reuse_loaded_spec(module)
        spec = PathFinder.find_spec(name, path, target)
        loader = getattr(spec, "loader", None)
        if (
            name != "sympy_bela.sympy"
            and loader is not None
            and hasattr(loader, "exec_module")
        ):
            loader.exec_module = _named(loader.exec_module)
        if deferred is not None and spec is not None:
            deferred.loading_spec(spec)
        return spec


def install():
    if not any(isinstance(f, _Finder) for f in sys.meta_path):
        sys.meta_path.insert(0, _Finder())


def finish(name):
    """End of ``import sympy_bela``: queue package ``name``'s own docstrings, and
    document everything if a module in ``DOC_READERS`` is loaded already."""
    from sympy_bela._sympy_bela import naming

    naming.document_module(sys.modules[name])
    if any(m in sys.modules for m in DOC_READERS):
        naming.document_all()
