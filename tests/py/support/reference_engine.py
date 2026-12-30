"""Proof that a reference answer comes from SymPy, not from bela.

A reference is a function a test passes in, often one that takes the package
as an argument. If a wrong name reaches it, bela's answer is stored as SymPy's
and compared with itself from then on. While a reference is computed,
``only_sympy`` watches which functions start: SymPy's must, bela's must not.
"""

import sys
from contextlib import contextmanager
from importlib.util import find_spec
from pathlib import Path
from types import ModuleType

import pristine_python

ENGINES = {"sympy": "sympy", "sympy_bela": "bela"}


class WrongEngine(AssertionError):
    """A reference that bela computed, or that no engine did."""


def _directory(package):
    return str(Path(find_spec(package).origin).parent)


def _owner(value):
    """The engine a called object, or a module, belongs to."""
    from sympy_bela._sympy_bela import Base

    if isinstance(value, ModuleType):
        return ENGINES.get(value.__name__.partition(".")[0])
    this = getattr(value, "__self__", None)
    if this is not None and not isinstance(this, ModuleType):
        value = this  # A method: ask for the object's class.
    cls = value if isinstance(value, type) else type(value)
    if issubclass(cls, Base):
        return "bela"
    package, _, rest = str(getattr(cls, "__module__", "")).partition(".")
    if package == "sympy":
        # bela's classes give SymPy's module as theirs: look who has this one.
        has = [
            getattr(sys.modules.get(f"{engine}.{rest}"), cls.__name__, None)
            for engine in ENGINES
        ]
        return "bela" if cls is has[1] or has[0] not in (None, cls) else "sympy"
    if package not in ENGINES:
        package = str(getattr(value, "__module__", "")).partition(".")[0]
    return ENGINES.get(package)


def _named(compute):
    """The engines a reference names itself: ``lambda: run(sympy, case)``."""
    code = getattr(compute, "__code__", None)
    if code is None:
        return set()
    values = [compute.__globals__.get(name) for name in code.co_names]
    values += [cell.cell_contents for cell in compute.__closure__ or ()]
    return {_owner(value) for value in values if isinstance(value, ModuleType)}


@contextmanager
def only_sympy(case, compute):
    # bela documents its objects when pydoc is first imported, whoever does it.
    import pydoc  # noqa: F401

    sympy, bela = _directory("sympy"), _directory("sympy_bela")
    # bela's import hook sees every import, SymPy's too.
    hook = str(Path(bela) / "_naming.py")
    used = {"sympy": False, "child": False}
    ours = []

    def started(code, offset):
        file = code.co_filename
        if file.startswith(sympy):
            used["sympy"] = True
        elif file.startswith(bela) and file != hook:
            ours.append(f"{file.removeprefix(bela)[1:]}: {code.co_name}")
        elif file.endswith(("subprocess.py", "multiprocessing/process.py")):
            used["child"] = True  # Checked by the runner of that child.
        return monitoring.DISABLE  # Once per function: this must cost nothing.

    def called(code, offset, function, argument):
        # Functions without Python code: bela's own, and SymPy's memos.
        # The others are seen when they start.
        owner = None if hasattr(function, "__code__") else _owner(function)
        if owner == "bela" and code.co_filename != hook:
            ours.append(repr(function))
        elif owner == "sympy":
            used["sympy"] = True
        return monitoring.DISABLE  # Once per place.

    monitoring = sys.monitoring
    tool = next((i for i in (4, 3, 0) if monitoring.get_tool(i) is None), None)
    if tool is None:
        yield
        return
    monitoring.use_tool_id(tool, "reference engine")
    children = pristine_python.REFERENCE_CHILDREN
    try:
        monitoring.register_callback(tool, monitoring.events.PY_START, started)
        monitoring.register_callback(tool, monitoring.events.CALL, called)
        monitoring.set_events(tool, monitoring.events.PY_START | monitoring.events.CALL)
        monitoring.restart_events()
        yield
    finally:
        monitoring.set_events(tool, 0)
        monitoring.register_callback(tool, monitoring.events.PY_START, None)
        monitoring.register_callback(tool, monitoring.events.CALL, None)
        monitoring.free_tool_id(tool)
    if ours:
        raise WrongEngine(f"the SymPy reference {case!r} ran bela: {ours[:5]}")
    if not (
        used["sympy"]
        or used["child"]
        or pristine_python.REFERENCE_CHILDREN > children
        # An attribute of a class, or a number: nothing was called.
        or _named(compute) == {"sympy"}
    ):
        raise WrongEngine(f"the SymPy reference {case!r} did not run SymPy")
