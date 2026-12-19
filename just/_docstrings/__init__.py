"""Documentation-only native API additions, collected by SymPy package.

Add entries to the corresponding area module; new area modules are discovered
without changing this loader. These tables do not enlarge API coverage.
"""

from importlib import import_module
from pkgutil import iter_modules

# Shared native functions also served under their defining module even
# when SymPy's __all__ does not advertise them. This extends documentation
# only, not the public-operation coverage inventory.
DOC_EXTRAS = {}
# Native-only codec entry points may share a documented source constructor.
DOC_ALIASES = {}
# Public operations return these classes even though their defining module's
# __all__ omits them. Their *own* docs must not be replaced by ancestor docs.
RETURNED_CLASSES = {}
# Additional private/inherited descriptors now exposed by the shared table.
# Documentation only: this does not enlarge the coverage denominator.
INHERITED_MEMBERS = {}
# Private (or unexported) functions and methods the shared table installs at
# their SymPy home: dotted paths resolve class members; documentation only,
# like INHERITED_MEMBERS.
PRIVATE_FUNCTIONS = {}
# Native functions emitted by binding macros need an identifier-to-docstring
# dispatch macro: Rust cannot concatenate the SymPy path and `$name`.
NATIVE_MACRO_MODULES = set()

for _info in sorted(iter_modules(__path__), key=lambda info: info.name):
    _area = import_module(f"{__name__}.{_info.name}")
    for _name in (
        "DOC_EXTRAS",
        "DOC_ALIASES",
        "RETURNED_CLASSES",
        "INHERITED_MEMBERS",
        "PRIVATE_FUNCTIONS",
    ):
        globals()[_name].update(getattr(_area, _name, {}))
    NATIVE_MACRO_MODULES.update(getattr(_area, "NATIVE_MACRO_MODULES", set()))
