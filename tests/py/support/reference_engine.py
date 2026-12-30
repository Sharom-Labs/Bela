"""Proof that a reference answer comes from SymPy, not from bela.

A reference is a function a test passes in, often one that takes the package
as an argument. If a wrong name reaches it, bela's answer is stored as SymPy's
and compared with itself from then on. While a reference is computed,
``only_sympy`` watches which Python code starts: SymPy's must, bela's must not.
"""

import sys
from contextlib import contextmanager
from importlib.util import find_spec
from pathlib import Path

import pristine_python


class WrongEngine(AssertionError):
    """A reference that bela computed, or that no engine did."""


def _directory(package):
    return str(Path(find_spec(package).origin).parent)


@contextmanager
def only_sympy(case):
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

    monitoring = sys.monitoring
    tool = next((i for i in (4, 3, 0) if monitoring.get_tool(i) is None), None)
    if tool is None:
        yield
        return
    monitoring.use_tool_id(tool, "reference engine")
    children = pristine_python.REFERENCE_CHILDREN
    try:
        monitoring.register_callback(tool, monitoring.events.PY_START, started)
        monitoring.set_events(tool, monitoring.events.PY_START)
        monitoring.restart_events()
        yield
    finally:
        monitoring.set_events(tool, 0)
        monitoring.register_callback(tool, monitoring.events.PY_START, None)
        monitoring.free_tool_id(tool)
    if ours:
        raise WrongEngine(f"the SymPy reference {case!r} ran bela: {ours[:5]}")
    if not (
        used["sympy"]
        or used["child"]
        or pristine_python.REFERENCE_CHILDREN > children
    ):
        raise WrongEngine(f"the SymPy reference {case!r} did not run SymPy")
