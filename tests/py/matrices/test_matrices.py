"""Dense matrices against SymPy's: the same entries (``srepr``), printed
forms, pivots and errors."""

import ast

import pytest
import sympy
import sympy.matrices
import sympy_bela as _extensions
import sympy_bela._interop
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from sympy_bela.sympy.matrices.exceptions import MatrixError, NonInvertibleMatrixError

A = "Matrix([[1, 2], [3, 4]])"
B = "Matrix([[x, y], [z, x]])"
S3 = "Matrix([[a, b, c], [d, a, b], [c, d, a]])"
R3 = "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 10]])"
Q = "Matrix([[Rational(1, 2), 1], [Rational(2, 3), 3]])"
SYMBOLIC_EXP = "ImmutableMatrix([[0, sin(x) - x*cos(x)], [sin(x) - x*cos(x), 0]]).exp()"

CASES = [
    "Matrix([[1, 2], [3, 4]]).rref(iszerofunc=lambda e: e == 0)",
    "Matrix(5, 5, lambda i, j: (i*j + i + 1) % 5).eigenvals()",
    # construction
    "Matrix([[1, 2], [3, 4]])",
    "Matrix([1, 2, 3])",
    "Matrix([[1, 2, 3]])",
    "Matrix(2, 2, [1, 2, 3, 4])",
    "Matrix(2, 3, lambda i, j: i + j)",
    "Matrix(3, 3, lambda i, j: x**i*y**j)",
    "Matrix()",
    "Matrix([])",
    "Matrix(0, 3, [])",
    "Matrix(3, 0, [])",
    "Matrix([[], []])",
    "Matrix([[1.5, x], [Rational(1, 3), 0.0]])",
    "Matrix([[x + y, x*y], [x**2, sin(x)]])",
    "Matrix([Matrix([1, 2]), Matrix([3, 4])])",
    "Matrix([[Matrix([[1, 2]]), Matrix([[3]])]])",
    "Matrix([[1, 2], [3]])",
    "Matrix(2, 2, [1, 2, 3])",
    "Matrix(-1, 2, [])",
    "Matrix(Matrix([[1, 2]]))",
    "Matrix(ImmutableMatrix([[1, 2]]))",
    "ImmutableMatrix([[1, 2], [3, 4]])",
    "ImmutableMatrix([x, y])",
    "ImmutableMatrix(2, 2, lambda i, j: i*j)",
    "Matrix([[I, 1 + I], [2, pi]])",
    # shape and access
    f"{A}.shape",
    f"{A}.rows",
    f"{A}.cols",
    f"len({A})",
    f"list({A})",
    f"{A}.tolist()",
    "Matrix(0, 2, []).tolist()",
    "Matrix(2, 0, []).tolist()",
    f"{A}[0, 1]",
    f"{A}[-1, -1]",
    f"{A}[3]",
    f"{A}[-1]",
    f"{A}[1:3]",
    f"{A}[0, :]",
    f"{A}[:, 1]",
    f"{A}[:, :]",
    f"{A}[::-1, :]",
    f"{A}[[1, 0], [0]]",
    f"{A}[2, 0]",
    f"{A}[0, 5]",
    f"{A}[4]",
    f"{A}.row(1)",
    f"{A}.col(0)",
    f"{A}.extract([0, 1], [1])",
    f"{A}.row_insert(1, Matrix([[7, 8]]))",
    f"{A}.col_insert(1, Matrix([7, 8]))",
    f"{A}.col_insert(-1, Matrix([7, 8]))",
    f"{A}.row_join(Matrix([5, 6]))",
    f"{A}.col_join(Matrix([[5, 6]]))",
    f"{A}.row_join(Matrix([5, 6, 7]))",
    f"{A}.col_join(Matrix([[5, 6, 7]]))",
    "Matrix(0, 0, []).row_join(Matrix([1, 2]))",
    "Matrix.hstack(Matrix([1, 2]), Matrix([3, 4]), Matrix([5, 6]))",
    "Matrix.vstack(Matrix([[1, 2]]), Matrix([[3, 4]]))",
    f"{A}.copy()",
    f"{A}.reshape(1, 4)",
    f"{A}.reshape(3, 1)",
    f"{A}.diagonal()",
    f"{A}.T",
    f"{A}.transpose()",
    f"{A} == Matrix([[1, 2], [3, 4]])",
    f"{A} == ImmutableMatrix([[1, 2], [3, 4]])",
    f"{A} != Matrix([[1, 2], [3, 5]])",
    f"{A} == 1",
    "Matrix([[0.0]]) == Matrix([[0]])",
    "hash(ImmutableMatrix([[1, 2]])) == hash(ImmutableMatrix([[1, 2]]))",
    f"{A}.is_square",
    "Matrix([[1, 2, 3]]).is_square",
    f"{A}.free_symbols",
    f"{B}.free_symbols",
    "Matrix([[0, 0], [0, 0]]).is_zero_matrix",
    "Matrix([[0, x], [0, 0]]).is_zero_matrix",
    f"{A}.is_zero_matrix",
    "Matrix([[1, 2], [2, 1]]).is_symmetric()",
    f"{A}.is_symmetric()",
    "Matrix([[x, y], [y, x]]).is_symmetric()",
    "Matrix([[1, 0], [0, 4]]).is_diagonal()",
    f"{A}.is_diagonal()",
    "eye(3).is_Identity",
    f"{A}.trace()",
    f"{B}.trace()",
    "Matrix([[1, 2, 3]]).trace()",
    # printing
    f"str({A})",
    f"str({B})",
    "str(Matrix([[1, -33], [x**2, 4]]))",
    "str(Matrix([[1, 2, 3]]))",
    "str(Matrix([1, 2, 3]))",
    "str(Matrix())",
    "str(Matrix(0, 3, []))",
    "str(ImmutableMatrix([[1, 2], [3, 4]]))",
    "repr(Matrix([[x/2, 1.5]]))",
    "sstr(Matrix([[1, 2], [3, 4]]))",
    # constructors
    "eye(3)",
    "eye(2, 3)",
    "zeros(2, 3)",
    "zeros(2)",
    "ones(2, 3)",
    "ones(2)",
    "diag(1, 2, 3)",
    "diag(x, Matrix([[1, 2], [3, 4]]), 5)",
    "diag([1, 2], 3)",
    "diag(Matrix([[1, 2]]), Matrix([3, 4]))",
    "Matrix.diag([1, 2, 3])",
    "Matrix.eye(2)",
    "ImmutableMatrix.zeros(2, 2)",
    "eye(-1)",
    # arithmetic
    f"{A} + {A}",
    f"{A} - {A}",
    f"-{A}",
    f"{A} + ImmutableMatrix([[1, 1], [1, 1]])",
    f"ImmutableMatrix([[1, 1], [1, 1]]) + {A}",
    f"{A} + Matrix([1, 2])",
    f"{A} + 1",
    f"{A} - x",
    f"{A}*{A}",
    f"{A}@{A}",
    f"{A}*Matrix([x, y])",
    f"Matrix([[x, y]])*{A}",
    f"{A}*Matrix([[1, 2, 3]])",
    f"{A}@2",
    f"{A}*2",
    f"2*{A}",
    f"x*{A}",
    f"{A}*x",
    f"{A}/2",
    f"{A}/x",
    f"{A}*Rational(1, 2)",
    f"{A}*0.5",
    f"{A}*0",
    f"{B}*{B}",
    f"{B}*Matrix([[1, x], [y, 0]])",
    f"{S3}*{S3}",
    "Matrix([[x, 1.5], [2, y]])*Matrix([[0.5, x], [y, 2.0]])",
    "Matrix([[0, 1]])*oo",
    "Matrix([[oo, 1]])*Matrix([0, 1])",
    "Matrix([[0, 1]])*Matrix([oo, 1])",
    f"{A}**2",
    f"{A}**3",
    f"{A}**0",
    f"{A}**1",
    f"{A}**-1",
    f"{A}**-2",
    f"{B}**2",
    f"{B}**3",
    f"{B}**-1",
    "Matrix([[x, 1], [0, x]])**4",
    "Matrix([[1, 0], [0, x]])**3",
    "Matrix([[2, 0], [0, x]])**-1",
    "Matrix([[x, 1, 0], [0, x, 1], [1, 0, x]])**2",
    "Matrix([[1, 2, 3]])**2",
    "Matrix([[x]])**3",
    f"{Q}**2",
    f"{A}.multiply_elementwise(Matrix([[x, 0], [2, y]]))",
    "matrix_multiply_elementwise(Matrix([1, 2]), Matrix([3, 4]))",
    f"{A}.multiply_elementwise(Matrix([1, 2]))",
    "abs(Matrix([[-1, x]]))",
    # elementwise operations
    f"{B}.subs(x, 2)",
    f"{B}.subs({{x: 1, y: 2}})",
    f"{B}.xreplace({{x: z}})",
    f"{B}.applyfunc(lambda e: e**2)",
    f"{A}.applyfunc(lambda e: e + 1)",
    "Matrix([[x*(x + 1), 0]]).expand()",
    "Matrix([[(x + y)**2, x]]).expand()",
    "Matrix([[x**2, sin(x)], [exp(x), x*y]]).diff(x)",
    "Matrix([[x**2*y]]).diff(x, y)",
    "Matrix([[pi, sqrt(2)]]).evalf()",
    "Matrix([[pi, sqrt(2)]]).evalf(5)",
    "Matrix([[pi, x]]).n()",
    "Matrix([[x, 1 + I], [2*I, y]]).conjugate()",
    "Matrix([[x, 1 + I], [2*I, y]]).H",
    "Matrix([[x, 1 + I], [2*I, y]]).adjoint()",
    "Matrix([[1, 2]]).conjugate()",
    "Matrix([[x, y, z]]).jacobian([x, y])",
    "Matrix([x**2*y, x*z, sin(y)]).jacobian(Matrix([x, y, z]))",
    "Matrix([[1, 2], [3, 4]]).jacobian([x])",
    # vectors
    "Matrix([1, 2, 3]).dot(Matrix([4, 5, 6]))",
    "Matrix([[1, 2, 3]]).dot([x, y, z])",
    "Matrix([1, I]).dot(Matrix([1, I]), hermitian=True)",
    "Matrix([1, 2]).dot(Matrix([1, 2, 3]))",
    "Matrix([1, 2, 3]).cross(Matrix([4, 5, 6]))",
    "Matrix([[x, y, z]]).cross(Matrix([1, 2, 3]))",
    "Matrix([1, 2]).cross(Matrix([3, 4]))",
    "Matrix([3, 4]).norm()",
    "Matrix([x, y]).norm()",
    "Matrix([[1, 2], [3, 4]]).norm()",
    "Matrix([1, -2, 3]).norm(1)",
    "Matrix([3, 4]).normalized()",
    # determinants
    f"{A}.det()",
    f"{B}.det()",
    f"{S3}.det()",
    f"{R3}.det()",
    "Matrix([[x, 1, 0], [1, x, 1], [0, 1, x]]).det()",
    "Matrix(4, 4, lambda i, j: i + j + 1).det()",
    "Matrix(4, 4, lambda i, j: (i + 1)**j).det()",
    "Matrix(4, 4, lambda i, j: x**(i + j) if i != j else 1).det()",
    "Matrix(4, 4, lambda i, j: Symbol('a%d%d' % (i, j)) if (i + j) % 3 else i + j).det()",
    "Matrix([[x, y, 0, 0], [z, x, 0, 0], [0, 0, x, 1], [0, 0, 1, y]]).det()",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det()",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det(method='berkowitz')",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det(method='lu')",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det(method='bird')",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det(method='laplace')",
    "Matrix([[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 17]]).det(method='lu')",
    "Matrix(5, 5, lambda i, j: (i*j + 1) % 7).det()",
    "Matrix(5, 5, lambda i, j: (i*j + 1) % 7).det(method='berkowitz')",
    "Matrix([[1.5, 2], [3, 4.25]]).det()",
    "Matrix(4, 4, lambda i, j: Rational(1, i + j + 1)).det()",
    "Matrix(4, 4, lambda i, j: 1.0/(i + j + 1)).det()",
    "Matrix([[0, 1, 2, 3], [1, 0, 3, 2], [2, 3, 0, 1], [3, 2, 1, 0]]).det()",
    "Matrix([[x, y], [z, x]]).det(method='berkowitz')",
    "Matrix([[1, 2, 3]]).det()",
    "Matrix().det()",
    "Matrix([[x]]).det()",
    f"{A}.det(method='foo')",
    f"{A}.det(method='bareis')",
    f"{R3}.adjugate()",
    f"{B}.adjugate()",
    f"{S3}.adjugate()",
    f"{R3}.cofactor(0, 1)",
    f"{R3}.minor(1, 1)",
    f"{R3}.minor_submatrix(1, 1)",
    f"{S3}.cofactor_matrix()",
    # inverses
    f"{A}.inv()",
    f"{R3}.inv()",
    f"{B}.inv()",
    f"{S3}.inv()",
    f"{Q}.inv()",
    "Matrix([[x/2, 1], [1, y]]).inv()",
    "Matrix([[x, 1/x], [1, 2]]).inv()",
    "Matrix([[sin(x), 1], [1, 2]]).inv()",
    "Matrix([[I, 1], [1, 2]]).inv()",
    "Matrix([[1, 2], [2, 4]]).inv()",
    "Matrix([[x, x], [x, x]]).inv()",
    "Matrix([[1, 2, 3]]).inv()",
    f"{A}.inv(method='GE')",
    f"{R3}.inv(method='GE')",
    f"{B}.inv(method='GE')",
    f"{A}.inv(method='ADJ')",
    f"{B}.inv(method='ADJ')",
    f"{A}.inv(method='FOO')",
    "Matrix([[sqrt(2), 1], [1, 2]]).inv()",
    "Matrix([[exp(x), x], [1, 2]]).inv()",
    "Matrix(4, 4, lambda i, j: i + j + 1).inv()",
    "Matrix(3, 3, lambda i, j: x**(i*j)).inv()",
    "ImmutableMatrix([[1, 2], [3, 4]]).inv()",
    # row reduction
    f"{A}.rref()",
    f"{R3}.rref()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).rref()",
    "Matrix([[1, 2, 3], [2, 4, 6]]).rref()",
    "Matrix([[x, 1], [2, y]]).rref()",
    "Matrix([[x, 1, 2], [2, y, 3]]).rref()",
    "Matrix([[x, y, 1], [y, x, 2]]).rref()",
    "Matrix([[0, 1, x], [1, 0, y]]).rref()",
    "Matrix([[0, 0], [0, 0]]).rref()",
    "Matrix([[1, 2], [3, 4]]).rref(pivots=False)",
    "Matrix([[x, 1, 2], [2, y, 3]]).rref(normalize_last=False)",
    "ImmutableMatrix([[1, 2], [3, 4]]).rref()",
    "ImmutableMatrix([[x, 2], [3, 4]]).rref()",
    "Matrix([[1.0, 2], [3, 4]]).rref()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).echelon_form()",
    "Matrix([[x, 1], [2, y]]).echelon_form()",
    f"{A}.rank()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).rank()",
    "Matrix([[x, 1], [x, 1]]).rank()",
    "Matrix([[x, y, 1], [y, x, 2]]).rank()",
    "Matrix([[0, 0], [0, 0]]).rank()",
    "Matrix(0, 0, []).rank()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).nullspace()",
    "Matrix([[1, 2, 3], [2, 4, 6]]).nullspace()",
    "Matrix([[x, 1, 2], [2, y, 3]]).nullspace()",
    f"{A}.nullspace()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).columnspace()",
    "Matrix([[x, 1, 2], [2*x, 2, 4]]).columnspace()",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).rowspace()",
    # characteristic polynomials
    f"{A}.charpoly()",
    f"{B}.charpoly()",
    f"{R3}.charpoly()",
    f"{Q}.charpoly()",
    "Matrix([[x, 1], [1, 2]]).charpoly(x)",
    "Matrix([[lambda_, 1], [1, 2]]).charpoly()",
    "Matrix([[1, 2, 3]]).charpoly()",
    "Matrix([[I, 1], [2, 3]]).charpoly()",
    "Matrix(4, 4, lambda i, j: i*j + 1).charpoly()",
    f"{R3}.charpoly().as_expr()",
    f"{A}.strongly_connected_components()",
    "Matrix([[1, 0, 2], [0, 3, 0], [4, 0, 5]]).strongly_connected_components()",
    f"{A}.charpoly() == Poly(x**2 - 5*x - 2, x)",
    # more determinant paths
    f"{B}.det(method='domain-ge')",
    f"{R3}.det(method='domain-ge')",
    "Matrix([[x/2, 1, 0], [1, y, x], [0, 1, 1/x]]).det(method='domain-ge')",
    "Matrix([[x, 1, 2, 3], [1, x, 1, 2], [2, 1, x, 1], [3, 2, 1, x]]).det(method='domain-ge')",
    f"{S3}._eval_det_bareiss()",
    f"{S3}._eval_det_berkowitz()",
    f"{S3}._eval_det_lu()",
    f"{B}._eval_det_bird()",
    f"{B}._eval_det_laplace()",
    "Matrix(5, 5, lambda i, j: Symbol('a%d' % ((i*j + i + j) % 4))).det()",
    "Matrix(5, 5, lambda i, j: Symbol('a%d' % ((i*j + i + j) % 4))).det(method='berkowitz')",
    "Matrix(5, 5, lambda i, j: Symbol('a%d' % ((i*j + i + j) % 4))).det(method='lu')",
    # floats
    "Matrix([[1.5, 1], [1, 2]]).inv()",
    "Matrix([[0.5, 2, 1], [1, 0.25, 3], [2, 1, 0]]).inv()",
    "Matrix([[1.5, 0], [0, 2.5]])**-1",
    "Matrix([[1.0, 2.0], [2.0, 4.0]]).inv()",
    "Matrix([[0.5, 2, 1], [1, 0.25, 3], [2, 1, 0]]).det()",
    "Matrix([[0.5, 2, 1], [1, 0.25, 3], [2, 1, 0]]).rref()",
    "Matrix([[0.5, x], [1, 2]])*Matrix([[x, 1.5], [0, y]])",
    # powers by method and with dotprodsimp
    f"{B}.pow(3, method='multiply')",
    f"{B}.pow(3, method='mulsimp')",
    f"{B}.pow(x, method='multiply')",
    f"{B}.pow(2, method='foo')",
    "Matrix([[x/(x + 1), 1], [1, 1/(x + 1)]])**3",
    "Matrix([[x/(x + 1), 1], [1, 1/(x + 1)]]).pow(3, method='multiply')",
    "Matrix([[x/(x + 1), 1], [1, 1/(x + 1)]]).multiply(Matrix([[1, x], [x, 1]]), dotprodsimp=True)",
    # structure and queries
    f"{A}.elementary_row_op('n->kn', row=1, k=x)",
    f"{A}.elementary_row_op('n<->m', row1=0, row2=1)",
    f"{A}.elementary_row_op('n->n+km', row=1, k=-3, row2=0)",
    f"{A}.elementary_col_op('n->n+km', col=1, k=-2, col2=0)",
    f"{A}.elementary_col_op('n<->m', col1=0, col2=1)",
    f"{A}.elementary_row_op('n->kn', row=5, k=2)",
    f"{A}.elementary_row_op('bad')",
    f"{A}.rref_rhs(Matrix([x, y]))",
    f"{R3}.upper_triangular()",
    f"{R3}.lower_triangular(1)",
    f"{R3}.rot90()",
    f"{R3}.rot90(2)",
    f"{A}.todod()",
    "Matrix([[1, 2], [2, 3]]).vech()",
    "Matrix([[1, 2], [2, 3]]).vech(diagonal=False)",
    f"{A}.vech()",
    "Matrix([1, 2, 3]).hat()",
    "Matrix([1, 2, 3]).hat().vee()",
    "Matrix([[0, x], [x, 0]]).is_hermitian",
    "Matrix([[0, I], [-I, 0]]).is_hermitian",
    "Matrix([[0, 1], [-1, 0]]).is_anti_symmetric()",
    f"{A}.is_anti_symmetric()",
    "Matrix([[1, 2, 3], [4, 5, 6], [0, 7, 8]]).is_upper_hessenberg",
    f"{R3}.is_lower_hessenberg",
    "Matrix([[1, 2], [0, 3]]).is_echelon",
    f"{A}.is_echelon",
    f"{A}.is_upper",
    "Matrix([[1, 0], [3, 4]]).is_lower",
    f"{B}.is_symbolic()",
    "Matrix([[0, 1], [0, 0]]).is_nilpotent()",
    f"{A}.is_nilpotent()",
    "Matrix([[3, -1], [1, 2]]).is_strongly_diagonally_dominant",
    f"{A}.is_weakly_diagonally_dominant",
    "Matrix([[x, 1 + I]]).as_real_imag()",
    f"{A}.permute([1, 0])",
    f"{A}.permute([1, 0], orientation='cols')",
    f"{A}.permute(x)",
    "Matrix.jordan_block(3, x)",
    "Matrix.companion(Poly(x**3 + 2*x - 1, x))",
    "Matrix.irregular(2, ones(2, 1), 2*ones(2, 1))",
    "zeros(3.0)",
    "Matrix(2.5, 2, [1, 2, 3, 4])",
    # module functions
    "hessian(x**2*y + y**3, [x, y])",
    "hessian(x*y, Matrix([x, y]), [x + y])",
    "wronskian([sin(x), cos(x)], x)",
    "wronskian([x, x**2, x**3], x)",
    "casoratian([2**n, n], n)",
    "rot_axis1(x)",
    "rot_axis2(x)",
    "rot_axis3(pi/3)",
    "rot_ccw_axis2(x)",
    "rot_givens(0, 2, x, dim=4)",
    # LU
    f"{R3}.LUdecomposition()",
    f"{B}.LUdecomposition()",
    "Matrix([[0, 1], [1, 0]]).LUdecomposition()",
    "Matrix([[1, 2], [3, 4], [5, 6]]).LUdecomposition()",
    "Matrix([[1, 2, 3], [4, 5, 6]]).LUdecomposition()",
    "Matrix([[1, 2], [2, 4]]).LUdecomposition()",
    "Matrix([[1, 2], [2, 4]]).LUdecomposition(rankcheck=True)",
    "Matrix([[0, 0, 1, 0], [0, 0, 0, 1], [0, 0, 0, 0], [0, 0, 0, 0]]).LUdecomposition_Simple()",
    f"{S3}.LUdecomposition_Simple()",
    f"{R3}.LUsolve(Matrix([1, 2, 3]))",
    f"{B}.LUsolve(Matrix([1, y]))",
    "Matrix([[0, 2, 1], [1, 0, 3], [2, 1, 0]]).LUsolve(Matrix([x, y, z]))",
    "Matrix([[1, 2], [3, 4], [5, 6]]).LUsolve(Matrix([1, 2, 3]))",
    "Matrix([[1, 2], [3, 4], [5, 6]]).LUsolve(Matrix([5, 11, 17]))",
    "Matrix([[1, 2], [2, 4]]).LUsolve(Matrix([1, 2]))",
    f"{R3}.inv(method='LU')",
    f"{B}.inv(method='LU')",
    "Matrix([[0, 1, x], [1, 0, 1], [x, 1, 0]]).inv(method='LU')",
    "Matrix([[1, 2], [2, 4]]).inv(method='LU')",
    "Matrix([[1, 0], [2, 3]]).lower_triangular_solve(Matrix([x, y]))",
    "Matrix([[1, 2], [0, 3]]).upper_triangular_solve(Matrix([x, y]))",
    "Matrix([[2, 0], [0, x]]).diagonal_solve(Matrix([x, y]))",
    f"{A}.lower_triangular_solve(Matrix([1, 2]))",
    "Matrix.hstack(ImmutableMatrix([[1]]), Matrix([[1]]))",
    "Matrix.hstack(Matrix([[1]]), ImmutableMatrix([[2]]))",
    "Matrix.vstack(ImmutableMatrix([[1, x]]), Matrix([[1, 2]]))",
    "ImmutableMatrix([[1, 2]]).row_insert(0, Matrix([[3, 4]]))",
    "ImmutableMatrix([[1, 2]]).col_insert(1, Matrix([[3]]))",
    "ImmutableMatrix([[1, 2], [3, 4]]).row_del(0)",
    "ImmutableMatrix([[1, 2], [3, 4]]).col_del(-1)",
    "ImmutableMatrix([[1, 2], [3, 4]])*Matrix([[1], [x]])",
    "Matrix([[1, 2], [3, 4]])*ImmutableMatrix([[1], [x]])",
    "ImmutableMatrix([[1, 2], [3, 4]])**2",
    "ImmutableMatrix([[1, 2], [3, 4]]).T",
    "-ImmutableMatrix([[1, 2], [3, 4]])",
    "ImmutableMatrix([[1, 2], [3, 4]]).inv()",
    "ImmutableMatrix([[x, 2], [3, 4]]).nullspace()",
    "ImmutableMatrix([[1, 2], [2, 4]]).nullspace()",
    "ImmutableMatrix([[1, 2], [3, 4]]).applyfunc(lambda e: e*x)",
    "ImmutableMatrix([[1, 2], [3, 4]]).multiply_elementwise(Matrix([[1, 2], [3, 4]]))",
    # eigenvalues and eigenvectors
    f"{A}.eigenvals()",
    f"{A}.eigenvals(multiple=True)",
    f"{A}.eigenvects()",
    f"{R3}.eigenvals()",
    f"{R3}.eigenvals(multiple=True)",
    f"{R3}.eigenvects()",
    f"{B}.eigenvals()",
    f"{B}.eigenvects()",
    "Matrix([[2, 1], [1, 2]]).eigenvects()",
    "Matrix([[x, 1], [1, x]]).eigenvects()",
    "Matrix([[1, 1], [0, 1]]).eigenvects()",
    "Matrix([[0, -1], [1, 0]]).eigenvects()",
    "Matrix([[0, -1], [1, 0]]).eigenvals(multiple=True)",
    "Matrix([[2, 0, 0], [0, 3, 4], [0, 4, 9]]).eigenvals()",
    "Matrix([[2, 0, 0], [0, 3, 4], [0, 4, 9]]).eigenvects()",
    "Matrix([[1, 2, 0], [0, 1, 0], [0, 0, 2]]).eigenvects()",
    "Matrix([[3, -1, 1], [-1, 5, -1], [1, -1, 3]]).eigenvects()",
    "Matrix([[Rational(1, 2), 1], [1, Rational(1, 3)]]).eigenvects()",
    "Matrix([[a, b], [b, a]]).eigenvects()",
    "Matrix([[a, 0], [0, b]]).eigenvals()",
    "Matrix([[x, 1, 0], [0, x, 1], [0, 0, x]]).eigenvals()",
    "Matrix(4, 4, lambda i, j: i + j).eigenvals()",
    "Matrix(4, 4, lambda i, j: i + j).eigenvects()",
    "Matrix([[0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1], [1, 0, 0, 0]]).eigenvals()",
    "Matrix([[1, 2], [3, 4]]).eigenvects(simplify=True)",
    "Matrix([[1, 2], [2, 4]]).eigenvects(simplify=True)",
    "Matrix([[3, 1], [1, 3]]).left_eigenvects()",
    "Matrix(0, 0, []).eigenvals()",
    "Matrix([[1, 2]]).eigenvects()",
    "Matrix([[x*y, 0, x, 3], [x**2, exp(y), x - y, 3]]).eigenvects()",
    "Matrix([[0, 0], [sqrt(2), 3], [exp(y), x/(y + 1)]]).eigenvects()",
    "Matrix([[0, 2*x, y], [0, x - y, x*y], [1, 0, 3]]).eigenvals()",
    "Matrix([[x, 1, 0], [0, y, 1], [1, 0, 3]]).eigenvals(multiple=True)",
    "Matrix([[1, 2, 3]]).eigenvals()",
    "Matrix([[1, 1], [0, 1]]).is_diagonalizable()",
    f"{A}.is_diagonalizable()",
    "Matrix([[0, -1], [1, 0]]).is_diagonalizable(reals_only=True)",
    f"{A}.diagonalize()",
    "Matrix([[2, 1], [1, 2]]).diagonalize()",
    "Matrix([[2, 1], [1, 2]]).diagonalize(normalize=True)",
    "Matrix([[3, -1, 1], [-1, 5, -1], [1, -1, 3]]).diagonalize(sort=True)",
    "Matrix([[1, 1], [0, 1]]).diagonalize()",
    "Matrix([[1, 1], [0, 1]]).jordan_form()",
    "Matrix([[1, 2, 0], [0, 1, 0], [0, 0, 2]]).jordan_form()",
    "Matrix([[5, 4, 2, 1], [0, 1, -1, -1], [-1, -1, 3, 0], [1, 1, -1, 2]]).jordan_form()",
    "Matrix([[x, 1], [0, x]]).jordan_form()",
    f"{A}.jordan_form()",
    f"{A}.jordan_form(calc_transform=False)",
    "Matrix([[1, 1], [0, 1]]).exp()",
    "Matrix([[2, 1], [1, 2]]).exp()",
    "Matrix([[0, -1], [1, 0]]).exp()",
    "Matrix([[x, 1], [0, x]]).exp()",
    "Matrix([[1, 2], [2, 1]]).singular_values()",
    "Matrix([[1, 0], [0, -2], [0, 0]]).singular_values()",
    # decompositions
    "Matrix([[25, 15, -5], [15, 18, 0], [-5, 0, 11]]).cholesky()",
    "Matrix([[9, 3*I], [-3*I, 5]]).cholesky()",
    "Matrix([[9, 3*I], [-3*I, 5]]).LDLdecomposition()",
    "Matrix([[x, 1], [1, y]]).cholesky(hermitian=False)",
    "Matrix([[x, 1], [1, y]]).LDLdecomposition(hermitian=False)",
    "Matrix([[1, 2], [3, 4]]).cholesky()",
    "Matrix([[1, 2], [2, 1]]).cholesky()",
    "Matrix([[1, 2, 3]]).cholesky()",
    "Matrix([[12, -51, 4], [6, 167, -68], [-4, 24, -41]]).QRdecomposition()",
    "Matrix([[1, 2], [3, 4], [5, 6]]).QRdecomposition()",
    "Matrix([[1, 1], [1, 1]]).QRdecomposition()",
    "Matrix([[2, 1], [1, 3]]).QRdecomposition()",
    f"{R3}.rank_decomposition()",
    "Matrix([[1, 2, 3], [2, 4, 6]]).rank_decomposition()",
    "Matrix([[25, 15, -5], [15, 18, 0], [-5, 0, 11]]).cholesky_solve(Matrix([1, 2, 3]))",
    "Matrix([[25, 15, -5], [15, 18, 0], [-5, 0, 11]]).LDLsolve(Matrix([1, 2, 3]))",
    f"{R3}.cholesky_solve(Matrix([1, 2, 3]))",
    f"{R3}.LDLsolve(Matrix([1, 2, 3]))",
    f"{R3}.QRsolve(Matrix([1, 2, 3]))",
    f"{A}.inv(method='CH')",
    f"{A}.inv(method='LDL')",
    f"{A}.inv(method='QR')",
    f"{R3}.solve(Matrix([1, 2, 3]), method='CH')",
    f"{R3}.solve(Matrix([1, 2, 3]), method='QR')",
    "Matrix([[1, 2], [3, 4], [5, 6]]).pinv()",
    "Matrix([[1, 2], [2, 4]]).pinv()",
    "Matrix([[1, 2, 3], [4, 5, 6]]).pinv()",
    "Matrix([[1, 2], [3, 4]]).pinv()",
    "Matrix([[1, 2], [2, 4]]).pinv(method='ED')",
    "zeros(2, 3).pinv()",
    "Matrix([[25, 15, -5], [15, 18, 0], [-5, 0, 11]]).is_positive_definite",
    f"{A}.is_positive_definite",
    "Matrix([[2, -1], [-1, 2]]).is_positive_definite",
    "Matrix([[1, 1], [1, 1]]).is_positive_semidefinite",
    "Matrix([[1, 2], [2, 1]]).is_positive_semidefinite",
    "Matrix([[x, 0], [0, 1]]).is_positive_semidefinite",
    "Matrix([[-2, 1], [1, -2]]).is_negative_definite",
    "Matrix([[-1, 0], [0, 0]]).is_negative_semidefinite",
    "Matrix([[1, 2], [2, 1]]).is_indefinite",
    "Matrix([[2, 1], [1, 2]]).is_indefinite",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).is_positive_semidefinite",
    # solving
    f"{R3}.gauss_jordan_solve(Matrix([1, 2, 3]))",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).gauss_jordan_solve(Matrix([1, 2, 3]))",
    "Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).gauss_jordan_solve(Matrix([1, 2, 4]))",
    "Matrix([[1, 2], [2, 4]]).gauss_jordan_solve(Matrix([[1, 0], [2, 0]]), freevar=True)",
    "Matrix([[x, 1], [1, y]]).gauss_jordan_solve(Matrix([1, 2]))",
    "Matrix([[tau0, 1, 2], [2, 4, 4]]).gauss_jordan_solve(Matrix([1, 2]))",
    f"{R3}.solve(Matrix([1, 2, 3]))",
    f"{B}.solve(Matrix([1, 2]))",
    "Matrix([[1, 2], [2, 4]]).solve(Matrix([1, 2]))",
    "Matrix([[1, 2], [2, 4]]).solve(Matrix([1, 3]))",
    f"{R3}.solve(Matrix([1, 2, 3]), method='LU')",
    f"{R3}.solve(Matrix([1, 2, 3]), method='ADJ')",
    # integration with the rest of the API
    f"diff({B}, x)",
    "expand(Matrix([[(x + 1)**2]]))",
    "sympify(Matrix([[1, x]]))",
    "ImmutableMatrix([1, 2]).func(*ImmutableMatrix([1, 2]).args)",
    "ImmutableMatrix([1, 2]).args",
    # printing
    f"latex({B})",
    "latex(Matrix([[x/2, 1], [0, y**2]]))",
    f"pretty({B})",
    "sstr([Matrix([1, 2])])",
    # matrix functions through the Jordan form
    "Matrix([[1, 2], [3, 4]])**x",
    "Matrix([[1, 1], [0, 1]])**n",
    "Matrix([[2, 1], [1, 2]])**Rational(1, 2)",
    "Matrix([[0, 1], [0, 0]])**n",
    "Matrix([[0, 1], [0, 0]])**Rational(1, 2)",
    "Matrix([[0, 1], [0, 0]])**-1",
    "Matrix([[2, 1], [1, 2]]).pow(3, method='jordan')",
    "Matrix([[2, 1], [1, 2]]).pow(x, method='multiply')",
    "Matrix([[2, 1], [1, 2]]).pow(2, method='bogus')",
    "Matrix([[3, 1, 0], [0, 3, 1], [0, 0, 3]])**n",
    "Matrix([[2, 1], [1, 2]]).exp()",
    "Matrix([[1, 1], [0, 1]]).exp()",
    "Matrix([[0, -x], [x, 0]]).exp()",
    "Matrix([[1, 1], [0, 1]]).log()",
    "Matrix([[2, 1], [1, 2]]).log()",
    "Matrix([[0, 1], [0, 0]]).log()",
    "Matrix([[1, 2, 0], [0, 1, 0], [0, 0, 3]]).get_diag_blocks()",
    "Matrix([[2, 1, 0], [0, 2, 0], [0, 0, 3]]).jordan_form()",
    "Matrix([[2, 1, 0], [0, 2, 0], [0, 0, 3]]).jordan_form(calc_transform=False)",
    "Matrix([[5, 4, 2, 1], [0, 1, -1, -1], [-1, -1, 3, 0], [1, 1, -1, 2]]).jordan_form()",
    "Matrix([[1, 2], [3, 4]]).eigenvals(multiple=True)",
    "Matrix([[x, 1], [1, x]]).eigenvals()",
    "Matrix([[x, 1], [1, x]]).eigenvects()",
    "Matrix([[1, 2], [3, 4]]).eigenvals(quartics=False)",
    # constructors and their argument checks
    "Matrix(1, 2)",
    "Matrix([[1, 2], [3]])",
    "Matrix([Matrix([[1, 2]]), Matrix([[3]])])",
    "Matrix([[Matrix([1, 2]), Matrix([3, 4])]])",
    "Matrix([Matrix([[1, 2]]), 5])",
    "Matrix(2.0, 2, [1, 2, 3, 4])",
    "Matrix.diag([[1, 2], [3]], 5)",
    "Matrix.diag([[1, 2], [3]], strict=True)",
    "Matrix.diag(Matrix([[1, 2], [3, 4]]), x)",
    "Matrix.diag(1, 2, cols=3)",
    "Matrix.diag(1, 2, rows=1)",
    "Matrix.jordan_block(3, x, band='lower')",
    "Matrix.jordan_block(size=2, eigenval=5)",
    "Matrix.jordan_block(2, 1, eigenval=2)",
    "Matrix.jordan_block(-1, 1)",
    "Matrix.eye(2, 3)",
    "Matrix.eye(-1)",
    "Matrix.ones(-1, 2)",
    "Matrix.wilkinson(2)",
    (
        "Matrix.irregular(3, ones(2, 1), ones(3, 3)*2, ones(2, 2)*3, ones(1, 1)*4, "
        "ones(2, 2)*5, ones(1, 2)*6, ones(1, 2)*7)"
    ),
    "Matrix.irregular(1, ones(1, 2), ones(1, 3))",
    # elementary operations and their argument checks
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_row_op('n<->m', row1=0, row2=1)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_row_op('n->n+km', 0, x, 1)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_col_op('n->kn', 1, 2.5)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_col_op('n<->m', 0, 2, 1)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_row_op('n->kn', 5, 2)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_row_op('bad')",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_row_op('n->n+km', 0, 1, 0)",
    "Matrix([[1, 2, 3], [4, 5, 6]]).elementary_col_op('n->n+km', col=2, k=-1, col1=0)",
    "Matrix([[oo]]).charpoly()",
    "Matrix([[oo]]).charpoly().as_expr()",
    # The pivot search's shortcut point is outside laguerre's domain.
    "Matrix(2, 2, [x, laguerre(x, 1), 2, 1]).inv()",
    "Matrix(2, 2, [x, laguerre(x, 1), 2, 1]).rref()",
    # Over EXRAW the charpoly's coefficients are kept, not expanded, so
    # roots finds +-s (PurePoly(berk_vector, x)).
    "Matrix([[0, sin(x) - x*cos(x)], [sin(x) - x*cos(x), 0]]).charpoly()",
    "Matrix([[0, sin(x) - x*cos(x)], [sin(x) - x*cos(x), 0]]).eigenvals()",
    SYMBOLIC_EXP,
    "Matrix([[exp(x), 1], [x, 0]]).charpoly()",
    # Matrix.to_DM turns a constructed EX into EXRAW.
    "Matrix([[0, sin(x) + x], [1, 0]]).to_DM()",
    "Matrix([[sqrt(2), 1], [1, 0]]).to_DM().domain",
]


