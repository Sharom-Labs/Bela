"""The deferred part of ``import sympy_bela``.

``import sympy_bela`` loads ``sympy_bela.core`` and defers the rest of
``sympy_bela/__init__.py`` (every other subpackage, and the package namespace)
until it is first needed:

- an attribute of ``sympy_bela`` or ``sympy_bela.core`` the core doesn't define
  (``sympy_bela.Symbol``, ``from sympy_bela import *``, ``dir(sympy_bela)``, ...);
- an import of a ``sympy_bela`` module the bootstrap hasn't loaded
  (``import sympy_bela.sympy.solvers.solveset``): the finder completes the
  package registration before loading the requested submodule;
- a class the engine needs that the core doesn't register (``sin(x)``
  coming back from a core operation), a singleton of ``S`` outside the
  core (``S.Reals``) or ``dir(S)``.

It then runs the rest of ``sympy_bela/__init__.py`` in the package's namespace,
exactly as an eager import does, so every module loads in the same order
and registers the same classes, printers and handlers: the result is the
state an eager import leaves. The only registration the deferred modules
make into state that exists before them, and that other code can observe
first, is the warnings filter of ``SymPyDeprecationWarning``: it is
installed with the core, through a stand-in category that becomes the
real filter entry once the class exists.

Threads
-------
Any number of threads may trigger the load at once, by any route. One of
them (the first to take ``_lock``) loads; every other one waits until the
load is complete and then sees the whole package. Nothing of the partial
state is reachable from another thread meanwhile: the package's
attributes (``_DeferredPackage``), the engine's class lookups and ``S``
(the Rust side checks the loading thread), imports of ``sympy_bela`` modules
not loaded yet (the loader holds their import locks, see 2 below) and of
those it has finished (their specs report "initializing" to other threads
until the end: ``_LoadingSpec``) all wait for it. The extension uses the
stable ABI, which free-threaded builds don't load, so the GIL is always
there; waiting on any of these locks releases it.

Why this cannot deadlock. The locks involved are ``_lock``, the import
system's per-module locks (``_ModuleLock``, reentrant) and its global
import lock (``_imp``, reentrant, held only around finders' ``find_spec``
and its lock bookkeeping).

1. A waiting thread holds none of them while it waits: before blocking on
   ``_lock`` it releases its holds on ``_imp`` and on the module locks of
   ``sympy_bela`` modules not yet in ``sys.modules``: those of the import that
   brought it here (``import a.b.c`` takes ``a.b.c``'s lock, then its
   unloaded parents', before reading the parent's ``__path__``). It takes
   them back afterwards in the order the import system took them (deeper
   module first), so it then contends for them as plain concurrent
   imports do. No module was executing under those locks, so releasing
   them exposes nothing; meanwhile the loader may take them.
2. The loader, holding ``_lock``, first takes the import lock of every
   ``sympy_bela`` module not loaded yet, deeper first, then by name. Until it
   is done no other thread executes a ``sympy_bela`` module: reaching one goes
   through the finder, which waits, or blocks
   on the module's lock, and the core's own modules are loaded already.
   So another thread holds a ``sympy_bela`` module lock only as an import
   walking up from a module to its unloaded parents (strictly decreasing
   depth) before it reaches the finder and waits,
   releasing them (1). All threads take ``sympy_bela`` module locks in one
   global order (deeper first, then by name), so there is no cycle among
   them, and the loader blocks on one only until its holder reaches the
   trigger.
3. The loader then runs the rest, re-entering its own locks (reentrant).
   Beyond those it waits only on ``_imp`` (which no waiting thread holds,
   1) and on the import locks of standard-library and third-party modules
   the rest imports, held by threads importing those modules, which do
   not import bela and so never wait for the loader.
4. No thread holds a Rust mutex while it calls the loader: the engine
   drops its registry lock before a lookup that may load, the rule it
   follows for any call into Python, which may switch threads anyway.

So each wait is on a thread that finishes without waiting back.

Re-entrancy: the loading thread re-entering a trigger mid-load (a module
of the rest reading a ``sympy_bela`` attribute not bound yet, the engine
missing a class not registered yet) gets the partial state an eager import
shows at that point (``load()`` returns false at once; attributes resolve
as they are), as it must for the load to run as the eager import did.
"""

from __future__ import annotations

import _imp
import os
import sys
import threading
import warnings
from importlib import _bootstrap
from importlib.machinery import ModuleSpec
from types import ModuleType

from sympy_bela import _sympy_bela, _naming

#: None before ``import sympy_bela`` gets here, then "pending", "loading" and
#: "loaded".
_state = None
#: Held by the loading thread while it loads.
_lock = threading.Lock()
_loader_thread = None
#: By module name, the names held back while the rest is pending.
_held: dict[str, dict] = {}
_PACKAGE = "sympy_bela"


class _DeferredCategoryType(type):
    """The metaclass of the stand-in warning category: its subclasses are
    those of ``SymPyDeprecationWarning`` once that is defined."""

    def __subclasscheck__(cls, sub):
        real = _real_category()
        return real is not None and issubclass(sub, real)

    def __instancecheck__(cls, obj):
        return cls.__subclasscheck__(type(obj))


