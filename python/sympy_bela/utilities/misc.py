"""SymPy's ``sympy.utilities.misc``: string and debugging helpers (Python
plumbing)."""

import os
import struct
import sys
from textwrap import dedent, fill

import sympy_bela._sympy_bela as _r

as_int = _r._native_function("as_int", sys.modules[__name__])


class Undecidable(ValueError):
    """An attempt to decide something that can't be decided (raised where
    a definite answer is required)."""


ARCH = f"{struct.calcsize('P') * 8}-bit"

HASH_RANDOMIZATION = getattr(sys.flags, "hash_randomization", False)


def filldedent(s, w=70, **kwargs):
    """Dedent ``s``, strip its outer blank lines and refill it to width
    ``w``, after a leading newline."""
    return "\n" + fill(dedent(str(s)).strip("\n"), width=w, **kwargs)


replace = _r._native_function("misc.replace", sys.modules[__name__])
translate = _r._native_function("translate", sys.modules[__name__])
strlines = _r._native_function("strlines", sys.modules[__name__])
rawlines = _r._native_function("rawlines", sys.modules[__name__])
func_name = _r._native_function("func_name", sys.modules[__name__])
ordinal = _r._native_function("ordinal", sys.modules[__name__])


def _sympy_debug():
    """``SYMPY_DEBUG``: the top-level flag, else the environment's."""
    import sympy_bela.sympy as sympy_bela

    flag = getattr(sympy_bela, "SYMPY_DEBUG", None)
    if flag is None:
        flag = os.getenv("SYMPY_DEBUG", "False") == "True"
    return flag


_debug_tmp: list[str] = []
_debug_iter = 0


def debug_decorator(func):
    """With ``SYMPY_DEBUG``, print the tree of calls of ``func`` (and its
    nested calls) with their results."""
    if not _sympy_debug():
        return func

    def tree(subtrees):
        def indent(s, last):
            first, *rest = s.split("\n")
            bar = "  " if last else "| "
            return "+-" + first + "\n" + "".join(bar + a + "\n" for a in rest if a)

        n = len(subtrees)
        return "".join(indent(a, i == n - 1) for i, a in enumerate(subtrees))

    def decorated(*args, **kwargs):
        global _debug_tmp, _debug_iter
        outer = _debug_tmp
        _debug_tmp = []
        _debug_iter += 1
        r = func(*args, **kwargs)
        _debug_iter -= 1
        text = f"{func.__name__}{args} = {r}\n"
        if _debug_tmp:
            text += tree(_debug_tmp)
        _debug_tmp = outer
        _debug_tmp.append(text)
        if _debug_iter == 0:
            print(_debug_tmp[0])
            _debug_tmp = []
        return r

    return decorated


def debug(*args):
    """Print ``args`` to stderr when ``SYMPY_DEBUG`` is on."""
    if _sympy_debug():
        print(*args, file=sys.stderr)


def debugf(string, args):
    """Print ``string % args`` to stderr when ``SYMPY_DEBUG`` is on."""
    if _sympy_debug():
        print(string % args, file=sys.stderr)


def find_executable(executable, path=None):
    """The path of ``executable`` on ``path`` (default ``$PATH``), or None.
    Deprecated: use ``shutil.which``."""
    from sympy_bela.utilities.exceptions import sympy_deprecation_warning

    sympy_deprecation_warning(
        """
        sympy.utilities.misc.find_executable() is deprecated. Use the standard
        library shutil.which() function instead.
        """,
        deprecated_since_version="1.7",
        active_deprecations_target="deprecated-find-executable",
    )
    if path is None:
        path = os.environ["PATH"]
    paths = path.split(os.pathsep)
    extlist = [""]
    if os.name == "os2":
        if not os.path.splitext(executable)[1]:
            executable = executable + ".exe"
    elif sys.platform == "win32":
        pathext = os.environ["PATHEXT"].lower().split(os.pathsep)
        if os.path.splitext(executable)[1].lower() not in pathext:
            extlist = pathext
    for ext in extlist:
        name = executable + ext
        if os.path.isfile(name):
            return name
        for p in paths:
            f = os.path.join(p, name)
            if os.path.isfile(f):
                return f
    return None
