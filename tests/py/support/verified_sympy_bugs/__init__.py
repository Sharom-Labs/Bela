"""Verified SymPy bug corrections, collected automatically from owning areas.

Existing named tables remain available. New exact corrections can use an
area's CORRECTIONS table; all digest guards and lookup APIs remain unchanged.
"""

import importlib
import pkgutil

CORRECTIONS = {}
for _module in sorted(pkgutil.iter_modules(__path__), key=lambda item: item.name):
    if _module.name.startswith("_"):
        continue
    _data = importlib.import_module(f"{__name__}.{_module.name}")
    for _name, _entries in vars(_data).items():
        if not _name.isupper() or not isinstance(_entries, dict):
            continue
        _table = globals().setdefault(_name, {})
        _duplicates = _table.keys() & _entries.keys()
        if _duplicates:
            raise ValueError(
                f"duplicate verified corrections in {_name}: {_duplicates}"
            )
        _table.update(_entries)

from ._api import (  # noqa: F401
    _digest,
    _kept_piece,
    corrected,
    corrected_srepr,
    corrected_weyl_matrix,
    replaced,
)
from .liealgebras import corrected_g2_element_order  # noqa: F401