def _ns(M):
    ns = public(M)
    ns["x"], ns["y"], ns["z"] = M.symbols("x y z")
    ns["a"], ns["b"], ns["c"], ns["d"] = M.symbols("a b c d")
    ns["lambda_"] = M.Symbol("lambda")
    ns["n"] = M.Symbol("n")
    ns["tau0"] = M.Symbol("tau0")
    return ns


def run(M, src):
    try:
        r = eval(src, _ns(M))
    except Exception as e:  # noqa: BLE001 - compare the error
        return ("error", type(e).__name__, str(e))
    return describe(M, r)


def describe(M, r):
    if hasattr(r, "all_coeffs") and hasattr(r, "gens"):
        return ("poly", str(r))
    if isinstance(r, (set, frozenset)):
        return ("set", sorted(M.srepr(e) for e in r))
    if isinstance(r, (bool, int, str)):
        return r
    if isinstance(r, (list, tuple)):
        return (type(r).__name__, [describe(M, e) for e in r])
    if getattr(r, "is_Matrix", False):
        return (type(r).__name__, M.srepr(r), str(r))
    return M.srepr(r)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, stored_sympy_reference):
    if src == SYMBOLIC_EXP:
        expected = ast.literal_eval(
            stored_sympy_reference(
                "matrix exponential: type, srepr and string",
                {"source": src},
                lambda: repr(run(sympy, src)),
            )
        )
    else:
        expected = run(sympy, src)
    if src == "Matrix([[0, 1]])*oo":
        # Master #28454: implicit zero times infinity is NaN, not zero.
        assert expected == (
            "MutableDenseMatrix",
            "MutableDenseMatrix([[Integer(0), oo]])",
            "Matrix([[0, oo]])",
        )
        expected = (
            "MutableDenseMatrix",
            "MutableDenseMatrix([[nan, oo]])",
            "Matrix([[nan, oo]])",
        )
    if src == "Matrix([[oo]]).charpoly()":
        # #30015/#30765: intentional inference consequence, not a generator
        # or printer retarget. Keep the exact original 1.14 assertion.
        assert expected == ("poly", "PurePoly(lambda - oo, lambda, domain='ZZ[oo]')")
        expected = ("poly", "PurePoly(lambda - oo, lambda, domain='EX')")
    assert run(sympy_bela, src) == expected


