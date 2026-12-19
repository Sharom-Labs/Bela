"""Hilbert spaces for quantum mechanics: class shells over the Rust core."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.basic import Basic
from sympy_bela.physics.quantum.qexpr import QuantumError, _Registered

__all__ = [
    "L2",
    "ComplexSpace",
    "DirectSumHilbertSpace",
    "FockSpace",
    "HilbertSpace",
    "HilbertSpaceError",
    "TensorPowerHilbertSpace",
    "TensorProductHilbertSpace",
]


class HilbertSpaceError(QuantumError):
    pass


class HilbertSpace(_Registered, Basic):
    """An abstract Hilbert space for quantum mechanics."""

    _q_role = "HilbertSpace"

    def __new__(cls):
        return _qn.q_new(cls, ())

    @property
    def dimension(self):
        return _qn.q_attr(self, "dimension")

    def __add__(self, other):
        return _qn.q_call("hilbert_add", self, other)

    def __radd__(self, other):
        return _qn.q_call("hilbert_add", other, self)

    def __mul__(self, other):
        return _qn.q_call("hilbert_mul", self, other)

    def __rmul__(self, other):
        return _qn.q_call("hilbert_mul", other, self)

    def __pow__(self, other, mod=None):
        if mod is not None:
            raise ValueError(
                "The third argument to __pow__ is not supported             for Hilbert spaces."
            )
        return _qn.q_call("hilbert_pow", self, other)

    def __contains__(self, other):
        return other.hilbert_space.__class__ == self.__class__


_r._q_register(HilbertSpace)


class ComplexSpace(HilbertSpace):
    """Finite dimensional Hilbert space of complex vectors."""

    _q_role = "ComplexSpace"

    def __new__(cls, dimension):
        return _qn.q_new(cls, (dimension,))


class L2(HilbertSpace):
    """The Hilbert space of square integrable functions on an interval."""

    _q_role = "L2"

    def __new__(cls, interval):
        return _qn.q_new(cls, (interval,))

    @property
    def interval(self):
        return self.args[0]


class FockSpace(HilbertSpace):
    """The Hilbert space for second quantization."""

    _q_role = "FockSpace"


class TensorProductHilbertSpace(HilbertSpace):
    """A tensor product of Hilbert spaces."""

    _q_role = "TensorProductHilbertSpace"

    def __new__(cls, *args):
        return _qn.q_new(cls, args)

    @property
    def spaces(self):
        return self.args


class DirectSumHilbertSpace(HilbertSpace):
    """A direct sum of Hilbert spaces."""

    _q_role = "DirectSumHilbertSpace"

    def __new__(cls, *args):
        return _qn.q_new(cls, args)

    @property
    def spaces(self):
        return self.args


class TensorPowerHilbertSpace(HilbertSpace):
    """An exponentiated Hilbert space."""

    _q_role = "TensorPowerHilbertSpace"

    def __new__(cls, *args):
        return _qn.q_new(cls, args)

    @property
    def base(self):
        return self.args[0]

    @property
    def exp(self):
        return self.args[1]


# Class eval shapes share the constructor kernels, without constructing on
# the Python side or replacing the faster public constructors.
_r._native_install(ComplexSpace, "ComplexSpace")
_r._native_install(DirectSumHilbertSpace, "DirectSumHilbertSpace")
_r._native_install(TensorProductHilbertSpace, "TensorProductHilbertSpace")
_r._native_install(TensorPowerHilbertSpace, "TensorPowerHilbertSpace")
