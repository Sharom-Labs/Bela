"""Musculotendon characteristic curves (``sympy.physics.biomechanics.curve``):
``Function`` class shells; ``doit``, the derivatives, the default constants
and the printing are native Rust."""

from dataclasses import dataclass

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.function import Function

# Live source globals read by the shared evaluation kernels.
from sympy_bela.sympy import UnevaluatedExpr, exp, log, sinh, sqrt  # noqa: F401

__all__ = [
    "CharacteristicCurveCollection",
    "CharacteristicCurveFunction",
    "FiberForceLengthActiveDeGroote2016",
    "FiberForceLengthPassiveDeGroote2016",
    "FiberForceLengthPassiveInverseDeGroote2016",
    "FiberForceVelocityDeGroote2016",
    "FiberForceVelocityInverseDeGroote2016",
    "TendonForceLengthDeGroote2016",
    "TendonForceLengthInverseDeGroote2016",
]


class CharacteristicCurveFunction(Function):
    """Base class for all musculotendon characteristic curve functions."""

    @classmethod
    def eval(cls):
        """Signature for FunctionClass arity inference; replaced below."""

    def _print_code(self, printer):
        """Print code for the function defining the curve using a printer:
        the code of ``self.doit(deep=False, evaluate=False)``, parenthesized
        as an atom."""
        return _r._biomechanics_curve("code", self, printer)

    _ccode = _print_code
    _cupycode = _print_code
    _cxxcode = _print_code
    _fcode = _print_code
    _jaxcode = _print_code
    _lambdacode = _print_code
    _mpmathcode = _print_code
    _octave = _print_code
    _pythoncode = _print_code
    _numpycode = _print_code
    _scipycode = _print_code


# The methods each concrete curve defines (their formulas differ, in Rust).


def _eval_evalf(self, prec):
    """Evaluate the expression numerically using ``evalf``."""
    return self.doit(deep=False, evaluate=False)._eval_evalf(prec)


def _latex(self, printer):
    """Print a LaTeX representation of the function defining the curve."""
    return _r._biomechanics_curve("latex", self, printer)


class TendonForceLengthDeGroote2016(CharacteristicCurveFunction):
    """Tendon force-length curve based on De Groote et al., 2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class TendonForceLengthInverseDeGroote2016(CharacteristicCurveFunction):
    """Inverse tendon force-length curve based on De Groote et al., 2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class FiberForceLengthPassiveDeGroote2016(CharacteristicCurveFunction):
    """Passive muscle fiber force-length curve based on De Groote et al.,
    2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class FiberForceLengthPassiveInverseDeGroote2016(CharacteristicCurveFunction):
    """Inverse passive muscle fiber force-length curve based on De Groote et
    al., 2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class FiberForceLengthActiveDeGroote2016(CharacteristicCurveFunction):
    """Active muscle fiber force-length curve based on De Groote et al.,
    2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class FiberForceVelocityDeGroote2016(CharacteristicCurveFunction):
    """Muscle fiber force-velocity curve based on De Groote et al., 2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


class FiberForceVelocityInverseDeGroote2016(CharacteristicCurveFunction):
    """Inverse muscle fiber force-velocity curve based on De Groote et al.,
    2016."""

    _eval_evalf = _eval_evalf
    _latex = _latex


@dataclass(frozen=True)
class CharacteristicCurveCollection:
    """Simple data container to group together related characteristic
    curves."""

    tendon_force_length: CharacteristicCurveFunction
    tendon_force_length_inverse: CharacteristicCurveFunction
    fiber_force_length_passive: CharacteristicCurveFunction
    fiber_force_length_passive_inverse: CharacteristicCurveFunction
    fiber_force_length_active: CharacteristicCurveFunction
    fiber_force_velocity: CharacteristicCurveFunction
    fiber_force_velocity_inverse: CharacteristicCurveFunction

    def __iter__(self):
        """Iterator support for ``CharacteristicCurveCollection``."""
        yield self.tendon_force_length
        yield self.tendon_force_length_inverse
        yield self.fiber_force_length_passive
        yield self.fiber_force_length_passive_inverse
        yield self.fiber_force_length_active
        yield self.fiber_force_velocity
        yield self.fiber_force_velocity_inverse


for _curve in (
    TendonForceLengthDeGroote2016,
    TendonForceLengthInverseDeGroote2016,
    FiberForceLengthPassiveDeGroote2016,
    FiberForceLengthPassiveInverseDeGroote2016,
    FiberForceLengthActiveDeGroote2016,
    FiberForceVelocityDeGroote2016,
    FiberForceVelocityInverseDeGroote2016,
):
    _r._native_install(_curve, _curve.__name__)
del _curve


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(
    FiberForceLengthActiveDeGroote2016, "FiberForceLengthActiveDeGroote2016"
)
_r._native_install(
    FiberForceLengthPassiveDeGroote2016, "FiberForceLengthPassiveDeGroote2016"
)
_r._native_install(
    FiberForceLengthPassiveInverseDeGroote2016,
    "FiberForceLengthPassiveInverseDeGroote2016",
)
_r._native_install(FiberForceVelocityDeGroote2016, "FiberForceVelocityDeGroote2016")
_r._native_install(
    FiberForceVelocityInverseDeGroote2016, "FiberForceVelocityInverseDeGroote2016"
)
_r._native_install(TendonForceLengthDeGroote2016, "TendonForceLengthDeGroote2016")
_r._native_install(
    TendonForceLengthInverseDeGroote2016, "TendonForceLengthInverseDeGroote2016"
)


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(CharacteristicCurveFunction, "CharacteristicCurveFunction")
