"""SymPy's deprecation warning machinery, as ``sympy.utilities.exceptions``:
``SymPyDeprecationWarning``, ``sympy_deprecation_warning`` and
``ignore_warnings``."""

from __future__ import annotations

import contextlib
import sys
import warnings
from textwrap import dedent

from sympy_bela import _naming

__all__ = ["SymPyDeprecationWarning", "ignore_warnings", "sympy_deprecation_warning"]


class SymPyDeprecationWarning(DeprecationWarning):
    """A warning for a deprecated feature, naming the version that
    deprecated it and its entry in SymPy's active-deprecations page."""

    def __init__(
        self, message, *, deprecated_since_version, active_deprecations_target
    ):
        super().__init__(message, deprecated_since_version, active_deprecations_target)
        if not isinstance(deprecated_since_version, str):
            raise TypeError(
                "'deprecated_since_version' should be a string, "
                f"got {deprecated_since_version!r}"
            )
        if any(c in active_deprecations_target for c in "()="):
            raise ValueError(
                "active_deprecations_target be the part inside of the '(...)='"
            )
        self.message = message
        self.deprecated_since_version = deprecated_since_version
        self.active_deprecations_target = active_deprecations_target
        self.full_message = (
            f"\n\n{dedent(message).strip()}\n\n"
            "See https://docs.sympy.org/latest/explanation/active-deprecations.html"
            f"#{active_deprecations_target}\nfor details.\n\n"
            f"This has been deprecated since SymPy version {deprecated_since_version}. It\n"
            "will be removed in a future version of SymPy.\n"
        )

    def __str__(self):
        return self.full_message

    def __repr__(self):
        return (
            f"{type(self).__name__}({self.message!r}, "
            f"deprecated_since_version={self.deprecated_since_version!r}, "
            f"active_deprecations_target={self.active_deprecations_target!r})"
        )

    def __eq__(self, other):
        return isinstance(other, SymPyDeprecationWarning) and self.args == other.args

    __hash__ = DeprecationWarning.__hash__

    @classmethod
    def _new(cls, message, deprecated_since_version, active_deprecations_target):
        return cls(
            message,
            deprecated_since_version=deprecated_since_version,
            active_deprecations_target=active_deprecations_target,
        )

    def __reduce__(self):
        return (
            self._new,
            (
                self.message,
                self.deprecated_since_version,
                self.active_deprecations_target,
            ),
        )


# Shown once per location, not hidden as DeprecationWarnings are by default.
warnings.simplefilter("once", SymPyDeprecationWarning)


def sympy_deprecation_warning(
    message, *, deprecated_since_version, active_deprecations_target, stacklevel=3
):
    """Warn that a feature is deprecated. The default ``stacklevel`` points
    at the caller of the function that calls this one."""
    w = SymPyDeprecationWarning(
        message,
        deprecated_since_version=deprecated_since_version,
        active_deprecations_target=active_deprecations_target,
    )
    # Skip the naming and alias loaders like importlib itself, so that a
    # warning raised while a module loads still points at its importer.
    loaders = (_naming.__file__,)
    if (alias := sys.modules.get("sympy_bela._sympy_alias")) is not None:
        loaders += (alias.__file__,)
    if sys.version_info >= (3, 14):
        warnings.warn(w, stacklevel=stacklevel, skip_file_prefixes=loaders)
    else:
        warnings.warn(w, stacklevel=_past_loader(sys._getframe(), stacklevel, loaders))


def _past_loader(frame, stacklevel, loaders):
    """``stacklevel`` from ``frame`` with bela's loader frames not counted:
    before 3.14, ``skip_file_prefixes`` skips only the frame a
    stacklevel lands on, not the frames on the way. Counts as CPython's
    warnings do, which pass over the import machinery's own frames."""
    level = remaining = stacklevel
    while remaining > 1 and frame is not None:
        frame = frame.f_back
        while frame is not None and _import_machinery(frame.f_code.co_filename):
            frame = frame.f_back
        if frame is not None and frame.f_code.co_filename in loaders:
            level += 1
        else:
            remaining -= 1
    return level


def _import_machinery(filename):
    return "importlib" in filename and "_bootstrap" in filename


@contextlib.contextmanager
def ignore_warnings(warningcls):
    """Suppress the warnings of class ``warningcls`` inside the block, even
    where warnings are errors."""
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always", warningcls)
        yield
    for w in caught:
        if not issubclass(w.category, warningcls):
            warnings.warn_explicit(w.message, w.category, w.filename, w.lineno)