def test_setitem_and_mutation_same_as_sympy():
    def build(M):
        x = M.Symbol("x")
        m = M.Matrix([[1, 2, 3], [4, 5, 6]])
        m[0, 0] = x
        m[1, :] = M.Matrix([[x, 0, 1]])
        m[:, 2] = [7, 8]
        m[4] = 0.0
        m.row_swap(0, 1)
        m.col_swap(0, 2)
        m.row_op(0, lambda v, j: v + j)
        m.col_del(1)
        m.row_del(0)
        out = [M.srepr(m)]
        im = M.ImmutableMatrix([[1, 2]])
        try:
            im[0, 0] = 5
        except TypeError as e:
            out.append(
                str(e)
                .replace("sympy.matrices.immutable", "")
                .replace("sympy_bela.matrices.immutable", "")
            )
        return out

    assert build(sympy_bela) == build(sympy)


def test_immutable_is_hashable_and_mutable_is_not():
    m = sympy_bela.ImmutableMatrix([[1, 2]])
    assert {m: 1}[sympy_bela.ImmutableMatrix([[1, 2]])] == 1
    with pytest.raises(TypeError):
        hash(sympy_bela.Matrix([[1, 2]]))


def test_errors_are_sympy_classes():
    assert issubclass(sympy_bela.NonSquareMatrixError, sympy_bela.ShapeError)
    assert issubclass(sympy_bela.ShapeError, ValueError)
    assert issubclass(NonInvertibleMatrixError, ValueError)
    assert issubclass(NonInvertibleMatrixError, MatrixError)


