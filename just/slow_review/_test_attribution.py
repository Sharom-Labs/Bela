"""Attribute known numeric boundaries in upstream tests, not inside the CAS.

The remaining time is an estimate: Python test bookkeeping is not removed,
and an interval peak cannot be split into symbolic and numeric allocations.
"""

from __future__ import annotations

import sys
from functools import wraps
from threading import get_ident
from types import FunctionType

from just.realworld._cas import FIELDS, Attribution

COUNTER_SCHEMA = "test-numeric-attribution-1"
MPMATH = (
    "quad",
    "quadts",
    "quadgl",
    "quadosc",
    "quadsubdiv",
    "findroot",
    "odefun",
    "nsum",
)
NUMERIC_BACKENDS = frozenset({"math", "cmath", "mpmath", "numpy", "scipy", "numexpr"})


class TestAttribution(Attribution):
    """Keep lambdify construction timed, but exclude numeric evaluation."""

    def __init__(self, read, module, **kwargs):
        super().__init__(read, **kwargs)
        self.module = module
        self.patches = []

    def _mpmath_entry(self, original):
        timed = self.boundary(original)
        caller = vars(self.module)

        @wraps(original)
        def invoke(*args, **kwargs):
            # Evalf and solvers can use the same mpmath functions internally.
            fn = timed if sys._getframe(1).f_globals is caller else original
            return fn(*args, **kwargs)

        return invoke

    def _lambdify(self, original):
        @wraps(original)
        def generate(*args, **kwargs):
            result = original(*args, **kwargs)
            modules = kwargs.get("modules", args[2] if len(args) > 2 else None)
            names = modules if isinstance(modules, (list, tuple)) else (modules,)
            if (
                names
                and all(
                    isinstance(name, str) and name in NUMERIC_BACKENDS for name in names
                )
                and isinstance(result, FunctionType)
                and result.__code__.co_filename.startswith("<lambdifygenerated-")
            ):
                # Skip symbolic-method discovery on every numeric-grid sample.
                @wraps(result)
                def numeric(*args, **kwargs):
                    if (
                        self.external_call
                        or self.importing
                        or get_ident() != self.thread
                    ):
                        return result(*args, **kwargs)
                    start = self.stamp()
                    self.external_call = True
                    try:
                        return result(*args, **kwargs)
                    finally:
                        self.external_call = False
                        self.charge(start, 1)

                return numeric
            return result

        return generate

    def __enter__(self):
        # Install only on test-side aliases and public numeric entry points;
        # do not instrument the internal mpmath operations used by evalf.
        mpmath = sys.modules.get("mpmath")
        names = [(mpmath, name, self._mpmath_entry) for name in MPMATH]
        names += [
            (sys.modules.get(owner), "lambdify", self._lambdify)
            for owner in ("sympy", "sympy.utilities", "sympy.utilities.lambdify")
        ]
        replacements = {}
        for owner, name, factory in names:
            if owner is not None and callable(original := vars(owner).get(name)):
                replacement = replacements.get(id(original))
                if replacement is None:
                    replacement = replacements[id(original)] = factory(original)
                setattr(owner, name, replacement)
                self.patches.append((owner, name, original))
        for name, original in list(vars(self.module).items()):
            if replacement := replacements.get(id(original)):
                setattr(self.module, name, replacement)
                self.patches.append((self.module, name, original))
        self.start_cell()
        return super().__enter__()

    def __exit__(self, *exc):
        try:
            super().__exit__(*exc)
        finally:
            for owner, name, original in reversed(self.patches):
                setattr(owner, name, original)
            self.patches.clear()

    def measurements(self, body):
        cas = self.finish_cell(body)
        mixed = any(self.excluded)
        return {
            **body,
            **cas,
            **{f"body_{key}": body[key] for key in FIELDS},
            **{
                f"excluded_{key}": None if body[key] is None else body[key] - cas[key]
                for key in FIELDS
            },
            "ipc": cas["instructions"] / cas["cycles"] if cas["cycles"] else None,
            "body_window_peak_growth_bytes": body["window_peak_growth_bytes"],
            "window_peak_growth_bytes": None
            if mixed
            else body["window_peak_growth_bytes"],
            "window_peak_footprint_bytes": None
            if mixed
            else body["window_peak_footprint_bytes"],
        }
