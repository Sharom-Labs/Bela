"""``sympy.logic.algorithms.lra_theory``: the linear real arithmetic theory
solver used by dpll2 (``use_lra_theory=True``) and ``lra_satask``.

The preprocessing and the simplex solver are in Rust
(``bela_logic::lra``); ``LRASolver`` here wraps them with SymPy's
attributes (``A``, ``slack``, ``nonslack``, ``enc_to_boundary``, ...).
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.relational import Eq  # noqa: F401 - live native kernel global

__all__ = [
    "HANDLE_NEGATION",
    "Boundary",
    "LRARational",
    "LRASolver",
    "LRAVariable",
    "UnhandledInput",
]

# if true ~Q.gt(x, y) implies Q.le(x, y)
HANDLE_NEGATION = True


class UnhandledInput(Exception):
    """Raised for input the LRA solver can't handle."""


def __getattr__(name):
    if name == "ALLOWED_PRED":
        from sympy_bela.assumptions import Q

        return {Q.eq, Q.gt, Q.lt, Q.le, Q.ge}
    raise AttributeError(name)


def _rat(pq):
    from sympy_bela.core import Rational

    if isinstance(pq, float):
        return pq
    return Rational(*pq)


class LRARational:
    """``rational + delta*eps`` for an infinitesimal ``eps``, compared
    lexicographically."""

    def __init__(self, rational, delta):
        self.value = (rational, delta)

    def __lt__(self, other):
        return self.value < other.value

    def __le__(self, other):
        return self.value <= other.value

    def __eq__(self, other):
        return self.value == other.value

    def __add__(self, other):
        return LRARational(
            self.value[0] + other.value[0], self.value[1] + other.value[1]
        )

    def __sub__(self, other):
        return LRARational(
            self.value[0] - other.value[0], self.value[1] - other.value[1]
        )

    def __mul__(self, other):
        return LRARational(self.value[0] * other, self.value[1] * other)

    def __getitem__(self, index):
        return self.value[index]

    def __repr__(self):
        return repr(self.value)


class LRAVariable:
    """A variable of the tableau (a term or a slack variable)."""

    def __init__(self, var, core=None):
        self.var = var
        self.col_idx = None
        self._core = core

    def _state(self):
        lo, up, asg, flags = self._core.state(self.col_idx)
        mk = lambda v: LRARational(_rat(v[0]), _rat(v[1]))
        return mk(lo), mk(up), mk(asg), flags

    @property
    def lower(self):
        return self._state()[0]

    @property
    def upper(self):
        return self._state()[1]

    @property
    def assign(self):
        return self._state()[2]

    @property
    def lower_from_eq(self):
        return self._state()[3][0]

    @property
    def lower_from_neg(self):
        return self._state()[3][1]

    @property
    def upper_from_eq(self):
        return self._state()[3][2]

    @property
    def upper_from_neg(self):
        return self._state()[3][3]

    def __repr__(self):
        return repr(self.var)

    def __eq__(self, other):
        return isinstance(other, LRAVariable) and other.var == self.var

    def __hash__(self):
        return hash(self.var)


class Boundary:
    """An upper/lower bound or an equality between a variable and a constant."""


class LRASolver:
    """The LRA theory solver of "A Fast Linear-Arithmetic Solver for
    DPLL(T)", over the predicates of an encoded CNF."""

    def __init__(self, core, testing_mode=False):
        from sympy_bela.core import Dummy
        from sympy_bela.matrices import Matrix

        self._core = core
        self.run_checks = testing_mode
        self.nonslack = list(core.nonslack())
        self.slack = [Dummy(n[1:]) for n in core.slack_names()]
        self.s_subs = dict(zip(core.slack_sums(), self.slack, strict=True))
        self._vars = [LRAVariable(v, core) for v in self.nonslack + self.slack]
        for i, v in enumerate(self._vars):
            v.col_idx = i
        self.all_var = list(self._vars)
        self.slack_set = set(self._vars[len(self.nonslack) :])
        rows = core.matrix()
        self.A = Matrix(len(rows), len(self._vars), [_rat(x) for r in rows for x in r])
        self.enc_to_boundary = {
            enc: Boundary(self._vars[col], _rat(bound), upper, equality, strict)
            for enc, col, bound, upper, equality, strict in core.boundaries()
        }
        self.boundary_to_enc = {b: e for e, b in self.enc_to_boundary.items()}
        self.result = None

    @staticmethod
    def from_encoded_cnf(encoded_cnf, testing_mode=False):
        """The solver for the predicates of ``encoded_cnf`` and the unit
        conflict clauses of the predicates that are always true or false."""
        from sympy_bela.core import sympify

        items = list(encoded_cnf.encoding.items())
        if testing_mode:
            # sort to reduce nondeterminism
            items = sorted(items, key=str)
        core, conflicts, unhandled = _r._lra_from_encoded(
            [(sympify(p), e) for p, e in items]
        )
        if unhandled is not None:
            raise UnhandledInput(unhandled)
        return LRASolver(core, testing_mode), conflicts

    def assert_lit(self, enc_constraint):
        """Assert a literal (a bound); a conflict clause on a conflict."""
        res = self._core.assert_lit(enc_constraint)
        if res is not None:
            self.result = res
        return res

    def check(self):
        """``(True, assignment)`` when the asserted bounds are consistent,
        else ``(False, conflict clause)``."""
        sat, val = self._core.check()
        if not sat:
            return False, val
        return True, {self._vars[i]: LRARational(_rat(v), _rat(d)) for i, (v, d) in val}

    @staticmethod
    def _pivot(M, i, j):
        """Pivot the matrix ``M`` about the entry ``(i, j)``."""
        Mij = M[i, j]
        if Mij == 0:
            raise ZeroDivisionError("Tried to pivot about zero-valued entry.")
        rows = [[M[r, c] for c in range(M.cols)] for r in range(M.rows)]
        from sympy_bela.core import sympify

        out = _r._lra_pivot([[sympify(x) for x in row] for row in rows], i, j)
        return M.__class__(out)

    def reset_bounds(self):
        """Forget the asserted bounds."""
        self.result = None
        self._core.reset_bounds()


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(Boundary, "Boundary")
