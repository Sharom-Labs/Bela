"""``lambdify``: turn bela expressions into numerical functions.

The generated function's source, ``lambdastr``, the docstring, the choice
of printer and the module tables are Rust
(``crates/bela-py/src/printing/lambdify``); this module imports the
modules into their namespaces and runs the generated source.
"""

from __future__ import annotations

import builtins
import dis
import inspect
import linecache
import weakref
from types import CodeType

import sympy_bela._sympy_bela as _r

__all__ = ["implemented_function", "lambdastr", "lambdify"]

#: ``name: (namespace, default, translations, import commands)``.
MODULES = {
    name: (dict(default), default, translations, imports)
    for name, (default, translations, imports) in _r._lambdify_modules().items()
}
(MATH, MATH_DEFAULT, MATH_TRANSLATIONS, _) = MODULES["math"]
(CMATH, CMATH_DEFAULT, CMATH_TRANSLATIONS, _) = MODULES["cmath"]
(MPMATH, MPMATH_DEFAULT, MPMATH_TRANSLATIONS, _) = MODULES["mpmath"]
(NUMPY, NUMPY_DEFAULT, NUMPY_TRANSLATIONS, _) = MODULES["numpy"]
(SCIPY, SCIPY_DEFAULT, SCIPY_TRANSLATIONS, _) = MODULES["scipy"]
(CUPY, CUPY_DEFAULT, CUPY_TRANSLATIONS, _) = MODULES["cupy"]
(JAX, JAX_DEFAULT, JAX_TRANSLATIONS, _) = MODULES["jax"]
(TENSORFLOW, TENSORFLOW_DEFAULT, TENSORFLOW_TRANSLATIONS, _) = MODULES["tensorflow"]
(TORCH, TORCH_DEFAULT, TORCH_TRANSLATIONS, _) = MODULES["torch"]
(SYMPY, SYMPY_DEFAULT, _, _) = MODULES["sympy"]
(NUMEXPR, NUMEXPR_DEFAULT, NUMEXPR_TRANSLATIONS, _) = MODULES["numexpr"]

lambdastr = _r._lambdastr
_imp_namespace = _r._imp_namespace


def _import(module, reload=False):
    """Fill the namespace of ``module`` (``"math"``, ``"numpy"``, ...)."""
    try:
        namespace, default, translations, import_commands = MODULES[module]
    except KeyError:
        raise NameError(
            f"'{module}' module cannot be used for lambdification"
        ) from None
    if namespace != default:
        if not reload:
            return
        namespace.clear()
        namespace.update(default)
    for command in import_commands:
        if command.startswith("import_module"):
            import importlib

            try:
                namespace.update(importlib.import_module("numexpr").__dict__)
                continue
            except ImportError:
                module = None  # as SymPy's message has it
        else:
            try:
                exec(command, {}, namespace)  # noqa: S102 - the module's imports
                continue
            except ImportError:
                pass
        raise ImportError(f"Cannot import '{module}' with '{command}' command")
    for name, translation in translations.items():
        namespace[name] = namespace[translation]
    if "Abs" not in namespace:
        namespace["Abs"] = abs


_lambdify_generated_counter = 1


def _namespace(m):
    if isinstance(m, str):
        _import(m)
        return MODULES[m][0]
    if isinstance(m, dict):
        return m
    if hasattr(m, "__dict__"):
        return m.__dict__
    raise TypeError(f"Argument must be either a string, dict or module but it is: {m}")


