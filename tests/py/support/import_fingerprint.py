"""A fingerprint of the global state ``import sympy_bela`` sets up, to compare
the deferred import (``sympy_bela._deferred``) with an immediate one.

The fingerprint records what importing a module can change: the modules
loaded; every ``sympy_bela`` module's namespace; the registries in it (dicts,
sets, ``multipledispatch`` dispatchers, the associative-operation
dispatchers) and in its classes' ``__dict__``s; the classes registered
with the engine and the singletons of ``S``; each registered class's
SymPy name, bela home and pickle; and process-wide state (warnings
filters, ``copyreg``, the ``numbers`` ABCs, ``sys`` hooks, the global
parameters). Values are described by name, never by address, so
fingerprints from different processes compare.

Run as a script, it prints the fingerprint taken after the scenario named
on the command line (see ``SCENARIOS``) as JSON.
"""

from __future__ import annotations

import abc
import copyreg
import hashlib
import json
import numbers
import pickle
import re
import sys
import types
import warnings

_SIMPLE = (str, int, float, bool, type(None))


def normalize_address_repr(text: str) -> str:
    """Strip only the address suffix in an angle-bracket object repr."""
    return re.sub(r"(<[^<>\n]+) at 0[xX][0-9a-fA-F]+(?=>)", r"\1", text)


def describe(value) -> str:
    """``value`` by name: stable across processes."""
    if isinstance(value, _SIMPLE):
        return repr(value)
    if isinstance(value, type):
        from sympy_bela._sympy_bela.naming import _bela_module

        return f"{_bela_module(value)}:{value.__qualname__}"
    if isinstance(value, types.ModuleType):
        return f"module {value.__name__}"
    if isinstance(value, tuple):
        return "(" + ", ".join(describe(v) for v in value) + ")"
    if isinstance(value, (types.FunctionType, types.BuiltinFunctionType)):
        return (
            f"{getattr(value, '__module__', '?')}.{getattr(value, '__qualname__', '?')}"
        )
    return f"<{type(value).__module__}.{type(value).__qualname__}>"


def registry_keys(value):
    """The keys of ``value`` if it is a registry (a dict, a set, a
    dispatcher), else None."""
    if isinstance(value, (dict, set, frozenset)):
        return sorted(describe(k) for k in value)
    if isinstance(value, type):
        return None
    try:
        attrs = vars(value)
    except TypeError:
        return None
    funcs = attrs.get("funcs")
    if funcs is None and "_dispatcher" in attrs:
        funcs = getattr(attrs["_dispatcher"], "funcs", None)
    if isinstance(funcs, dict):
        return sorted(describe(k) for k in funcs)
    return None


def bela_modules() -> list[str]:
    return sorted(m for m in sys.modules if m == "sympy_bela" or m.startswith("sympy_bela."))


def module_state(names) -> dict:
    """Namespaces, registries and class dicts of the modules ``names``."""
    out = {}
    # Most modules reference the same interpreter builtins. Record their keys
    # under every module as before, but sort that shared dictionary only once
    # per snapshot. Keep distinct builtins dictionaries separate.
    builtins_keys = {}
    for name in names:
        module = sys.modules.get(name)
        if module is None:
            continue
        ns = dict(vars(module))
        out[f"ns {name}"] = {k: describe(v) for k, v in ns.items()}
        for key, value in ns.items():
            if key == "__builtins__" and type(value) is dict:
                if id(value) not in builtins_keys:
                    builtins_keys[id(value)] = registry_keys(value)
                keys = builtins_keys[id(value)]
            else:
                keys = registry_keys(value)
            if keys is not None:
                out[f"reg {name}.{key}"] = keys
            if isinstance(value, type) and getattr(value, "__module__", "").startswith(
                ("sympy_bela", "sympy")
            ):
                cls = describe(value)
                if f"cls {cls}" in out:
                    continue
                out[f"cls {cls}"] = sorted(value.__dict__)
                for attr, item in value.__dict__.items():
                    keys = registry_keys(item)
                    if keys is not None:
                        out[f"reg {cls}.{attr}"] = keys
    return out


def _digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()[:16]


