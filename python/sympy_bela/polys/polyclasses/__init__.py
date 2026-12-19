"""Dense polynomial classes (``sympy.polys.polyclasses``): ``DMP`` runs in
Rust (``sympy_bela._sympy_bela.polys.polyclasses``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.polyclasses import *

_r._native_install(DMP, "DMP")
# The backend class keeps only what SymPy's ``DMP_Python`` defines itself;
# every shared method is ``DMP``'s.
for _name in set(vars(DMP)) & set(vars(DMP_Python)):
    if type(vars(DMP)[_name]).__name__ in ("native_method", "classmethod"):
        delattr(DMP_Python, _name)
_r._native_install(DMP_Python, "DMP_Python")
_r._native_install(ANP, "ANP")
del _name


from sympy_bela import _runtime
from sympy_bela.core.sympify import CantSympify
from sympy_bela.polys.densearith import (  # noqa: F401 - live helper bindings
    dmp_add,
    dmp_add_mul,
    dmp_mul,
    dmp_neg,
    dmp_pow,
    dmp_sub,
    dmp_sub_mul,
)
from sympy_bela.polys.densebasic import (  # noqa: F401 - live helper bindings
    dmp_convert,
    dmp_from_dict,
    dmp_ground,
    dmp_negative_p,
    dmp_one,
    dmp_one_p,
    dmp_to_tuple,
    dmp_validate,
    dmp_zero_p,
)
from sympy_bela.polys.euclidtools import dmp_cancel  # noqa: F401 - live helper binding
from sympy_bela.polys.polyutils import PicklableWithSlots


class DMF(PicklableWithSlots, CantSympify):
    """Dense Multivariate Fractions over K."""

    __slots__ = ("num", "den", "lev", "dom")  # noqa: RUF023 - SymPy slot/state order

    @property
    def is_zero(self):
        return _runtime.obj_property(self, "sympy.polys.polyclasses.DMF", "is_zero")

    @property
    def is_one(self):
        return _runtime.obj_property(self, "sympy.polys.polyclasses.DMF", "is_one")


_r._native_install(DMF, "DMF")
