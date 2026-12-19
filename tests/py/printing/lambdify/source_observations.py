"""Fresh-process, byte-exact source and live callback observations for PR4."""

import json
import os

os.environ["SYMPY_GROUND_TYPES"] = "python"
import sympy_bela.sympy as s
from sympy_bela import _sympy_bela as r
from sympy_bela.sympy.utilities.lambdify import (
    _imp_namespace,
    implemented_function,
    lambdastr,
)


def observations():
    x, y, z = s.symbols("x y z")
    f = s.Function("f")
    cases = [
        ("plain", [x, y], x + y, False, None),
        ("keyword", [s.Symbol("lambda")], s.Symbol("lambda") + 1, False, None),
        ("nested", [x, [y, z]], [x + y, (z, x)], False, None),
        ("empty_tuple", [], (), False, None),
        ("dummy", [x, y], x + y, True, None),
        ("function", [f(x)], f(x) + 1, False, None),
        ("derivative", [s.Derivative(f(x), x)], s.Derivative(f(x), x) + 1, False, None),
        ("subs", [x, y], s.Subs(x + y, x, y), False, None),
        ("cse", [x, y], z + 1, False, [(z, x + y)]),
        ("cse_delete", [x], x + 1, False, [(y, None)]),
        ("dict", [x], {x: [x + 1]}, False, None),
        ("matrix", [x], s.Matrix([[x, x + 1]]), False, None),
        ("multiline", [x], "x\n+ 1", False, None),
    ]
    out = {}

    def save(name, call):
        try:
            out[name] = ["ok", call()]
        except BaseException as exc:  # noqa: BLE001 - include the existing PyO3 PanicException
            out[name] = ["error", type(exc).__name__, str(exc)]

    for name, args, expr, dummy, cses in cases:
        save(
            name,
            lambda args=args, expr=expr, dummy=dummy, cses=cses: r._lambdify_source(
                "made", args, expr, None, dummy, cses
            ),
        )
    trace = []

    class Printer:
        def __init__(self):
            trace.append("init")

        def doprint(self, expr):
            trace.append(["print", str(expr)])
            return str(expr)

    save(
        "printer_class",
        lambda: r._lambdify_source(
            "made", [x, [y, z]], [x + y, z], Printer, False, [(z, x + y)]
        ),
    )
    out["printer_class_trace"] = trace[:]
    trace.clear()

    def printer(expr):
        trace.append(str(expr))
        return str(expr)

    save(
        "printer_function", lambda: r._lambdify_source("made", [x], (x, x + 1), printer)
    )
    out["printer_function_trace"] = trace[:]
    trace.clear()
    # The evaluator captures the actual inspect module before calling a user
    # predicate. Replacing sys.modules must not recapture another namespace.
    import inspect
    import sys
    import types

    old_isfunction = inspect.isfunction
    replacement = types.ModuleType("inspect")
    replacement.__dict__.update(inspect.__dict__)
    replacement.isclass = lambda value: False

    def replacing(value):
        trace.append("isfunction")
        sys.modules["inspect"] = replacement
        return False

    inspect.isfunction = replacing
    try:
        save("inspect_capture", lambda: r._lambdify_source("made", [x], x, Printer))
    finally:
        inspect.isfunction = old_isfunction
        sys.modules["inspect"] = inspect
    out["inspect_capture_trace"] = trace[:]
    trace.clear()

    def pairs():
        trace.append("outer-start")

        def pair():
            trace.append("pair-first")
            yield y
            trace.append("pair-second")
            yield x + 1
            trace.append("NEVER-third")
            raise AssertionError("overconsumed")

        yield pair()
        trace.append("outer-end")

    save(
        "lazy_cses", lambda: r._lambdify_source("made", [x], y, printer, False, pairs())
    )
    out["lazy_trace"] = trace[:]
    trace.clear()
    marker = RuntimeError("same printer exception")

    def failing(expr):
        raise marker

    try:
        r._lambdify_source("made", [x], x, failing)
    except RuntimeError as exc:
        out["exception_identity"] = [exc is marker, type(exc).__name__, str(exc)]

    # Callable object printing is a method lookup, not arbitrary __call__.
    class CallableOnly:
        def __call__(self, expr):
            return "BAD"

    save("callable_only", lambda: r._lambdify_source("made", [x], x, CallableOnly()))
    implementation = lambda a: a + 7
    F = implemented_function("F", implementation)
    G = implemented_function("G", lambda a: a - 2)
    namespace = {"sentinel": implementation}
    got = _imp_namespace({F(x): [G(x), F(x)]}, namespace)
    out["namespace"] = [
        got is namespace,
        list(got),
        got["F"] is implementation,
        got["sentinel"] is implementation,
    ]

    class Namespace(dict):
        def __iter__(self):
            raise AssertionError("dict iterator override")

        def __getitem__(self, key):
            raise AssertionError("dict get override")

        def __setitem__(self, key, value):
            raise AssertionError("dict set override")

    ns = Namespace()
    got = _imp_namespace([F(x), G(x)], ns)
    out["namespace_subclass"] = [
        got is ns,
        list(dict.keys(ns)),
        dict.__getitem__(ns, "F") is implementation,
    ]
    H = implemented_function("F", lambda a: a - 7)
    save("namespace_conflict", lambda: list(_imp_namespace([F(x), H(x)])))
    comparison_error = RuntimeError("same comparison exception")

    class Implementation:
        def __call__(self, value):
            return value

        def __ne__(self, other):
            trace.append("implementation-ne")
            raise comparison_error

    first = Implementation()
    second = Implementation()
    A = implemented_function("collision", first)
    B = implemented_function("collision", second)
    try:
        _imp_namespace([A(x), B(x)])
    except RuntimeError as exc:
        out["namespace_exception_identity"] = [
            exc is comparison_error,
            type(exc).__name__,
            str(exc),
        ]
    out["namespace_comparison_trace"] = trace[:]
    trace.clear()
    # Builtin dict traversal must retain only the current storage pair, not
    # a hidden cached tuple that delays finalizers until the next size check.
    data = {}

    class Dropping:
        args = ()

        @property
        def func(self):
            trace.append("drop-func")
            del data["first"]
            return F

        def __del__(self):
            trace.append("drop-finalizer")
            data["third"] = "new"

    data["first"] = Dropping()
    data["second"] = "sentinel"
    save("namespace_finalizer", lambda: list(_imp_namespace(data)))
    out["namespace_finalizer_trace"] = trace[:]
    out["namespace_finalizer_keys"] = list(data)
    trace.clear()
    save("lambdastr_nested", lambda: lambdastr([x, [y, z]], x + y + z))
    save("lambdastr_callback", lambda: lambdastr([x], x + 1, printer=printer))
    out["lambdastr_trace"] = trace[:]
    for label, args, expr, dummify, cses in cases:
        if cses is None:
            save(
                "legacy_" + label,
                lambda args=args, expr=expr, dummify=dummify: r._lambdastr(
                    args, expr, dummify=dummify
                ),
            )
    trace.clear()
    save("legacy_printer_class", lambda: r._lambdastr([x, [y]], x + y, Printer))
    out["legacy_printer_class_trace"] = trace[:]
    trace.clear()
    save("legacy_default_dummify", lambda: r._lambdastr([f(x)], f(x)))
    for modules in (
        [],
        ["math"],
        ["numpy"],
        ["mpmath"],
        ["numpy", "mpmath"],
        [{"u": "one", "v": "two"}, {"v": "three", "w": "four"}],
    ):

        def choose(modules=modules):
            p = r._lambdify_printer(modules)
            return [type(p).__name__, list(p._settings["user_functions"].items())]

        save("choose_" + str(modules), choose)

    class Named:
        @property
        def __name__(self):
            trace.append("module-name")
            return "numpy"

    save("module_name_callback", lambda: type(r._lambdify_printer([Named()])).__name__)
    out["module_name_trace"] = trace[:]
    trace.clear()
    from sympy_bela.sympy.printing import numpy as np_module

    original_class = np_module.NumPyPrinter
    armed = [False]

    class Key(str):
        def __hash__(self):
            if armed[0]:
                trace.append("key-hash")
                np_module.NumPyPrinter = object
            return str.__hash__(self)

    ns = {Key("custom"): "callable"}
    armed[0] = True
    try:
        save(
            "selected_class_capture",
            lambda: type(r._lambdify_printer(["numpy", ns])).__name__,
        )
    finally:
        np_module.NumPyPrinter = original_class
        armed[0] = False
    out["class_capture_trace"] = trace[:]
    trace.clear()

    class Text(str):
        def __str__(self):
            trace.append("NEVER-text-str")
            return "wrong"

    save(
        "printer_str_subclass",
        lambda: r._lambdify_source("made", [x], x, lambda expr: Text("raw")),
    )
    out["printer_str_subclass_trace"] = trace[:]
    trace.clear()

    class ForeignGraph:
        _iterable = True

        def __iter__(self):
            trace.append("doc-iter")
            return iter([x, [y]])

        def __str__(self):
            trace.append("doc-str")
            return "foreign graph"

    for limit in (None, -1, 0, 1, 2, 3, 4, 10):
        save(
            f"docstring_foreign_{limit}",
            lambda limit=limit: r._lambdify_docstring(
                ["x", "y"],
                ForeignGraph(),
                "def func(x, y):\\n    return x + y\\n",
                ["from math import sin"],
                limit,
            ),
        )
        out[f"docstring_trace_{limit}"] = trace[:]
        trace.clear()
    out["module_tables"] = {
        k: [
            {name: repr(value) for name, value in default.items()},
            list(translations.items()),
            list(imports),
        ]
        for k, (default, translations, imports) in r._lambdify_modules().items()
    }
    for limit in (None, -1, 0, 1, 100):
        save(
            "doc_" + str(limit),
            lambda limit=limit: r._lambdify_docstring(
                ["x", "y"],
                x + y,
                "def made(x,y):\n    return x + y\n",
                ["from math import sin"],
                limit,
            ),
        )
    from sympy_bela.sympy.printing.pretty.stringpict import prettyForm
    from sympy_bela.sympy.printing.pycode import pycode

    save("pycode", lambda: pycode(s.sin(x) + s.Rational(1, 2)))
    save("ccode", lambda: s.ccode(s.Piecewise((x, x > 0), (0, True))))
    save("fcode", lambda: s.fcode(x + y))
    a = prettyForm("x")
    b = prettyForm("y\nz", baseline=1)
    out["pretty"] = [a.above(b), a.below(b), a.right(b), repr(a), a.__getstate__()[:4]]
    return out


if __name__ == "__main__":
    print(
        "PR4_OBSERVATIONS "
        + json.dumps(observations(), sort_keys=True, ensure_ascii=False)
    )
