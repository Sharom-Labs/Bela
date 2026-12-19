"""SymPy's ``sympy.functions``: the function classes, in the modules of
``combinatorial``, ``elementary`` and ``special`` as SymPy's."""

from sympy_bela.functions import combinatorial, elementary, special
from sympy_bela.functions.combinatorial.factorials import *
from sympy_bela.functions.combinatorial.numbers import *
from sympy_bela.functions.elementary.complexes import *
from sympy_bela.functions.elementary.exponential import *
from sympy_bela.functions.elementary.hyperbolic import *
from sympy_bela.functions.elementary.integers import *
from sympy_bela.functions.elementary.miscellaneous import *
from sympy_bela.functions.elementary.piecewise import *
from sympy_bela.functions.elementary.trigonometric import *
from sympy_bela.functions.special.bessel import *
from sympy_bela.functions.special.beta_functions import *
from sympy_bela.functions.special.bsplines import *
from sympy_bela.functions.special.delta_functions import *
from sympy_bela.functions.special.elliptic_integrals import *
from sympy_bela.functions.special.error_functions import *
from sympy_bela.functions.special.gamma_functions import *
from sympy_bela.functions.special.hyper import appellf1, hyper, meijerg
from sympy_bela.functions.special.mathieu_functions import *
from sympy_bela.functions.special.polynomials import *
from sympy_bela.functions.special.singularity_functions import *
from sympy_bela.functions.special.spherical_harmonics import *
from sympy_bela.functions.special.tensor_functions import *
from sympy_bela.functions.special.zeta_functions import *

__all__: list[str] = []
for _module in (
    combinatorial.factorials,
    combinatorial.numbers,
    elementary.complexes,
    elementary.exponential,
    elementary.hyperbolic,
    elementary.integers,
    elementary.miscellaneous,
    elementary.piecewise,
    elementary.trigonometric,
    special.bessel,
    special.beta_functions,
    special.bsplines,
    special.delta_functions,
    special.elliptic_integrals,
    special.error_functions,
    special.gamma_functions,
    special.mathieu_functions,
    special.polynomials,
    special.singularity_functions,
    special.spherical_harmonics,
    special.tensor_functions,
    special.zeta_functions,
):
    __all__ += _module.__all__
__all__ += ["appellf1", "hyper", "ln", "meijerg"]

#: ``log``, by its other name (SymPy's ``sympy.functions.ln``).
ln = log
# Bound by the star imports above, but not names of sympy.functions (they
# stay in their modules, e.g. ``TrigonometricFunction`` in
# ``sympy_bela.functions.elementary.trigonometric``).
_UNEXPORTED = {
    "CombinatorialFunction",
    "ExpBase",
    "ExprCondPair",
    "HyperbolicFunction",
    "InverseHyperbolicFunction",
    "InverseTrigonometricFunction",
    "MinMaxBase",
    "ReciprocalHyperbolicFunction",
    "ReciprocalTrigonometricFunction",
    "RoundFunction",
    "TrigonometricFunction",
    "nC",
    "nD",
    "nP",
    "nT",
    "stirling",
}
__all__ = [n for n in __all__ if n not in _UNEXPORTED]
for _name in _UNEXPORTED:
    del globals()[_name]
del _module, _name, _UNEXPORTED
