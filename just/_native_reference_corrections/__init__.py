"""Exact reviewed reference divergences, automatically collected by area.

New entries belong in the owning area's CORRECTIONS dictionary. Duplicate
keys fail closed. Never derive an expectation from a native result.
"""

import importlib
import pkgutil

CORRECTIONS = {}
for _module in sorted(pkgutil.iter_modules(__path__), key=lambda item: item.name):
    if _module.name.startswith("_"):
        continue
    _entries = importlib.import_module(f"{__name__}.{_module.name}").CORRECTIONS
    _duplicates = CORRECTIONS.keys() & _entries.keys()
    if _duplicates:
        raise ValueError(f"duplicate native reference corrections: {_duplicates}")
    CORRECTIONS.update(_entries)


def corrected_reference(op, args, kwargs, observed):
    """A literal reviewed result, after asserting the exact reference defect."""
    correction = CORRECTIONS.get((op, repr(args), repr(kwargs)))
    if correction is None:
        return observed
    expected_reference, expected_native, evidence = correction
    if observed != expected_reference:
        raise AssertionError(
            f"reference correction changed for {op}: {observed!r}; review {evidence}"
        )
    return expected_native
