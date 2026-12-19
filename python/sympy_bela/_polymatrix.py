"""``PolyMatrix`` (``sympy.polys.polymatrix``): a matrix over a polynomial
ring ``K[gens]``, a shell over the native ``PolyMatrixRep``
(``bela_polytools::polymatrix``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify

__all__ = ["MutablePolyDenseMatrix", "MutablePolyMatrix", "PolyMatrix"]


def _poly(rep):
    from sympy_bela.polys import Poly

    return Poly._new(rep)


def _ring_spec(ring):
    """``(K spec, gens)`` of a ring ``K[gens]`` given by name or Domain."""
    from sympy_bela._sympy_bela.polys.domains import _ring_name_spec

    return _ring_name_spec(str(ring))


class MutablePolyDenseMatrix:
    """A matrix of polynomials in ``gens`` over a domain."""

    __slots__ = ("_m",)

    def __new__(cls, *args, ring=None):
        if not args:
            if ring is None:
                raise TypeError(
                    "The ring needs to be specified for an empty PolyMatrix"
                )
            rows, cols, items, gens = 0, 0, [], ()
        elif isinstance(args[0], list):
            elements, gens = args[0], args[1:]
            if not elements:
                rows, cols, items = 0, 0, []
            elif isinstance(elements[0], (list, tuple)):
                rows, cols = len(elements), len(elements[0])
                items = [e for row in elements for e in row]
            else:
                rows, cols = len(elements), 1
                items = elements
        elif [type(a) for a in args[:3]] == [int, int, list]:
            rows, cols, items, gens = args[0], args[1], args[2], args[3:]
        elif [type(a) for a in args[:3]] == [int, int, type(lambda: 0)]:
            rows, cols, func, gens = args[0], args[1], args[2], args[3:]
            items = [func(i, j) for i in range(rows) for j in range(cols)]
        else:
            raise TypeError("Invalid arguments")
        if len(gens) == 1 and isinstance(gens[0], tuple):
            gens = gens[0]
        return cls.from_list(rows, cols, items, gens, ring)

    @classmethod
    def from_list(cls, rows, cols, items, gens, ring):
        items = [i if getattr(i, "is_Poly", False) else sympify(i) for i in items]
        gens = [sympify(g) for g in gens]
        if ring is not None:
            kind, dgens, rgens = _ring_spec(ring)
            reps = [i._rep if getattr(i, "is_Poly", False) else i for i in items]
            return cls._new(
                _r.PolyMatrixRep.with_ring(rows, cols, reps, rgens, kind, dgens)
            )
        if items and all(getattr(i, "is_Poly", False) for i in items):
            return cls._new(
                _r.PolyMatrixRep.from_polys(rows, cols, [i._rep for i in items])
            )
        exprs = [i.as_expr() if getattr(i, "is_Poly", False) else i for i in items]
        return cls._new(_r.PolyMatrixRep.from_exprs(rows, cols, exprs, gens))

    @classmethod
    def _new(cls, m):
        obj = object.__new__(cls)
        obj._m = m
        return obj

    @classmethod
    def from_Matrix(cls, other, *gens, ring=None):
        return cls(*other.shape, list(other), *gens, ring=ring)

    def to_Matrix(self):
        from sympy_bela.matrices import Matrix

        rows, cols = self.shape
        flat = self._m.exprs()
        return Matrix(rows, cols, flat)

    def set_gens(self, gens):
        rows, cols = self.shape
        return type(self)(rows, cols, self._m.exprs(), gens)

    @property
    def ring(self):
        # K[gens], with K itself possibly a polynomial ring (QQ[x][y])
        return self.domain.poly_ring(*self.gens)

    @property
    def domain(self):
        from sympy_bela.polys import _domain_by_name

        return _domain_by_name(self._m.ground_name())

    @property
    def gens(self):
        return tuple(self._m.gens())

    def __repr__(self):
        return self._m.repr()

    @property
    def shape(self):
        return self._m.shape()

    @property
    def rows(self):
        return self.shape[0]

    @property
    def cols(self):
        return self.shape[1]

    def __len__(self):
        return self.rows * self.cols

    def __iter__(self):
        return iter([_poly(p) for p in self._m.flat()])

    def __getitem__(self, key):
        rows, cols = self.shape
        if isinstance(key, slice):
            return [_poly(p) for p in self._m.flat()[key]]
        if isinstance(key, int):
            if key < 0:
                key += rows * cols
            i, j = divmod(key, cols)
            return _poly(self._m.get(i, j))
        i, j = key
        if isinstance(i, int) and isinstance(j, int):
            return _poly(self._m.get(i % rows, j % cols))
        ri = list(range(rows))[i] if isinstance(i, slice) else [i % rows]
        cj = list(range(cols))[j] if isinstance(j, slice) else [j % cols]
        return self._new(self._m.slice(ri, cj))

    def __eq__(self, other):
        if not isinstance(other, MutablePolyDenseMatrix):
            return NotImplemented
        return self._m.same(other._m)

    __hash__ = None

    def __add__(self, other):
        if isinstance(other, MutablePolyDenseMatrix):
            return self._new(self._m.add(other._m))
        return NotImplemented

    def __sub__(self, other):
        if isinstance(other, MutablePolyDenseMatrix):
            return self._new(self._m.sub(other._m))
        return NotImplemented

    def __mul__(self, other):
        if isinstance(other, MutablePolyDenseMatrix):
            return self._new(self._m.mul(other._m))
        if getattr(other, "is_Poly", False):
            return NotImplemented
        return self._new(self._m.scale(sympify(other)))

    def __rmul__(self, other):
        if getattr(other, "is_Poly", False):
            return NotImplemented
        return self._new(self._m.scale(sympify(other)))

    def __truediv__(self, other):
        if getattr(other, "is_Poly", False):
            other = other.as_expr()
        return self._new(self._m.div(sympify(other)))

    def __neg__(self):
        return self._new(self._m.neg())

    def transpose(self):
        return self._new(self._m.transpose())

    def row_join(self, other):
        return self._new(self._m.row_join(other._m))

    def col_join(self, other):
        return self._new(self._m.col_join(other._m))

    def applyfunc(self, func):
        rows, cols = self.shape
        return type(self)(rows, cols, [func(e) for e in self._m.exprs()], self.gens)

    @classmethod
    def eye(cls, n, gens):
        if not isinstance(gens, (tuple, list)):
            gens = (gens,)
        return cls._new(_r.PolyMatrixRep.eye(n, [sympify(g) for g in gens]))

    @classmethod
    def zeros(cls, m, n, gens):
        if not isinstance(gens, (tuple, list)):
            gens = (gens,)
        return cls._new(_r.PolyMatrixRep.zeros(m, n, [sympify(g) for g in gens]))

    def rref(self, simplify="ignore", normalize_last="ignore"):
        m, pivots = self._m.rref()
        return self._new(m), tuple(pivots)

    def nullspace(self):
        return [self._new(v) for v in self._m.nullspace()]

    def rank(self):
        return self._m.rank()


MutablePolyMatrix = PolyMatrix = MutablePolyDenseMatrix