class _DeferredSymPyDeprecationWarning(
    DeprecationWarning, metaclass=_DeferredCategoryType
):
    """Stands for ``SymPyDeprecationWarning`` in the warnings filters until
    ``sympy_bela.utilities.exceptions`` defines it."""


_STAND_IN = ("once", None, _DeferredSymPyDeprecationWarning, None, 0)


def _real_category():
    module = sys.modules.get("sympy_bela.utilities.exceptions")
    return getattr(module, "SymPyDeprecationWarning", None)


def _filters() -> list:
    get = getattr(warnings, "_get_filters", None)
    return get() if get is not None else warnings.filters


def _filters_mutated():
    mutated = getattr(warnings, "_filters_mutated", None)
    if mutated is not None:
        mutated()


def _settle_warning_filter():
    """Put ``sympy_bela.utilities.exceptions``'s filter (just added in front)
    where the stand-in is: where an eager import would have added it, ahead
    of the filters there before and behind those added since. Drop it if
    the stand-in was removed, as the filter itself would have been."""
    real = _real_category()
    if real is None:
        return
    item = ("once", None, real, None, 0)
    filters = _filters()
    if item not in filters:
        return
    filters.remove(item)
    if _STAND_IN in filters:
        filters[filters.index(_STAND_IN)] = item
    _filters_mutated()


def _elsewhere() -> bool:
    """Whether another thread is loading the rest."""
    return _state == "loading" and _loader_thread != threading.get_ident()


class _DeferredPackage(ModuleType):
    """The class of the ``sympy_bela`` module while the rest is pending or
    loading (``ModuleType`` again once loaded): a missing attribute loads
    the rest, and while another thread loads it every attribute waits."""

    def __getattribute__(self, name):
        if _elsewhere():
            load()
        return ModuleType.__getattribute__(self, name)

    def __getattr__(self, name):
        if load():
            return getattr(self, name)
        raise AttributeError(
            f"module {_PACKAGE!r} has no attribute {name!r}", name=name, obj=self
        )

    def __dir__(self):
        if load():
            return dir(self)
        return list(vars(self))


class _LoadingSpec(ModuleSpec):
    """The class of the specs of the modules the rest loads, while it
    loads: to other threads they are "initializing" until the end, so an
    import of one finished early waits for the whole (its lock is the
    loader's) instead of returning it within a partial package."""

    @property
    def _initializing(self):
        return _elsewhere() or self.__dict__.get("_initializing", False)

    @_initializing.setter
    def _initializing(self, value):
        self.__dict__["_initializing"] = value


def loading_spec(spec):
    """Called by ``sympy_bela._naming``'s finder with each ``sympy_bela`` module's
    spec (see ``_LoadingSpec``)."""
    if (
        _state == "loading"
        and _loader_thread == threading.get_ident()
        and type(spec) is ModuleSpec
    ):
        spec.__class__ = _LoadingSpec
    return spec


def defer(namespace: dict) -> bool:
    """Called from ``sympy_bela/__init__.py`` once the core is loaded: true when
    the rest is to be deferred (the first import), false when it is to run
    now (the deferred load itself, or a reload)."""
    global _state
    if _state == "pending":
        # ``importlib.reload(sympy_bela)`` before the rest was loaded: load it
        # (running this module's code once more), which the reload's own
        # run then skips.
        load()
        return True
    if _state is not None:
        return False
    package = sys.modules[_PACKAGE]
    core = sys.modules[f"{_PACKAGE}.core"]
    # Keep the path: importlib checks whether the root is a package even
    # in `from sympy_bela import install_as_sympy`, an already bound name.
    _held[_PACKAGE] = {
        k: namespace.pop(k)
        for k in list(namespace)
        if not (k.startswith("_") or k in _BOUND)
    }
    package.__class__ = _DeferredPackage
    vars(core)["__dir__"] = _core_dir
    warnings.simplefilter("once", _DeferredSymPyDeprecationWarning)
    if any(m in sys.modules for m in _naming.DOC_READERS):
        _naming.document_all()
    _state = "pending"
    _sympy_bela._set_deferred_loader(load)
    return True


#: What the root has before it is loaded.
_BOUND = {"LambdifyFallbackWarning", "core", "from_bytes", "install_as_sympy", "to_bytes"}


def pending() -> bool:
    """Whether the rest of ``import sympy_bela`` is still to load."""
    return _state == "pending"


def load() -> bool:
    """Load the rest of ``import sympy_bela`` if it is pending, or wait for the
    thread loading it. True when it is loaded now (by this call or another
    thread's), so a lookup that missed is worth repeating; false when
    nothing changed (it was loaded already, or is loading in this thread,
    which sees the partial state an eager import would)."""
    if _state is None or _state == "loaded":
        return False
    if _loader_thread == threading.get_ident():
        return False
    if not _lock.acquire(blocking=False):
        _wait_for_loader()
        if _state == "pending":  # the loader failed: try again here
            return load()
        return _state == "loaded"
    try:
        if _state != "pending":
            return _state == "loaded"
        _load_locked()
        return True
    finally:
        _lock.release()


