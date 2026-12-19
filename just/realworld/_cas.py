"""CAS estimate by subtraction, without tracing or modifying CAS execution.

Only imports and known non-CAS library boundaries are timed. During an
excluded library call, temporarily wrap symbolic conversions/evalf so that
callbacks count; never install those wrappers on the ordinary CAS path.
"""

import ast
import importlib._bootstrap as bootstrap
import sys
import time
from contextlib import contextmanager
from functools import wraps
from threading import get_ident
from time import perf_counter_ns
from types import FunctionType

LIBRARIES = frozenset({"numpy", "scipy", "pandas", "matplotlib", "IPython", "pylab"})
PLOT_CLASSES = (("matplotlib.axes", "Axes"), ("matplotlib.figure", "Figure"))
CALLBACKS = ("__float__", "__complex__", "__array__", "evalf")
FIELDS = ("wall_ns", "instructions", "cycles")
EXTERNAL = "__realworld_external__"
IMPORT = "__realworld_import__"


def library(name):
    return isinstance(name, str) and name.split(".", 1)[0] in LIBRARIES


class LibraryCalls(ast.NodeTransformer):
    """Wrap library call sites and imports inside module-level control flow.

    Wrapping calls rather than their exports preserves the identity of ufuncs
    and constructors. Local aliases imported directly are recognized; plotting
    objects are handled separately, at their public method boundary.
    """

    def __init__(self, trees):
        self.names = set()
        self.time_modules = set()
        self.scope_depth = 0
        for tree in trees:
            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    self.time_modules.update(
                        a.asname or a.name for a in node.names if a.name == "time"
                    )
                    self.names.update(
                        a.asname or a.name.split(".")[0]
                        for a in node.names
                        if library(a.name)
                    )
                elif (
                    isinstance(node, ast.ImportFrom)
                    and not node.level
                    and library(node.module)
                ):
                    self.names.update(
                        a.asname or a.name for a in node.names if a.name != "*"
                    )
                elif (
                    isinstance(node, ast.ImportFrom)
                    and not node.level
                    and node.module == "time"
                ):
                    self.names.update(
                        a.asname or a.name for a in node.names if a.name == "sleep"
                    )

    def visit_Module(self, node):
        # The child times direct imports itself, including their compilation.
        node.body = [
            stmt if isinstance(stmt, (ast.Import, ast.ImportFrom)) else self.visit(stmt)
            for stmt in node.body
        ]
        return node

    def _visit_scope(self, node):
        self.scope_depth += 1
        try:
            return self.generic_visit(node)
        finally:
            self.scope_depth -= 1

    visit_FunctionDef = visit_AsyncFunctionDef = visit_ClassDef = _visit_scope

    def visit_Import(self, node):
        if (
            self.scope_depth
            or isinstance(node, ast.ImportFrom)
            and node.module == "__future__"
        ):
            return node
        # In particular IMPORT_STAR performs its binding work *after*
        # importlib returns. Time the statement in the same module scope.
        item = ast.withitem(ast.Call(ast.Name(IMPORT, ast.Load()), [], []))
        return ast.copy_location(ast.With([item], [node]), node)

    visit_ImportFrom = visit_Import

    def visit_Call(self, node):
        self.generic_visit(node)
        base = node.func
        while isinstance(base, ast.Attribute):
            base = base.value
        sleep = (
            isinstance(node.func, ast.Attribute)
            and node.func.attr == "sleep"
            and isinstance(node.func.value, ast.Name)
            and node.func.value.id in self.time_modules
        )
        if sleep or (isinstance(base, ast.Name) and base.id in self.names):
            return ast.copy_location(
                ast.Call(
                    ast.Name(EXTERNAL, ast.Load()),
                    [node.func, *node.args],
                    node.keywords,
                ),
                node,
            )
        return node


def accumulate(total, values, sign=1):
    for i, value in enumerate(values):
        if value is not None:
            total[i] += sign * value


def symbolic_methods():
    """Include actual overrides (e.g. a numeric subclass's __float__)."""
    roots = (("core", "Basic"), ("matrices.matrixbase", "MatrixBase"))
    todo = [
        getattr(sys.modules.get(f"{engine}.{module}"), name, None)
        for engine in ("sympy", "sympy_bela")
        for module, name in roots
    ]
    seen, owners = set(), set()
    while todo:
        cls = todo.pop()
        if cls is None or cls in seen:
            continue
        seen.add(cls)
        todo.extend(cls.__subclasses__())
        for owner in cls.__mro__:
            if owner in owners:
                continue
            owners.add(owner)
            for name in CALLBACKS:
                method = vars(owner).get(name)
                if isinstance(method, FunctionType):
                    yield owner, name, method


