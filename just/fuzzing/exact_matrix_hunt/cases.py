"""Small exact matrices; generation never uses an engine under test."""

from dataclasses import dataclass
from importlib import import_module
from random import Random

import sympy as S


@dataclass
class Case:
    op: str
    entries: list
    rhs: list | None = None
    variant: str = ""
    family: str = ""

    def produce(self, m):
        def matrix(rows):
            cls = m.SparseMatrix if self.variant == "symmetric-sparse" else m.Matrix
            return cls([[m.sympify(x) for x in row] for row in rows])

        a = matrix(self.entries)
        op = self.op
        if op in ("smith", "hermite"):
            nf = import_module(m.__name__ + ".matrices.normalforms")
            if op == "smith":
                return nf.smith_normal_form(a, domain=m.ZZ), nf.smith_normal_decomp(
                    a, domain=m.ZZ
                )
            return (
                nf.hermite_normal_form(a)
                if not self.variant
                else nf.hermite_normal_form(a, D=int(self.variant), check_rank=True)
            )
        if op == "solve":
            return a.solve(matrix(self.rhs), method=self.variant or "GJ")
        if op == "gauss_jordan_solve":
            return a.gauss_jordan_solve(matrix(self.rhs), freevar=True)
        if op == "charpoly":
            return a.charpoly("_T").all_coeffs()
        if self.variant.startswith("symmetric"):
            return getattr(a, op)(hermitian=False)
        if self.variant:
            return getattr(a, op)(self.variant)
        return getattr(a, op)()


def case(op, a, *, rhs=None, variant="", family=""):
    def rows(m):
        return [[str(m[i, j]) for j in range(m.cols)] for i in range(m.rows)]

    return Case(op, rows(a), None if rhs is None else rows(rhs), variant, family)


def controls():
    matrices = [
        ([[0, 0], [0, 1]], "symmetric"),
        ([[1, 1, 1], [1, 1, 1], [1, 1, 4]], "symmetric"),
        ([[1, 1, 1], [1, 1, 1], [1, 1, 4]], "symmetric-sparse"),
        ([[0, 1], [1, 0]], "symmetric"),
        ([[0, 1], [1, 0]], "symmetric-sparse"),
    ]
    for rows, variant in matrices:
        for op in ("cholesky", "LDLdecomposition"):
            yield case(op, S.Matrix(rows), variant=variant, family="zero-pivot")


def generate(seed, repeats):
    r = Random(seed)

    def random_matrix(m, n):
        return S.Matrix(m, n, [r.randint(-4, 4) for _ in range(m * n)])

    for i in range(repeats):
        n = 2 + i % 3
        domain = ["ZZ", "QQ", "algebraic", "symbolic"][i % 4]
        x = S.Symbol("x")
        t = [S.Integer(1), S.Rational(2, 3), S.sqrt(2), x][i % 4]
        p = S.eye(n)
        for j in range(2 * n):
            a, b = r.sample(range(n), 2)
            p[a, :] += r.choice([-2, -1, 1, 2]) * p[b, :]
        ev = [t + j for j in range(n)]
        if n >= 2 and i % 3 != 0:
            ev[1] = ev[0]
        j = S.diag(*ev)
        defective = ev[0] == ev[1] and i % 2 == 0
        if defective:
            j[0, 1] = 1
        a = (p * j * p.inv()).applyfunc(S.expand)
        for op in (
            "det",
            "inv",
            "adjugate",
            "charpoly",
            "eigenvals",
            "eigenvects",
            "jordan_form",
            "diagonalize",
            "LUdecomposition",
        ):
            variants = (
                ("bareiss", "berkowitz", "domain-ge", "bird", "laplace", "lu")
                if op == "det"
                else ("GE", "LU", "ADJ", "DM")
                if op == "inv"
                else ("",)
            )
            for variant in variants:
                yield case(op, a, variant=variant, family=domain)
        b = random_matrix(n, 2)
        for method in ("GJ", "LU", "ADJ", "CRAMER"):
            yield case("solve", a, rhs=b, variant=method, family=domain)
        l = S.eye(n)
        for k in range(1, n):
            l[k, k - 1] = t + r.randint(0, 3)
        gram = l * S.diag(*(S.Integer(k + 1) ** 2 for k in range(n))) * l.T
        # The symbolic probe uses a real coefficient (x**2 is not assumed real).
        if domain == "symbolic":
            # Assumptions are not serialized by str; keep the complex-safe
            # symbolic Hermitian case by using conjugate(transpose) instead.
            gram = l * S.diag(*(S.Integer(k + 1) ** 2 for k in range(n))) * l.H
        for op in ("cholesky", "LDLdecomposition"):
            yield case(op, gram.applyfunc(S.expand), family=domain)
        # Include zero/skipped pivots, redundant rows, and free coordinates.
        c = random_matrix(n - 1, n + 1)
        c[:, i % (n + 1)] = S.zeros(n - 1, 1)
        c[0, 0] *= t
        c = c.col_join(2 * c[:1, :])
        for op in ("rref", "rank", "nullspace", "columnspace", "LUdecomposition"):
            yield case(op, c, family=domain + "/rectangular")
        b = c * random_matrix(n + 1, 2)
        yield case("gauss_jordan_solve", c, rhs=b, family=domain + "/parametric")
        b[-1, 0] += 1
        yield case("gauss_jordan_solve", c, rhs=b, family=domain + "/inconsistent")
        z = random_matrix(n, n + 1 if i % 2 else n)
        if i % 3 == 0:
            z[-1, :] = 2 * z[0, :]
        yield case("smith", z, family="ZZ")
        yield case("hermite", z, family="ZZ")
        z = random_matrix(n, n) + 7 * S.eye(n)
        yield case(
            "hermite",
            z,
            variant=str(abs(z.det())) if z.det() else "",
            family="ZZ/modular",
        )
