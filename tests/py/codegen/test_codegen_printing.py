"""The code printers on the nodes of sympy.codegen against SymPy: C89, C99,
C11, C++, Fortran, Python, NumPy, NumExpr, Octave, R and the str, repr,
pretty and LaTeX printers."""

import pytest
from codegen_cases import check

PRELUDE = """
from {M}.codegen.ast import *
from {M}.codegen.cnodes import *
from {M}.codegen.cxxnodes import using
from {M}.codegen.fnodes import *
from {M}.codegen.cfunctions import *
from {M}.codegen.numpy_nodes import *
from {M}.codegen.scipy_nodes import *
from {M}.codegen.matrix_nodes import MatrixSolve
from {M}.codegen.pynodes import NumExprEvaluate
from {M}.printing.c import C89CodePrinter, C99CodePrinter, C11CodePrinter
from {M}.printing.cxx import CXX98CodePrinter, CXX11CodePrinter, CXX17CodePrinter
from {M}.printing.fortran import FCodePrinter
from {M}.printing.pycode import PythonCodePrinter
from {M}.printing.numpy import NumPyPrinter, SciPyPrinter
from {M}.printing.lambdarepr import NumExprPrinter
from {M}.printing.octave import octave_code
from {M}.printing.rcode import rcode
from {M}.printing.pretty import pretty
from {M}.codegen.pyutils import render_as_module
from {M}.codegen.cutils import render_as_source_file
from {M}.codegen.futils import render_as_module as f_module
x, y, z = symbols('x y z')
u = Symbol('u', real=True)
n = Symbol('n', integer=True)
A = MatrixSymbol('A', 3, 3)
b = MatrixSymbol('b', 3, 1)
vx = Variable(x, type=real)
vn = Variable(n, type=integer)
whl = While(Abs(x) > 1, [Assignment(y, x), aug_assign(x, '*', Rational(1, 2)), Print([x, y], "%d %d")])
fd = FunctionDefinition(real, 'f', [vx, vn], [Assignment(y, x**n), Return(y + 1)])
fp = FunctionPrototype(real, 'f', [vx, vn])
f80 = FloatType('_Float128', float128.nbits, float128.nmant, float128.nexp)
"""

