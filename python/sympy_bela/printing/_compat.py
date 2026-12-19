"""Helpers shared by bela modules: SymPy's ``sift`` and its deprecation
warning (shown at the first caller outside bela)."""

from __future__ import annotations

import warnings


def sift(seq, keyfunc, binary=False):
    """Split ``seq`` by ``keyfunc``, as SymPy's ``sift``."""
    if not binary:
        m = {}
        for i in seq:
            m.setdefault(keyfunc(i), []).append(i)
        return _DefaultList(m)
    sift_t, sift_f = [], []
    for i in seq:
        k = keyfunc(i)
        if k is True:
            sift_t.append(i)
        elif k is False:
            sift_f.append(i)
        else:
            raise ValueError("keyfunc gave non-binary output")
    return sift_t, sift_f


class _DefaultList(dict):
    def __missing__(self, key):
        return []


def sympy_deprecation_warning(
    message,
    *,
    deprecated_since_version=None,
    active_deprecations_target=None,
    stacklevel=3,
):
    """SymPy's deprecation warning, shown at the first caller outside
    bela (the vendored printers' stack levels count SymPy's frames)."""
    import os
    import sys

    if deprecated_since_version is None or active_deprecations_target is None:
        warnings.warn(message, DeprecationWarning, stacklevel=stacklevel)
        return
    from sympy_bela.utilities.exceptions import SymPyDeprecationWarning

    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    level, f = 2, sys._getframe(1)
    while f is not None and os.path.abspath(f.f_code.co_filename).startswith(root):
        level += 1
        f = f.f_back
    w = SymPyDeprecationWarning(
        message,
        deprecated_since_version=deprecated_since_version,
        active_deprecations_target=active_deprecations_target,
    )
    warnings.warn(w, stacklevel=level)
