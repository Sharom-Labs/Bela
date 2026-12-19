"""Per-area special-case function and module dispatch homes."""

from importlib import import_module
from pkgutil import iter_modules

HOMES = {}
MODULE_OPS = {}

for _info in sorted(iter_modules(__path__), key=lambda info: info.name):
    _area = import_module(f"{__name__}.{_info.name}")
    HOMES.update(_area.HOMES)
    MODULE_OPS.update(_area.MODULE_OPS)
