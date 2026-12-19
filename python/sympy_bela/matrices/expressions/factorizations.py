"""The factors of matrix factorizations as matrix expressions
(``sympy.matrices.expressions.factorizations``): ``LofLU(A)``,
``QofQR(A)``, ... with the shape of ``A``; the assumptions they carry are
answered in Rust."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.assumptions import Q
from sympy_bela.core.sympify import _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = [
    "EigenValues",
    "EigenVectors",
    "Factorization",
    "LofCholesky",
    "LofLU",
    "QofQR",
    "RofQR",
    "SofSVD",
    "UofCholesky",
    "UofLU",
    "UofSVD",
    "VofSVD",
    "eig",
    "lu",
    "qr",
    "svd",
]


class Factorization(MatrixExpr):
    """A factor of a factorization of ``arg``."""

    __slots__ = ()
    predicates = ()

    def __new__(cls, *args, **kwargs):
        return _r._mat_new(cls.__name__, [_sympify(a) for a in args], **kwargs)

    @property
    def arg(self):
        return self.args[0]


class LofLU(Factorization):
    __slots__ = ()
    predicates = (Q.lower_triangular,)


class UofLU(Factorization):
    __slots__ = ()
    predicates = (Q.upper_triangular,)


class LofCholesky(LofLU):
    __slots__ = ()


class UofCholesky(UofLU):
    __slots__ = ()


class QofQR(Factorization):
    __slots__ = ()
    predicates = (Q.orthogonal,)


class RofQR(Factorization):
    __slots__ = ()
    predicates = (Q.upper_triangular,)


class EigenVectors(Factorization):
    __slots__ = ()
    predicates = (Q.orthogonal,)


class EigenValues(Factorization):
    __slots__ = ()
    predicates = (Q.diagonal,)


class UofSVD(Factorization):
    __slots__ = ()
    predicates = (Q.orthogonal,)


class SofSVD(Factorization):
    __slots__ = ()
    predicates = (Q.diagonal,)


class VofSVD(Factorization):
    __slots__ = ()
    predicates = (Q.orthogonal,)


_r._register_more(
    {
        c.__name__: c
        for c in (
            Factorization,
            LofLU,
            UofLU,
            LofCholesky,
            UofCholesky,
            QofQR,
            RofQR,
            EigenVectors,
            EigenValues,
            UofSVD,
            SofSVD,
            VofSVD,
        )
    }
)

lu = _r._native_function("lu", sys.modules[__name__])
qr = _r._native_function("qr", sys.modules[__name__])
eig = _r._native_function("eig", sys.modules[__name__])
svd = _r._native_function("svd", sys.modules[__name__])
