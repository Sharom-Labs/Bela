"""Gaussian optics: class shells over native Rust formulas."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.expr import Expr
from sympy_bela.matrices.dense import Matrix, MutableDenseMatrix

__all__ = [  # noqa: RUF022 - source order
    "RayTransferMatrix",
    "FreeSpace",
    "FlatRefraction",
    "CurvedRefraction",
    "FlatMirror",
    "CurvedMirror",
    "ThinLens",
    "GeometricRay",
    "BeamParameter",
    "waist2rayleigh",
    "rayleigh2waist",
    "geometric_conj_ab",
    "geometric_conj_af",
    "geometric_conj_bf",
    "gaussian_conj",
    "conjugate_gauss_beams",
]


class RayTransferMatrix(MutableDenseMatrix):
    def __new__(cls, *args):
        return Matrix.__new__(cls, _r._native_function("_slim_ph1_optics_matrix_args", _sys.modules[__name__])("RayTransferMatrix", args))

    def __mul__(self, other):
        if isinstance(other, RayTransferMatrix):
            return RayTransferMatrix(Matrix(self) * Matrix(other))
        if isinstance(other, GeometricRay):
            return GeometricRay(Matrix(self) * Matrix(other))
        if isinstance(other, BeamParameter):
            wavelen, z, z_r = _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("beam_transform", (self, other))
            return BeamParameter(wavelen, z, z_r=z_r)
        return Matrix.__mul__(self, other)

    A = property(lambda self: self[0, 0])
    B = property(lambda self: self[0, 1])
    C = property(lambda self: self[1, 0])
    D = property(lambda self: self[1, 1])


def _element(name, cls, *args):
    return RayTransferMatrix.__new__(cls, *_r._native_function("_slim_ph1_optics", _sys.modules[__name__])(name, args))


class FreeSpace(RayTransferMatrix):
    def __new__(cls, d):
        return _element("FreeSpace", cls, d)


class FlatRefraction(RayTransferMatrix):
    def __new__(cls, n1, n2):
        return _element("FlatRefraction", cls, n1, n2)


class CurvedRefraction(RayTransferMatrix):
    def __new__(cls, R, n1, n2):
        return _element("CurvedRefraction", cls, R, n1, n2)


class FlatMirror(RayTransferMatrix):
    def __new__(cls):
        return _element("FlatMirror", cls)


class CurvedMirror(RayTransferMatrix):
    def __new__(cls, R):
        return _element("CurvedMirror", cls, R)


class ThinLens(RayTransferMatrix):
    def __new__(cls, f):
        return _element("ThinLens", cls, f)


class GeometricRay(MutableDenseMatrix):
    def __new__(cls, *args):
        return Matrix.__new__(cls, _r._native_function("_slim_ph1_optics_matrix_args", _sys.modules[__name__])("GeometricRay", args))

    height = property(lambda self: self[0])
    angle = property(lambda self: self[1])


def _beam_property(name):
    return property(lambda self: _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("beam." + name, (self,)))


class BeamParameter(Expr):
    def __new__(cls, wavelen, z, z_r=None, w=None, n=1):
        return Expr.__new__(cls, *_r._native_function("_slim_ph1_optics", _sys.modules[__name__])("beam", (wavelen, z, z_r, w, n)))

    wavelen = property(lambda self: self.args[0])
    z = property(lambda self: self.args[1])
    z_r = property(lambda self: self.args[2])
    n = property(lambda self: self.args[3])
    q = _beam_property("q")
    radius = _beam_property("radius")
    w = _beam_property("w")
    w_0 = _beam_property("w_0")
    divergence = _beam_property("divergence")
    gouy = _beam_property("gouy")
    waist_approximation_limit = _beam_property("waist_approximation_limit")


import sys as _sys

waist2rayleigh = _r._native_function("waist2rayleigh", _sys.modules[__name__])
rayleigh2waist = _r._native_function("rayleigh2waist", _sys.modules[__name__])
gaussian_conj = _r._native_function("gaussian_conj", _sys.modules[__name__])
conjugate_gauss_beams = _r._native_function(
    "conjugate_gauss_beams", _sys.modules[__name__]
)


geometric_conj_af = _r._native_function("geometric_conj_af", _sys.modules[__name__])
geometric_conj_bf = geometric_conj_af
geometric_conj_ab = _r._native_function("geometric_conj_ab", _sys.modules[__name__])
