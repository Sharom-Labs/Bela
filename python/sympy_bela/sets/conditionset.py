"""SymPy's ``sympy.sets.conditionset``: ``ConditionSet``, a shell over
``bela_sets`` (``condition.rs``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

_sv1_set_expr = _r._native_function("slim_sv1_set_expr")
from sympy_bela.core import S, Tuple
from sympy_bela.core.sympify import _sympify
from sympy_bela.sets import FiniteSet, Set

__all__ = ["ConditionSet"]


class ConditionSet(Set):
    """``ConditionSet(sym, condition, base_set=S.UniversalSet)``: the
    elements of ``base_set`` for which ``condition`` holds."""

    __slots__ = ()

    def __new__(cls, sym, condition, base_set=None):
        if base_set is None:
            base_set = S.UniversalSet
        sym, condition, base_set = (
            _sympify(sym),
            _sympify(condition),
            _sympify(base_set),
        )
        if isinstance(condition, FiniteSet):
            from sympy_bela.utilities.exceptions import sympy_deprecation_warning

            new = _sv1_set_expr("condition_of_set", condition)
            sympy_deprecation_warning(
                f"""
Using a set for the condition in ConditionSet is deprecated. Use a boolean
instead.
In this case, replace
    {condition}
with
    {new}
""",
                deprecated_since_version="1.5",
                active_deprecations_target="deprecated-conditionset-set",
            )
            condition = new
        return _r._set_new("ConditionSet", [sym, condition, base_set])

    sym = property(lambda self: self.args[0])
    condition = property(lambda self: self.args[1])
    base_set = property(lambda self: self.args[2])

    # SageMath assigns its own set to this attribute when it converts one. A
    # set of the engine has no room for it, so it is not kept: a conversion
    # back is not implemented, neither here nor in SymPy.
    @property
    def _sage_object(self):
        raise AttributeError("a set does not keep the object of SageMath")

    @_sage_object.setter
    def _sage_object(self, value):
        pass

    @property
    def bound_symbols(self):
        def flat(s):
            return [v for a in s for v in flat(a)] if isinstance(s, Tuple) else [s]

        return flat(self.sym)


_r._register_more({"ConditionSet": ConditionSet})
_r._native_install(ConditionSet, "ConditionSet")


from sympy_bela.core.symbol import Dummy as _Dummy

adummy = _Dummy("conditionset")