def engine_state() -> dict:
    import sympy_bela._sympy_bela as r
    from sympy_bela.core.singleton import _SINGLETON_CLASSES, S

    classes, functions, singletons = r._registry_snapshot()
    out = {
        "engine classes": {k: describe(v) for k, v in classes.items()},
        "engine functions": sorted(describe(c) for c in functions),
        "engine singletons": sorted(singletons),
        "S dir": sorted(dir(S)),
        "S classes": sorted(_SINGLETON_CLASSES),
        "S to install": sorted(S._classes_to_install),
    }
    homes = {}
    for cls in {*classes.values(), *functions}:
        try:
            pickled = _digest(pickle.dumps(cls, 4))
        except Exception as e:  # noqa: BLE001 - recorded, compared
            pickled = type(e).__name__
        doc = cls.__dict__.get("__doc__")
        homes[describe(cls)] = [
            cls.__module__,
            cls.__qualname__,
            pickled,
            _digest(doc.encode()) if isinstance(doc, str) else repr(doc),
        ]
    out["engine homes"] = homes
    return out


def process_state() -> dict:
    from sympy_bela.core.parameters import global_parameters

    abcs = {}
    for name in ("Number", "Complex", "Real", "Rational", "Integral"):
        registry = abc._get_dump(getattr(numbers, name))[0]
        abcs[name] = sorted(describe(ref()) for ref in registry if ref() is not None)
    return {
        "warnings": [describe(f) for f in warnings.filters],
        "copyreg": sorted(describe(k) for k in copyreg.dispatch_table),
        "numbers": abcs,
        "displayhook": describe(sys.displayhook),
        "excepthook": describe(sys.excepthook),
        "meta_path": [
            describe(f if isinstance(f, type) else type(f)) for f in sys.meta_path
        ],
        "recursionlimit": sys.getrecursionlimit(),
        "global parameters": sorted(
            (k, repr(getattr(global_parameters, k)))
            for k in dir(global_parameters)
            if not k.startswith("_")
        ),
    }


def fingerprint(names=None) -> dict:
    """The full fingerprint (of every ``sympy_bela`` module, or of ``names``)."""
    modules = bela_modules() if names is None else list(names)
    return {
        "modules": bela_modules(),
        **module_state(modules),
        **engine_state(),
        **process_state(),
    }


def immediate():
    """``import sympy_bela`` followed at once by the deferred part: what the
    eager import did."""
    import sympy_bela  # noqa: F401

    sys.modules["sympy_bela._deferred"].load()


def _attribute():
    import sympy_bela

    sympy_bela.sympy.solve  # noqa: B018


def _submodule():
    import sympy_bela.sympy.solvers.solveset  # noqa: F401


def _from_core():
    from sympy_bela.core import E, Symbol

    x = Symbol("x")
    assert type(E**x).__name__ == "exp"


def _engine_class():
    import sympy_bela.core

    x = sympy_bela.core.Symbol("x")
    y = x + 1
    assert sys.modules["sympy_bela._deferred"].pending()
    assert type(sympy_bela.core.E**y).__name__ == "exp"


def _singleton():
    import sympy_bela.core

    assert str(sympy_bela.core.S.Reals) == "Reals"


def _dir():
    import sympy_bela

    dir(sympy_bela.sympy)


def _star():
    exec("from sympy_bela.sympy import *", {})  # noqa: S102 - the star import itself


def _core_dir():
    import sympy_bela

    dir(sympy_bela.core)


def _docs():
    import pydoc  # noqa: F401 - documents bela's objects

    import sympy_bela

    sympy_bela.sympy.solve  # noqa: B018


def _immediate_docs():
    immediate()
    import pydoc  # noqa: F401


SCENARIOS = {
    "immediate": immediate,
    "attribute": _attribute,
    "submodule": _submodule,
    "from_core": _from_core,
    "engine_class": _engine_class,
    "singleton": _singleton,
    "dir": _dir,
    "star": _star,
    "core_dir": _core_dir,
    "docs": _docs,
    "immediate_docs": _immediate_docs,
}


def _is_deferred_class(value, head: set) -> bool:
    """Whether ``value`` is (or, for a signature, names) a class only a
    module the core doesn't load defines: a registration under it matters
    only once an instance exists, which loads the module (for bela's own,
    the rest of the import first)."""
    if isinstance(value, tuple):
        return any(_is_deferred_class(v, head) for v in value)
    if not isinstance(value, type):
        return False
    from sympy_bela._sympy_bela.naming import _bela_module

    return _bela_module(value) not in head