def test_sympy_conversion():
    x = sympy.Symbol("x")
    for cls in (sympy.Matrix, sympy.ImmutableMatrix):
        m = cls([[x, 1], [2, x**2]])
        r = _extensions._interop.from_sympy_package(m)
        assert type(r).__name__ == type(m).__name__
        assert sympy_bela.srepr(r) == sympy.srepr(m)
        back = _extensions._interop.to_sympy_package(r)
        assert type(back) is type(m)
        assert back == m
    assert isinstance(sympy_bela.sympify(sympy.Matrix([1])), sympy_bela.ImmutableMatrix)


# Paths bela doesn't implement yet: SymPy simplifies (EX charpoly), runs
# float arithmetic in an order not ported (RR charpoly, RR[x] inverses), or
# calls back into a user function.
UNSUPPORTED = [
    "Matrix(4, 4, lambda i, j: sqrt(2) if i == j else 1).det(method='domain-ge')",
]


@pytest.mark.parametrize("src", UNSUPPORTED)
def test_unsupported(src):
    with pytest.raises(NotImplementedError):
        eval(src, _ns(sympy_bela))


@pytest.mark.parametrize("name", ["Matrix", "ImmutableMatrix"])
@pytest.mark.parametrize("shape", [(0, 0), (0, 3), (2, 0)])
def test_empty_matrix_slice_validates_step(name, shape):
    for module in (sympy, sympy_bela):
        matrix = getattr(module, name)(*shape, [])
        assert matrix[:] == []
        with pytest.raises(ValueError, match="slice step cannot be zero"):
            matrix[::0]


@pytest.mark.parametrize(
    "cls", ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"]
)
@pytest.mark.parametrize(
    "shape,cells",
    [
        ((0, 0), []),
        ((0, 3), []),
        ((3, 0), []),
        ((1, 2), [0, 0]),
        ((1, 1), [0.0]),
        ((2, 2), [1, 1, -1, -1]),
        ((2, 2), [0.0, 1.0, 0.0, 0.0]),
    ],
)
def test_nilpotency_dense_sparse_alias_parity(cls, shape, cells):
    source = f"{cls}({shape[0]}, {shape[1]}, {cells!r}).is_nilpotent()"
    assert run(sympy_bela, source) == run(sympy, source)
