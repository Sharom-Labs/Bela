"""The nodes of sympy.codegen.ast (and cnodes, cxxnodes, fnodes, pynodes,
abstract_nodes, numpy_nodes, matrix_nodes) against SymPy: construction,
fields, defaults, equality, str/repr, the type methods and CodeBlock's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from codegen_cases import check

PRELUDE = """
from {M}.codegen.ast import *
from {M}.codegen.cnodes import *
from {M}.codegen.cxxnodes import using, constexpr
from {M}.codegen.fnodes import *
from {M}.codegen.pynodes import NumExprEvaluate
from {M}.codegen.pynodes import List as PyList
from {M}.codegen.abstract_nodes import List
from {M}.codegen.numpy_nodes import amin, amax
from {M}.codegen.matrix_nodes import MatrixSolve
x, y, z, t = symbols('x y z t')
u = Symbol('u', real=True)
n = Symbol('n', integer=True)
A = MatrixSymbol('A', 3, 3)
b = MatrixSymbol('b', 3, 1)
B = IndexedBase('B')
i = Idx('i', n)
"""

CASES = [
    # tokens: construction, fields, defaults
    "Assignment(x, y)",
    "Assignment(x, 0).args",
    "Assignment(A, Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]]))",
    "Assignment(B[i], x)",
    "Assignment(x*y, 1)",
    "aug_assign(x, '+', y)",
    "aug_assign(x, '*', y).op",
    "aug_assign(x, '^', y)",
    "[cls(x, y).binop for cls in augassign_classes.values()]",
    "CodeBlock(Assignment(x, 1), Assignment(y, x + 1))",
    "CodeBlock(Assignment(x, y + z), Assignment(z, 1), Assignment(t, x)).free_symbols",
    "CodeBlock.topological_sort([aug_assign(x, '+', 1)])",
    "CodeBlock.topological_sort(iter([Assignment(x, 1)]))",
    "For(n, Range(0, 3), [Assignment(x, x + n)])",
    "For(n, (1, 2, 3), [Assignment(x, x + n)]).iterable",
    "For(n, x, [Assignment(x, x + n)])",
    "String('foo')",
    "String('foo').args",
    "String('foo') == String('bar')",
    "String('foo').kwargs()",
    "String(String('a'))",
    "String(x)",
    "QuotedString('q')",
    "Node()",
    "Node().attrs",
    "Node(attrs={1, 2})",
    "Type('MyType')",
    "Type('t').func(*Type('t').args)",
    "IntBaseType('a')",
    "SignedIntType('i', 8).nbits",
    "FloatType('f', 32, nmant=23, nexp=8)",
    "float32",
    "complex128",
    "real, integer, complex_, bool_, untyped",
    "float32.max",
    "float64.tiny",
    "float32.eps",
    "[int8.min, int8.max, uint8.min, uint8.max]",
    "Type.from_expr(x)",
    "float32.cast_check(123.456789049)",
    "complex64.cast_check(123.456789049 + 0.123456789049j)",
    "Attribute('noexcept')",
    "Attribute('alignas', [16])",
    "str(Attribute('alignas', [16, x]))",
    "value_const, pointer_const",
    "Variable(x, type=real)",
    "Variable(x, type=real).kwargs()",
    "Variable(x, type=real).kwargs(exclude=('type',), apply=str)",
    "Variable(y, float32, attrs={value_const})",
    "Variable.deduced(n)",
    "Variable.deduced(z, value=3.0)",
    "Variable.deduced(z, value=3.0+1j)",
    "Variable.deduced(n, value=3.5, cast_check=False)",
    "Variable(x, real).as_Declaration(value=3)",
    "Variable(x, real, value=3).as_Declaration(value=None)",
    "Variable(x, real).attr_params('dimension')",
    "Variable(x, real, attrs=[dimension(3, 4)]).attr_params('dimension')",
    "Variable(x) < 1",
    "Pointer(x)",
    "Pointer(x)[n]",
    "Pointer(x)[n, 2]",
    "Element('x', range(3))",
    "Element(x, (1, 2), strides=(3, 1), offset=2)",
    "Declaration(Variable(u, Type.from_expr(u), value=3.0, attrs={value_const}))",
    "Declaration(Variable(x), 42)",
    "Declaration(x)",
    "While(x < 2, [aug_assign(x, '+', 1)])",
    "Scope([Assignment(x, y), aug_assign(x, '+', 1)])",
    "Stream('stdout'), stdout, stderr",
    "Print([n, x], '%d %.3f')",
    "FunctionPrototype(real, 'power', [Variable(x, type=real), n])",
    "FunctionDefinition(real, 'power', [x, n], [Assignment(x, x**n), Return(x)])",
    "FunctionPrototype.from_FunctionDefinition(FunctionDefinition(real, 'f', [u], [Return(u)]))",
    "FunctionDefinition.from_FunctionPrototype(FunctionPrototype(real, 'f', [u]), [Return(u)])",
    "Return(x)",
    "FunctionCall('power', (x, 3))",
    "FunctionCall('f', [x]) + 1",
    "Raise(RuntimeError_('oops'))",
    "break_, continue_",
    "Token()",
    "Variable(x, real).is_Atom, none.is_Atom, String('a').is_Atom",
    "Too_many = Variable(x, real, none, (), 5)"
    if False
    else "Variable(x, real, none, (), 5)",
    "Variable(x, foo=1)",
    "Variable(type=real)",
    "Variable(x, real, type=real)",
    "CodeBlock(Assignment(x, 1)).replace(x, y)",
    "CodeBlock(FunctionDefinition(real, 'pwer', [u], [Return(u)]), FunctionCall('pwer', [y])).replace(String('pwer'), String('power'))",
    "CodeBlock(Assignment(x, y), Print([x])).atoms()",
    "Variable(x, real).xreplace({x: y})",
    "Variable(x, real).free_symbols",
    # cnodes, cxxnodes
    "CommaOperator(1, x)",
    "Label('early_exit')",
    "Label('loop', [Assignment(x, 1)])",
    "goto('early_exit')",
    "goto('early_exit').label",
    "PreIncrement(x), PostDecrement(x)",
    "struct(declarations=[Variable(x, type=real), Variable(y, type=real)])",
    "union('u', [Variable(x, type=float32), Variable(y, type=int32)])",
    "sizeof(real), alignof('int')",
    "void, restrict, static, volatile",
    "using('std::vector'), using('std::vector', 'vec')",
    # fnodes
    "Program('foo', [Print([42])])",
    "Module('mod', ['implicit none'], [])",
    "Subroutine('sub', [u], [Print([u])])",
    "SubroutineCall('foo', ['bar', 'baz'])",
    "use('signallib', only=['snr', use_rename('thingy', 'convolution2d')])",
    "use('m', rename=[('a', 'b')])",
    "use('modfoo', only='bar')",
    "Do([Assignment(x, 1)], n, 1, 3)",
    "Do([], 'i', 1, 42, 2, True)",
    "ImpliedDoLoop(n**3, n, -3, 3, 2)",
    "ArrayConstructor([1, 2, 3])",
    "Extent(), Extent(None), Extent(':'), Extent(-3, 3)",
    "Extent(1, 2, 3)",
    "dimension(3, ':', '*', (1, 2))",
    "array('a', '*', 'in', type=integer)",
    "array(u, [3, ':'], intent='out')",
    "allocated('x'), lbound('arr', dim=2), ubound('a', 0), shape('x'), size(x, 1, 4)",
    "reshape('a', 'b', 1, 2), reshape('a', 'b', None, 2)",
    "bind_C('rms'), bind_C()",
    "GoTo([10, 20], x > 1)",
    "FortranReturn(10)",
    "sum_('arr'), product_(x, 1)",
    "literal_dp(1), literal_sp(0.5)",
    "literal_dp(1).args",
    "assumed_extent, assumed_size",
    "intent_in, pure, allocatable",
    # pynodes, abstract_nodes, numpy_nodes, matrix_nodes
    "List(1, x)",
    "str(List(1, x))",
    "List(1, 2) == [1, 2]",
    "PyList(1, x)",
    "NumExprEvaluate(x)",
    "amin(x), amax(x, 1)",
    "MatrixSolve(A, b)",
    "MatrixSolve(A, b).shape",
    "MatrixSolve(A, b).matrix",
    "MatrixSolve(A, b).diff(x)",
]


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    check(sympy_reference, "codegen-ast", PRELUDE, expr)


def ast(lib):
    return importlib.import_module(lib.__name__ + ".codegen.ast")


@pytest.mark.parametrize(
    "flag", ["is_integer", "is_real", "is_complex", "is_Relational"]
)
def test_type_inference_uses_flags_without_sympification(flag):
    class Flagged:
        def __getattr__(self, name):
            if name == flag:
                return True
            raise AttributeError(name)

        def _sympy_(self):
            raise AssertionError("Type.from_expr must not sympify")

    values = [ast(lib).Type.from_expr(Flagged()) for lib in (sympy, sympy_bela)]
    assert str(values[0]) == str(values[1])


def test_type_inference_preserves_attribute_exceptions():
    error = RuntimeError("flag access")

    class Broken:
        @property
        def is_integer(self):
            raise error

    with pytest.raises(RuntimeError) as raised:
        ast(sympy_bela).Type.from_expr(Broken())
    assert raised.value is error


@pytest.mark.parametrize("operator", ["**", "+=", "", None, 1, True, [], {}])
def test_aug_assign_operator_errors_match_sympy(operator):
    def outcome(lib):
        try:
            ast(lib).aug_assign(lib.Symbol("x"), operator, 2)
        except (TypeError, ValueError) as error:
            return type(error).__name__, str(error)
        pytest.fail("invalid operator accepted")

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize("custom", [False, True])
def test_cse_with_existing_lhs_symbols_and_dependencies(custom):
    results = []
    for lib in (sympy, sympy_bela):
        x0, x, y, z, t = lib.symbols("x0 x y z t")
        block = ast(lib).CodeBlock(
            ast(lib).Assignment(x0, 1),
            ast(lib).Assignment(y, lib.sin(x) + 1),
            ast(lib).Assignment(z, lib.sin(x) - 1),
        )
        result = block.cse(**({"symbols": [x0, t]} if custom else {}))
        assert isinstance(result, ast(lib).CodeBlock)
        results.append(str(result))
    assert results[0] == results[1]


def test_cse_postprocess_receives_replacements_before_reconstruction():
    results = []
    for lib in (sympy, sympy_bela):
        x, y, z = lib.symbols("x y z")
        block = ast(lib).CodeBlock(
            ast(lib).Assignment(y, lib.sin(x) + 1),
            ast(lib).Assignment(z, lib.sin(x) - 1),
        )
        seen = []

        def postprocess(replacements, reduced, _seen=seen):
            _seen.append((str(replacements), str(reduced)))
            return replacements, reduced

        result = block.cse(postprocess=postprocess)
        results.append((str(result), seen))
    assert results[0] == results[1]


@pytest.mark.parametrize("name", ["sizeof", "alignof"])
def test_none_argument_matches_function_call_factory(name):
    # SymPy keeps a raw None in function_args; bela normalises it to
    # NoneToken, so this is not a differential case.
    from sympy_bela.sympy.codegen import cnodes

    assert getattr(cnodes, name)(None) == cnodes.FunctionCall(name, [None])


def test_function_call_arguments_iterate_once_and_reentrantly():
    from sympy_bela.sympy.codegen.ast import FunctionCall, Variable

    x, y = sympy_bela.symbols("x y")
    events = []

    class Arguments:
        def __iter__(self):
            events.append("iterate")
            assert Variable("nested").symbol.name == "nested"
            yield x
            yield y

    assert FunctionCall("f", Arguments()) == FunctionCall("f", [x, y])
    assert events == ["iterate"]


def test_string_constructor_errors():
    from sympy_bela.sympy.codegen.ast import String

    with pytest.raises(TypeError, match="Argument text is not a string type"):
        String._construct_text(True)
    with pytest.raises(UnicodeEncodeError):
        String("\ud800")


def test_user_token_subclass_construction():
    from sympy_bela.sympy.codegen.ast import Token

    events = []

    class Record(Token):
        _fields = ("x", "y")
        defaults = {"y": sympy_bela.S.Zero}  # noqa: RUF012

        @staticmethod
        def _construct_x(value):
            events.append("x")
            return value

        @staticmethod
        def _construct_y(value):
            events.append("y")
            return value

    x = sympy_bela.symbols("x")
    value = Record(x)
    assert events == ["x", "y"]
    events.clear()
    assert Record(value) is value
    assert events == []
    with pytest.raises(TypeError, match="Got multiple values for attribute 'x'"):
        Record(x, x=x)
    with pytest.raises(TypeError, match="No value for 'x' given"):
        Record()


def test_fortran_array_fields_and_caller_attrs_unchanged():
    results = []
    for lib in (sympy, sympy_bela):
        fnodes = importlib.import_module(lib.__name__ + ".codegen.fnodes")
        attrs = [fnodes.allocatable]
        result = fnodes.array("a", [3, 4], type=ast(lib).float64, attrs=attrs)
        assert attrs == [fnodes.allocatable]
        # Attribute's reference printer incorrectly forwards `joiner` to
        # Integer printers. Compare the fields, not that unrelated printer bug.
        results.append(
            (
                str(result.symbol),
                str(result.type),
                [
                    (str(attr.name), tuple(map(str, attr.parameters)))
                    for attr in result.attrs
                ],
            )
        )
    assert results[0] == results[1]


def test_for_iterates_the_runtime_range_wrapper():
    from sympy_bela.sympy import Range, symbols
    from sympy_bela.sympy.codegen.ast import For, aug_assign

    i, j, k, x = symbols("i j k x")
    loop = For(i, Range(10), [aug_assign(x, "+", i * j * k)])
    assert loop.iterable == Range(10)
    assert loop.body.args == (aug_assign(x, "+", i * j * k),)