def lambdify(
    args,
    expr,
    modules=None,
    printer=None,
    use_imps=True,
    dummify=False,
    cse=False,
    docstring_limit=1000,
    *,
    broadcast_constants=False,
):
    """Convert an expression into a function for fast numerical evaluation,
    as SymPy's ``lambdify``.

    >>> from sympy_bela.sympy import lambdify, sin, symbols
    >>> x, y = symbols('x y')
    >>> f = lambdify([x, y], sin(x) + y, 'math')
    >>> f(0, 2)
    2.0

    ``modules="bela"`` runs on Bela's own evaluator, without generated
    Python code. It takes numbers and NumPy arrays. Set
    ``broadcast_constants=True`` with this backend to make a constant
    numerical result fill the common shape of the input arrays.

    >>> f = lambdify([x, y], sin(x) + y, 'bela')
    >>> f(0, 2)
    2.0
    """
    from sympy_bela.core import Expr, Symbol

    args, expr = _r._dialect_object(args), _r._dialect_object(expr)
    if modules == "bela" or type(modules) in (list, tuple) and "bela" in modules:
        rest = [m for m in modules if m != "bela"] if modules != "bela" else []
        return _by_bela(
            args,
            expr,
            rest,
            printer,
            use_imps,
            dummify,
            cse,
            docstring_limit,
            broadcast_constants=broadcast_constants,
        )
    if broadcast_constants:
        raise ValueError('broadcast_constants requires modules="bela"')
    if modules is None:
        try:
            _import("scipy")
            modules = ["numpy", "scipy"]
        except ImportError:
            try:
                _import("numpy")
                modules = ["numpy"]
            except ImportError:
                modules = ["math", "mpmath", "sympy"]
    namespaces = [_imp_namespace(expr)] if use_imps else []
    if isinstance(modules, (dict, str)) or not hasattr(modules, "__iter__"):
        namespaces.append(modules)
    else:
        if "numexpr" in modules and len(modules) > 1:
            raise TypeError("numexpr must be the only item in 'modules'")
        namespaces += list(modules)
    namespace = {}
    for m in namespaces[::-1]:
        namespace.update(_namespace(m))
    hidden = {}
    if hasattr(expr, "atoms"):
        symbols = {str(s): s for s in expr.atoms(Symbol)}
        hidden = {name: namespace.get(name) for name in symbols}
        namespace.update(symbols)
    if printer is None:
        printer = _r._lambdify_printer(namespaces)
    if isinstance(args, set):
        from sympy_bela.printing._compat import sympy_deprecation_warning

        sympy_deprecation_warning(
            "\nPassing the function arguments to lambdify() as a set is deprecated. This\n"
            "leads to unpredictable results since sets are unordered. Instead, use a list\n"
            "or tuple for the function arguments.\n            ",
            deprecated_since_version="1.6.3",
            active_deprecations_target="deprecated-lambdify-arguments-set",
        )
    iterable_args = (args,) if isinstance(args, Expr) else args
    # No Python caller when embedded, as when called from Julia or C.
    caller = inspect.currentframe().f_back
    callers = caller.f_locals.items() if caller is not None else ()
    names = []
    for n, var in enumerate(iterable_args):
        if hasattr(var, "name"):
            names.append(var.name)
        else:
            found = [k for k, v in callers if v is var]
            names.append(found[0] if len(found) == 1 else f"arg_{n}")
    if cse is True:
        cses, _expr = _cse(expr)
    elif callable(cse):
        cses, _expr = cse(expr)
    else:
        cses, _expr = (), expr
    funcname = "_lambdifygenerated"
    funcstr = _r._lambdify_source(
        funcname, iterable_args, _expr, printer, bool(dummify), cses
    )
    global _lambdify_generated_counter
    filename = f"<lambdifygenerated-{_lambdify_generated_counter}>"
    _lambdify_generated_counter += 1
    code = compile(funcstr, filename, "exec")
    # An argument can have the name of a constant or function of the modules,
    # such as Symbol("pi") beside pi. Where the body uses both, the arguments
    # get names of their own.
    function = _function_code(code)
    suspects = [
        name
        for name in (*function.co_varnames, *function.co_cellvars)
        if hasattr(builtins, name)
        or (hidden[name] is not None if name in hidden else name in namespace)
    ]
    if suspects:
        renamed = _r._lambdify_source(
            funcname, iterable_args, _expr, printer, True, cses
        )
        other = compile(renamed, filename, "exec")
        clashes = _globals_used(_function_code(other)).intersection(suspects)
        if clashes:
            funcstr, code = renamed, other
            for name in clashes.intersection(hidden):
                del namespace[name]
                if hidden[name] is not None:
                    namespace[name] = hidden[name]
    imp_mod_lines = []
    for mod, keys in (getattr(printer, "module_imports", None) or {}).items():
        for k in keys:
            if k not in namespace:
                ln = f"from {mod} import {k}"
                try:
                    exec(ln, {}, namespace)  # noqa: S102 - the printer's imports
                except ImportError:
                    ln = f"{k} = {mod}.{k}"
                    exec(ln, {}, namespace)  # noqa: S102 - the printer's imports
                imp_mod_lines.append(ln)
    namespace.update({"builtins": builtins, "range": range})
    funclocals = {}
    exec(code, namespace, funclocals)  # noqa: S102
    linecache.cache[filename] = (len(funcstr), None, funcstr.splitlines(True), filename)
    func = funclocals[funcname]
    weakref.finalize(func, linecache.cache.pop, filename, None)
    func.__doc__ = _r._lambdify_docstring(
        [str(n) for n in names], expr, funcstr, imp_mod_lines, docstring_limit
    )
    return func