class Attribution:
    def __init__(self, read, clock=perf_counter_ns):
        self.read = read
        self.clock = clock
        self.thread = get_ident()
        self.importing = False
        self.external_call = False
        self.in_callback = False
        self.excluded = [0, 0, 0]
        self.total = None
        self.methods = None
        self.plots = []
        self.original_load = bootstrap._find_and_load

    def stamp(self):
        wall = self.clock()
        ins, cycles, *_ = self.read()
        return wall, ins, cycles

    def charge(self, start, sign):
        accumulate(
            self.excluded,
            (
                end - begin if end is not None else None
                for begin, end in zip(start, self.stamp())
            ),
            sign,
        )

    def start_cell(self):
        self.excluded[:] = (0, 0, 0)

    def finish_cell(self, cost):
        result = {
            key: max(0, cost[key] - excluded) if cost[key] is not None else None
            for key, excluded in zip(FIELDS, self.excluded)
        }
        if self.total is None:
            self.total = dict.fromkeys(FIELDS, 0)
        for key, value in result.items():
            self.total[key] = None if value is None else self.total[key] + value
        return result

    @contextmanager
    def import_statement(self):
        if self.importing or get_ident() != self.thread:
            yield
            return
        counted = not self.external_call or self.in_callback
        start = self.stamp() if counted else None
        self.importing = True
        try:
            yield
        finally:
            self._finish_import(start)

    def _finish_import(self, start):
        self.importing = False
        self.methods = None  # new CAS modules may have loaded subclasses
        if not self.external_call:
            self._plot_methods()
        if start is not None:
            self.charge(start, 1)

    def _load(self, name, import_):
        if self.importing or get_ident() != self.thread:
            return self.original_load(name, import_)
        # That call also handles cached modules used by importlib.import_module.
        # Cached lookups do not execute module code and need no counter reads.
        cached = sys.modules.get(name)
        if cached is not None and not getattr(
            getattr(cached, "__spec__", None), "_initializing", False
        ):
            return cached
        counted = not self.external_call or self.in_callback
        start = self.stamp() if counted else None
        self.importing = True
        try:
            return self.original_load(name, import_)
        finally:
            self._finish_import(start)

    def _plot_methods(self):
        for module, name in PLOT_CLASSES:
            cls = getattr(sys.modules.get(module), name, None)
            if cls is None or any(owner is cls for owner, *_ in self.plots):
                continue
            for key in dir(cls):
                if key.startswith("_"):
                    continue
                own = vars(cls).get(key)
                method = getattr(cls, key)
                if isinstance(method, FunctionType) and not getattr(
                    method, "__realworld_boundary__", False
                ):
                    wrapped = self.boundary(method)
                    wrapped.__realworld_boundary__ = True
                    setattr(cls, key, wrapped)
                    self.plots.append((cls, key, own))

    def _callback(self, func):
        @wraps(func)
        def timed(*args, **kwargs):
            if self.importing or self.in_callback or get_ident() != self.thread:
                return func(*args, **kwargs)
            start = self.stamp()
            self.in_callback = True
            try:
                return func(*args, **kwargs)
            finally:
                self.in_callback = False
                self.charge(start, -1)

        return timed

    def _callback_arg(self, value):
        if isinstance(value, FunctionType) and value.__code__.co_filename.startswith(
            "<lambdifygenerated-"
        ):
            return self._callback(value)
        return value

    def boundary(self, func):
        @wraps(func)
        def excluded(*args, **kwargs):
            if self.external_call or self.importing or get_ident() != self.thread:
                return func(*args, **kwargs)
            return self._run_external(func, args, kwargs)

        return excluded

    def _run_external(self, func, args, kwargs):
        start = self.stamp()
        self.external_call = True
        patched = []
        try:
            if self.methods is None:
                self.methods = [
                    (cls, name, method, self._callback(method))
                    for cls, name, method in symbolic_methods()
                ]
            for cls, name, method, wrapper in self.methods:
                if getattr(cls, name) is method:
                    setattr(cls, name, wrapper)
                    patched.append((cls, name, method, wrapper))
            return func(
                *(self._callback_arg(a) for a in args),
                **{key: self._callback_arg(a) for key, a in kwargs.items()},
            )
        finally:
            for cls, name, method, wrapper in reversed(patched):
                if vars(cls).get(name) is wrapper:
                    setattr(cls, name, method)
            self.external_call = False
            self._plot_methods()
            self.charge(start, 1)

    def external(self, func, /, *args, **kwargs):
        if self.external_call or self.importing or get_ident() != self.thread:
            return func(*args, **kwargs)
        if func is time.sleep:
            start = self.stamp()
            try:
                return func(*args, **kwargs)
            finally:
                self.charge(start, 1)
        # Aliases can be shadowed. Do not classify a function by variable name.
        owner = getattr(func, "__self__", None)
        names = (
            getattr(func, "__module__", None),
            getattr(owner, "__name__", None),
            type(owner).__module__,
            type(func).__module__,
        )
        if any(map(library, names)) and not getattr(
            func, "__realworld_boundary__", False
        ):
            return self._run_external(func, args, kwargs)
        return func(*args, **kwargs)

    def __enter__(self):
        bootstrap._find_and_load = self._load
        self._plot_methods()
        return self

    def __exit__(self, *exc):
        bootstrap._find_and_load = self.original_load
        for cls, name, original in reversed(self.plots):
            if original is None:
                delattr(cls, name)
            else:
                setattr(cls, name, original)
        self.plots.clear()