def audit() -> list[str]:
    """What the deferred part of ``import sympy_bela`` changes in the state the
    core set up (its modules' namespaces, registries and classes, the
    engine's registry, ``S``, process-wide state), other than what the
    deferral accounts for. Each change listed is one a program could see
    before the rest loads, without loading it: empty when there is none."""
    import sympy_bela._sympy_bela as r  # imports sympy_bela, deferring the rest

    head = set(sys.modules)
    # The package's own namespace waits as a whole (see sympy_bela._deferred).
    python_head = sorted(
        m
        for m in bela_modules()
        if not m.startswith("sympy_bela._sympy_bela") and m not in ("sympy_bela", "sympy_bela._deferred")
    )
    before_engine = r._registry_snapshot()[0].copy()
    before = {**module_state(python_head), **process_state()}
    registries = {}
    for name in python_head:
        for key, value in list(vars(sys.modules[name]).items()):
            if registry_keys(value) is not None:
                registries[f"reg {name}.{key}"] = (value, set(_keys(value)))
            if isinstance(value, type):
                for attr, item in list(value.__dict__.items()):
                    if registry_keys(item) is not None:
                        registries[f"reg {describe(value)}.{attr}"] = (
                            item,
                            set(_keys(item)),
                        )
    sys.modules["sympy_bela._deferred"].load()
    after = {**module_state(python_head), **process_state()}
    problems = []
    for key in sorted(set(before) | set(after)):
        if before.get(key) == after.get(key):
            continue
        if key not in before and key.startswith(("cls ", "reg ")):
            continue  # reached through a name added to a namespace (below)
        if key in registries:
            value, old = registries[key]
            added = [k for k in _keys(value) if k not in old]
            if key.endswith("._SINGLETON_CLASSES"):
                # By name: S's lookups load the rest (sympy_bela._deferred).
                added = [value[k] for k in added]
            problems += [
                f"{key}: {describe(k)}"
                for k in added
                if not _is_deferred_class(k, head)
            ]
            if old - set(_keys(value)):
                problems.append(f"{key}: entries removed")
        elif key == "ns sympy_bela.core":
            # Its own __getattr__ loads these (the rest's star import adds
            # them), and the deferral's __dir__ is gone.
            added = set(after[key]) - set(before[key]) - {"__dir__"}
            removed = set(before[key]) - set(after[key]) - {"__dir__"}
            problems += [f"{key}: {n} added" for n in sorted(added - _CORE_LATER)]
            problems += [f"{key}: {n} removed" for n in sorted(removed)]
        elif key == "warnings":
            # SymPyDeprecationWarning's filter, there from the start.
            if [
                f.replace("sympy_bela.utilities.exceptions:SymPyDeprecationWarning", "S")
                for f in after[key]
            ] != [
                f.replace("sympy_bela._deferred:_DeferredSymPyDeprecationWarning", "S")
                for f in before[key]
            ]:
                problems.append(f"{key}: {before[key]} -> {after[key]}")
        elif key == "numbers":
            problems += [
                f"numbers.{abc_name}: {c}"
                for abc_name, classes in after[key].items()
                for c in set(classes) - set(before[key][abc_name])
                if c.split(":")[0] in head
            ]
        elif key == "meta_path":
            if after[key] != before[key]:
                problems.append(f"{key}: {before[key]} -> {after[key]}")
        elif key == "copyreg":
            problems += [
                f"copyreg: {k}"
                for k in set(after[key]) - set(before[key])
                if not k.startswith("sympy_bela.") or k.split(":")[0] in head
            ]
        else:
            problems.append(f"{key}: changed")
    after_engine = r._registry_snapshot()[0]
    problems += [
        f"engine class {k} replaced"
        for k, v in before_engine.items()
        if after_engine.get(k) is not v
    ]
    return problems


#: The names ``sympy_bela.core`` gets once the rest loads (see ``audit``).
_CORE_LATER = {
    "AlgebraicNumber",
    "Dict",
    "Lambda",
    "arity",
    "assumptions",
    "check_assumptions",
    "common_assumptions",
    "failing_assumptions",
    "kind",
    "multidimensional",
    "nfloat",
    "prod",
    "trailing",
    "vectorize",
}


def _keys(value):
    if isinstance(value, (dict, set, frozenset)):
        return list(value)
    attrs = vars(value)
    funcs = attrs.get("funcs")
    if funcs is None:
        funcs = attrs["_dispatcher"].funcs
    return list(funcs)


def main(argv):
    scenario = argv[1]
    if scenario == "audit":
        json.dump(audit(), sys.stdout)
        return
    SCENARIOS[scenario]()
    # Compare the same surface in both runs, including the alias entries
    # which are published on the first explicit deep dialect import.
    _submodule()
    exec("from sympy_bela.sympy import *", {})  # noqa: S102 - the star import itself
    json.dump(fingerprint(), sys.stdout, sort_keys=True)


if __name__ == "__main__":
    main(sys.argv)