def _function_code(module):
    """The code of the one function that the code ``module`` defines."""
    return next(c for c in module.co_consts if isinstance(c, CodeType))


def _globals_used(code):
    """The global names that ``code`` and the code in it read."""
    used = {i.argval for i in dis.get_instructions(code) if i.opname == "LOAD_GLOBAL"}
    for inner in code.co_consts:
        if isinstance(inner, CodeType):
            used |= _globals_used(inner)
    return used


def _by_bela(
    args,
    expr,
    rest,
    printer,
    use_imps,
    dummify,
    cse,
    docstring_limit,
    *,
    broadcast_constants=False,
):
    """``lambdify(modules="bela")``, or with ``rest``, the other modules."""
    from sympy_bela._numeric import lambdified

    # `cse=True` changes nothing: Bela always computes a repeated part once.
    refused = (
        "the option printer"
        if printer is not None
        else "a function as the option cse"
        if callable(cse)
        else "other modules beside it"
        if rest
        else "a set of arguments"
        if isinstance(args, set)
        else None
    )

    def otherwise():
        if broadcast_constants:
            raise NotImplementedError(
                "broadcast_constants requires a compiled Bela function"
            )
        return lambdify(
            args, expr, rest or None, printer, use_imps, dummify, cse, docstring_limit
        )

    return lambdified(
        args, expr, otherwise, refused, broadcast_constants=broadcast_constants
    )


def _cse(expr):
    """``cse(expr, list=False)``, as SymPy's ``lambdify(cse=True)``."""
    from sympy_bela.simplify.cse_main import cse

    return cse(expr, list=False)


def implemented_function(symfunc, implementation):
    """Add the numerical ``implementation`` to the function ``symfunc`` (a
    name, or an undefined function), for ``lambdify``.

    >>> from sympy_bela.sympy import lambdify, symbols
    >>> x = symbols('x')
    >>> f = implemented_function('f', lambda x: x + 1)
    >>> lam_f = lambdify(x, f(x))
    >>> lam_f(4)
    5
    """
    from sympy_bela.core import Function
    from sympy_bela.core.function import UndefinedFunction

    if isinstance(symfunc, UndefinedFunction):
        symfunc = symfunc.__name__
    if not isinstance(symfunc, str):
        raise ValueError(  # noqa: TRY004 - as SymPy
            "symfunc should be either a string or an UndefinedFunction instance."
        )
    return type(
        symfunc,
        (Function,),
        {"_imp_": staticmethod(implementation), "__module__": __name__},
    )


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

# Primitive runtime protocol metadata used by the shared composition.
from sympy_bela.matrices import DeferredVector as _DeferredVector
from sympy_bela.utilities.iterables import NotIterable as _NotIterable
from sympy_bela.utilities.iterables import (
    flatten,  # noqa: F401
    iterable,  # noqa: F401
)

_lambdastr_excluded = (str, _DeferredVector, _NotIterable)
_lambdastr_flat_excluded = _DeferredVector
lambdastr = _r._native_function("lambdastr", _sys.modules[__name__])

# The recursive renderer shares the same operation boundary.
_recursive_to_string = _r._native_function(
    "_recursive_to_string", _sys.modules[__name__]
)
