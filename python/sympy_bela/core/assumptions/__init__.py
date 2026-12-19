"""SymPy's ``sympy.core.assumptions``: the old-style assumption helpers
over the ``is_<fact>`` attributes (Rust, ``sympy_bela._sympy_bela.core.assumptions``).
The facts themselves are deduced by the engine."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.assumptions as _a
from sympy_bela._sympy_bela.core.assumptions import (  # noqa: F401
    assumptions,
    common_assumptions,
)
from sympy_bela._sympy_bela.core.facts import (  # noqa: F401
    _generate_assumption_rules,
    _load_pre_generated_assumption_rules,
)
from sympy_bela.core.facts import (  # noqa: F401
    FactKB,
    FactRules,
    InconsistentAssumptions,
    StdFactKB,
)

_assume_rules = _load_pre_generated_assumption_rules()

_assume_defined = _a._assume_defined()


class ManagedProperties(type):
    """The metaclass SymPy's ``Basic`` once had, kept (deprecated) for
    metaclasses of ``Basic`` subclasses."""

    def __init__(cls, *args, **kwargs):
        _a._managed_properties_deprecation()


for _name in ("as_property", "failing_assumptions", "check_assumptions"):
    globals()[_name] = _r._native_function(_name, sys.modules[__name__])
del _name