CASES = [
    # C
    "ccode(Assignment(x, y + 1))",
    "ccode(CodeBlock(Assignment(x, 1), Assignment(y, x + 1)))",
    "ccode(aug_assign(x, '+', y))",
    "ccode(whl)",
    "ccode(fd), ccode(fp)",
    "ccode(Declaration(vx)), ccode(Declaration(Variable(u, float32, value=2.5, attrs={value_const})))",
    "ccode(Declaration(Pointer(x, real, attrs={value_const, pointer_const, restrict})))",
    "ccode(Declaration(Variable(x)))",
    "ccode(Type('t')), ccode(real), ccode(float32), ccode(int8), ccode(bool_), ccode(complex128)",
    "ccode(real, type_aliases={real: float80})",
    "ccode(Element(x, (n, 2))), ccode(Element(x, (n, 2), strides=(3, 1), offset=1))",
    "ccode(Element(x, (n,), offset=1))",
    "ccode(For(n, Range(0, 10, 2), [aug_assign(x, '+', n)]))",
    "ccode(For(n, (1, 2), [aug_assign(x, '+', n)]))",
    "ccode(Scope([Assignment(x, 1)])), ccode(Return(x)), ccode(break_), ccode(continue_)",
    "ccode(Print([x], 'hi %d\\\\n')), ccode(Print([x, y])), ccode(Print([x], file=stderr))",
    "ccode(FunctionCall('foo', [x, y])), ccode(String('s')), ccode(QuotedString('q')), ccode(Comment('c'))",
    "ccode(CommaOperator(PreIncrement(x), 2*x)), ccode(PostDecrement(x))",
    "ccode(Label('l')), ccode(Label('l', [Assignment(x, 1)])), ccode(Label('l', [Assignment(x, 1), Assignment(y, 2)])), ccode(goto('l'))",
    "ccode(struct('s', [Variable(x, real), Variable(n, integer)])), ccode(union(declarations=[Variable(x, real)]))",
    "ccode(sizeof(real)), ccode(alignof('int'))",
    "ccode(expm1(x)), ccode(log1p(x)), ccode(exp2(x)), ccode(log2(x)), ccode(fma(x, y, z)), ccode(Cbrt(x)), ccode(Sqrt(x)), ccode(hypot(x, y)), ccode(log10(x))",
    "ccode(expm1(x), standard='c89'), ccode(log2(x), standard='c89')",
    "ccode(sin(x) + 2.0, type_aliases={real: float32}), ccode(Rational(1, 3), type_aliases={real: float80})",
    "ccode(pi, type_aliases={real: float80}), ccode(x**-1.0, type_aliases={real: float80})",
    "C99CodePrinter({{'type_aliases': {{real: f80}}, 'type_literal_suffixes': {{f80: 'Q'}}, 'type_func_suffixes': {{f80: 'f128'}}, 'type_math_macro_suffixes': {{real: 'f128', f80: 'f128'}}, 'type_macros': {{f80: ('MAC',)}}}}).doprint(sin(x) + 2.0 + pi)",
    "ccode(z + log2(exp(1))), ccode(1/Sqrt(2)), ccode(2*Sqrt(pi))",
    "ccode(Print([x]), standard='c11')",
    "render_as_source_file(Assignment(x, sin(y)))",
    "render_as_source_file(x + 1)",
    "render_as_source_file(sin(x))",
    "render_as_source_file(sqrt(x))",
    "render_as_source_file(log(x) + cos(x))",
    "render_as_source_file(x, settings=None)",
    "render_as_source_file(x, settings=False)",
    "render_as_source_file(x, settings={})",
    "render_as_source_file(x, settings={'precision': 8})",
    # C++
    "cxxcode(Raise(RuntimeError_(QuotedString('err'))))",
    "cxxcode(using('std::vector')), cxxcode(using('std::vector', 'vec'))",
    "cxxcode(using('std::vector', 'vec'), standard='c++98')",
    "cxxcode(Declaration(Variable(x, int64))), cxxcode(Declaration(Variable(x, complex128)), standard='c++17')",
    "cxxcode(log1p(x)), cxxcode(expm1(x), standard='c++98')",
    # Fortran
    "fcode(Assignment(x, y + 1), source_format='free')",
    "fcode(aug_assign(x, '+', y), source_format='free')",
    "fcode(whl, source_format='free', standard=2003)",
    "fcode(fd, source_format='free', standard=2003)",
    "fcode(fp, source_format='free', standard=2003)",
    "fcode(FunctionDefinition(real, 'rms', [array(u, [':'], 'in')], [Return(u)], attrs=[bind_C('rms'), pure]), source_format='free', standard=2003)",
    "fcode(Declaration(vx), source_format='free', standard=95), fcode(Declaration(vx))",
    "fcode(Declaration(Variable(x, real, value=3, attrs={value_const})), standard=2003, source_format='free')",
    "fcode(array('a', '*', 'in', type=integer).as_Declaration(), source_format='free', standard=2003)",
    "fcode(Declaration(Pointer(x, real)), standard=2003)",
    "fcode(Declaration(Variable(x, intc)), standard=2003)",
    "fcode(Program('p', [Print([42])]), source_format='free')",
    "fcode(Module('m', ['implicit none'], []), source_format='free')",
    "fcode(Subroutine('s', [u], [Print([u**2])]), source_format='free', standard=2003)",
    "fcode(SubroutineCall('s', ['a', 'b'])), fcode(use('lib', only=['a', use_rename('b', 'c')]), source_format='free')",
    "fcode(Do([aug_assign(x, '+', 1/n), Print([n, x])], n, 1, z), source_format='free')",
    "fcode(Do([], n, 1, z, 2, True), source_format='free')",
    "fcode(ArrayConstructor([1, ImpliedDoLoop(n**3, n, -3, 3, 2), 3]), standard=2003, source_format='free')",
    "fcode(ArrayConstructor([1, 2]), standard=95, source_format='free')",
    "fcode(For(n, Range(0, 10, 2), [aug_assign(x, '+', n)]), source_format='free')",
    "fcode(While(x > 1, [aug_assign(x, '-', 1)]), source_format='free')",
    "fcode(GoTo([10, 20], n), source_format='free'), fcode(FortranReturn(x), source_format='free')",
    "fcode(Print([x], 'fmt'), source_format='free'), fcode(Print([x], 'fmt', file=stderr), source_format='free')",
    "fcode(sum_(x), source_format='free'), fcode(product_(x, 1), source_format='free')",
    "fcode(size(x), source_format='free'), fcode(lbound('a', 2), source_format='free')",
    "fcode(Element(x, (n, 2)), source_format='free'), fcode(Extent(1, 3)), fcode(break_), fcode(continue_)",
    "fcode(isign(1, x), standard=95, source_format='free'), fcode(merge(x, y, z), standard=95, source_format='free')",
    "fcode(merge(x, y, z), standard=77, source_format='free')",
    "fcode(literal_dp(0), source_format='free'), fcode(literal_dp(1.5)), fcode(literal_sp(-2.5e-3))",
    "f_module([fd], 'mod_f')",
    "f_module([fd], 'my_module', [Declaration(Variable('counter', type=integer))])",
    # Python
    "pycode(Assignment(x, y)), pycode(aug_assign(x, '+', 1))",
    "pycode(whl)",
    "pycode(fd)",
    "pycode(Declaration(Variable(x, value=3))), pycode(Return(x)), pycode(Raise(RuntimeError_('oops'))), pycode(none), pycode(break_)",
    "pycode(Print([x, y], 'coordinate: %12.5g %12.5g\\\\n')), pycode(Print([x], file=stderr)), pycode(Print([x], file=Stream('f')))",
    "pycode(FunctionCall('foo', [x])), pycode(String('s')), pycode(QuotedString('q')), pycode(Comment('c'))",
    "pycode(expm1(x)), pycode(log1p(x)), pycode(log2(x)), pycode(hypot(x, y)), pycode(Sqrt(x)), pycode(log10(x)), pycode(isnan(x))",
    "render_as_module(fd)",
    "render_as_module(sin(x) + cos(x))",
    "NumPyPrinter().doprint(MatrixSolve(A, b) + b), NumPyPrinter().doprint(amin(x)), NumPyPrinter().doprint(amax(x, 1))",
    "NumPyPrinter().doprint(logaddexp(x, y)), NumPyPrinter().doprint(minimum(x, y, z)), NumPyPrinter().doprint(exp2(x))",
    "SciPyPrinter().doprint(cosm1(x)), SciPyPrinter().doprint(powm1(x, y))",
    "NumExprPrinter().doprint(FunctionDefinition(None, 'foo', [Variable(x)], [Assignment(y, x), Return(y**2)]))",
    "NumExprPrinter().doprint(NumExprEvaluate(x + 1))",
    "octave_code(MatrixSolve(A, b))",
    "rcode(aug_assign(x, '+', 1)), rcode(For(n, Range(0, 10, 2), [aug_assign(x, '+', n)]))",
    # str, repr, pretty, latex
    "str(whl), repr(whl)",
    "str(fd), srepr(fd)",
    "pretty(Assignment(x, y)), pretty(aug_assign(x, '%', y))",
    "latex(String('s')), latex(Type('t')), latex(real)",
]


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    check(sympy_reference, "codegen-printing", PRELUDE, expr)