def _wait_for_loader():
    """Block until the loading thread is done, holding no import lock the
    loader could need meanwhile (see the module docs, 1)."""
    held = _release_import_locks()
    try:
        with _lock:
            pass
    finally:
        _retake_import_locks(held)


def _release_import_locks():
    """Release this thread's holds on the global import lock and on the
    import locks of ``sympy_bela`` modules not loaded yet (the chain of an
    import in progress): what ``_retake_import_locks`` takes back."""
    me = threading.get_ident()
    imports = 0
    while True:
        try:
            _imp.release_lock()
        except RuntimeError:  # not (or no longer) held by this thread
            break
        imports += 1
    released = []
    for name, ref in list(_bootstrap._module_locks.items()):
        lock = ref()
        if (
            lock is None
            or lock.owner != me
            or not name.startswith(f"{_PACKAGE}.")
            or name in sys.modules
        ):
            continue
        # CPython 3.11 stores the recursion depth as an int. Later
        # versions store one list entry per acquisition.
        count = lock.count
        depth = count if isinstance(count, int) else len(count)
        for _ in range(depth):
            lock.release()
        released.append((name, lock, depth))
    released.sort(key=lambda r: _lock_order(r[0]))
    return imports, released


def _retake_import_locks(held, imports=True):
    """Take back what ``_release_import_locks`` released: the module locks
    in the order the import system takes them, then the global lock."""
    count, released = held
    for _, lock, depth in released:
        for _ in range(depth):
            lock.acquire()
    if imports:
        for _ in range(count):
            _imp.acquire_lock()


def _lock_order(name: str):
    """The order every thread takes ``sympy_bela`` module locks in: deeper
    modules first (an import takes a module's lock before its parents'),
    then by name."""
    return (-name.count("."), name)


def _unloaded_modules() -> list[str]:
    """The ``sympy_bela`` modules (and packages) on disk not loaded yet."""
    found = []

    def walk(directory: str, prefix: str):
        try:
            entries = list(os.scandir(directory))
        except OSError:
            return
        for entry in entries:
            name = entry.name
            if entry.is_dir():
                if name != "__pycache__" and os.path.exists(
                    os.path.join(entry.path, "__init__.py")
                ):
                    found.append(prefix + name)
                    walk(entry.path, prefix + name + ".")
            elif name.endswith(".py") and name != "__init__.py":
                found.append(prefix + name[:-3])

    for directory in sys.modules[_PACKAGE].__path__:
        walk(directory, f"{_PACKAGE}.")
    return [m for m in found if m not in sys.modules]


def _load_locked():
    """Load the rest, holding ``_lock``."""
    global _state, _loader_thread
    _loader_thread = threading.get_ident()
    _state = "loading"
    _sympy_bela._set_deferred_loading(_loader_thread)
    package = sys.modules[_PACKAGE]
    held = {name: list(keys) for name, keys in _held.items()}
    taken = []
    # The loader may have come here through an import too: its own holds go
    # back in the global order with the others' (module docs, 2).
    own = _release_import_locks()
    retaken = False
    try:
        # The import locks of every module of bela not loaded yet (see
        # the module docs, 2), released once the whole is loaded.
        for name in sorted(_unloaded_modules(), key=_lock_order):
            lock = _bootstrap._get_module_lock(name)
            lock.acquire()
            taken.append(lock)
        _retake_import_locks(own, imports=False)
        retaken = True
        for name in list(_held):
            vars(sys.modules[name]).update(_held.pop(name))
        try:
            code = package.__spec__.loader.get_code(_PACKAGE)
            exec(code, vars(package))  # noqa: S102 - the package's own code
        except BaseException:
            for name, keys in held.items():
                ns = vars(sys.modules[name])
                _held[name] = {k: ns.pop(k) for k in keys if k in ns}
            raise
        vars(sys.modules[f"{_PACKAGE}.core"]).pop("__dir__", None)
        vars(package).pop("_deferred", None)
        _settle_warning_filter()
        _state = "loaded"
        package.__class__ = ModuleType
        _sympy_bela._set_deferred_loader(None)
    finally:
        if _state != "loaded":
            _state = "pending"
        _loader_thread = None
        _sympy_bela._set_deferred_loading(0)
        for module in list(sys.modules.values()):
            spec = getattr(module, "__spec__", None)
            if type(spec) is _LoadingSpec:
                spec.__class__ = ModuleSpec
        for lock in reversed(taken):
            lock.release()
        _retake_import_locks(own if not retaken else (own[0], []))


def gate_spec(name):
    """Gate unloaded bela modules and reuse those loaded by the facade."""
    if not (_state == "pending" or _elsewhere()):
        return None
    load()
    module = sys.modules.get(name)
    return None if module is None else _naming.reuse_loaded_spec(module)


def _core_dir():
    load()
    return list(vars(sys.modules[f"{_PACKAGE}.core"]))
