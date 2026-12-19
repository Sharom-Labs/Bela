"""Recursive arithmetic retains trusted coefficient kinds, not just values."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    (1, [[True, 2], [3, False, 1]], [[1], [2, 1]]),
    (1, [[True, 2], [3]], [[]]),
    (1, [[False], [2]], [[True, 1], [3], [2]]),
    (2, [[[True, 2]], [[3, False, 1], [2]]], [[[2]], [[1]]]),
    (2, [[[True, 2]], [[3]]], [[[]]]),
]


def tagged(value, library):
    s = import_compat(library)
    if type(value) in (list, tuple):
        return type(value).__name__, tuple(tagged(c, library) for c in value)
    if type(value) in (bool, int):
        return type(value).__name__, str(value)
    assert type(value) is type(s.QQ.zero)
    return "rational", str(value)


def calculate(library, domain, case, operation, dense=False):
    s = import_compat(library)
    cls = importlib.import_module(library + ".polys.polyclasses").DMP
    level, rep, other = case
    f = cls.new(rep, getattr(s, domain), level)
    g = cls.new(other, getattr(s, domain), level)
    argument = (
        [g]
        if operation in ("add", "sub", "mul")
        else [3]
        if operation == "pow"
        else [2]
        if operation.endswith("ground")
        else []
    )
    if dense:
        arguments = [other] if operation in ("add", "sub", "mul") else argument
        args = (rep, *arguments, level, getattr(s, domain))
        module = importlib.import_module(library + ".polys.densearith")
        result = getattr(module, "dmp_" + operation)(*args)
        return tagged(result, library)
    result = getattr(f, operation)(*argument)
    return tagged(result if "norm" in operation else result.to_list(), library)


@pytest.mark.parametrize("dense", [False, True])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("case", CASES)
@pytest.mark.parametrize(
    "operation",
    [
        "add",
        "sub",
        "mul",
        "neg",
        "abs",
        "sqr",
        "pow",
        "add_ground",
        "sub_ground",
        "mul_ground",
    ],
)
def test_recursive_plain_number_arithmetic_matches_reference(
    domain, case, operation, dense
):
    expected = calculate("sympy", domain, case, operation, dense)
    assert calculate("sympy_bela", domain, case, operation, dense) == expected


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("level", [1, 2])
def test_equal_operands_take_reference_square_path(domain, level):
    rep = [[True, 2], [3]] if level == 1 else [[[True, 2]], [[3]]]
    case = (level, rep, rep)
    assert calculate("sympy_bela", domain, case, "mul") == calculate(
        "sympy", domain, case, "mul"
    )


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(
    "case",
    [
        (1, ((True, 2), (3,)), [[1]]),
        (1, [(True, 2), (3,)], [[1]]),
        (2, [[(True, 2)], [(3,)]], [[[1]]]),
    ],
)
@pytest.mark.parametrize(
    "operation",
    [
        "add",
        "sub",
        "mul",
        "neg",
        "abs",
        "sqr",
        "pow",
        "add_ground",
        "sub_ground",
        "mul_ground",
    ],
)
def test_dense_tuple_arithmetic_and_errors(domain, case, operation):
    def observed(library):
        try:
            return calculate(library, domain, case, operation, dense=True)
        except (TypeError, ValueError) as error:
            return type(error).__name__, str(error)

    assert observed("sympy_bela") == observed("sympy")


@pytest.mark.parametrize("dense", [False, True])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("operation", ["max_norm", "l1_norm", "l2_norm_squared"])
@pytest.mark.parametrize(
    "case",
    CASES
    + [
        (1, [[], [False]], [[]]),
        (1, [[False], []], [[]]),
        (1, [], [[]]),
        (2, [[], [[]]], [[[]]]),
    ],
)
def test_recursive_norm_accumulators_and_first_maximum(dense, domain, operation, case):
    def observed(library):
        try:
            return calculate(library, domain, case, operation, dense)
        except ValueError as error:
            return "ValueError", str(error)

    assert observed("sympy_bela") == observed("sympy")


@pytest.mark.parametrize("dense", [False, True])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("case", CASES + [(0, [True, 2, 3], [])])
@pytest.mark.parametrize("operation", ["diff", "eval"])
@pytest.mark.parametrize("parameter", [0, 1, 2])
@pytest.mark.parametrize("variable", [0, -1])
def test_recursive_calculus_kinds(dense, domain, case, operation, parameter, variable):
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        level, rep, _ = case
        j = level if variable == -1 else variable
        if dense:
            name = "dmp_" + operation + "_in"
            args = (rep, parameter, j, level, getattr(s, domain))
        else:
            args = (cls.new(rep, getattr(s, domain), level), parameter, j)
        if dense:
            result = getattr(
                importlib.import_module(library + ".polys.densetools"), name
            )(*args)
        else:
            result = getattr(args[0], operation)(*args[1:])
        if not dense and (operation == "diff" or level):
            result = result.to_list()
        return tagged(result, library)

    assert observed("sympy_bela") == observed("sympy")


@pytest.mark.parametrize("point", [0.0, 1.0, 1.5, True])
@pytest.mark.parametrize(
    "level,rep", [(0, [True, 2]), (1, [[True, 2], [3]]), (2, [[[True, 2]], [[3]]])]
)
def test_object_evaluation_converts_point_to_qq(point, level, rep):
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        f = cls.new(rep, s.QQ, level)
        result = f.eval(point)
        return tagged(result.to_list() if level else result, library)

    assert observed("sympy_bela") == observed("sympy")


@pytest.mark.parametrize("dense", [False, True])
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("case", CASES + [(0, [True, 1], []), (0, [1, 2, 3], [])])
@pytest.mark.parametrize("order", [0, 1, 2])
@pytest.mark.parametrize("variable", [0, -1])
def test_recursive_integration_kinds_and_exact_failure_order(
    dense, domain, case, order, variable
):
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        level, rep, _ = case
        j = level if variable == -1 else variable
        if dense:
            name = "dmp_integrate_in"
            args = (rep, order, j, level, getattr(s, domain))
        else:
            args = (cls.new(rep, getattr(s, domain), level), order, j)
        try:
            if dense:
                result = getattr(
                    importlib.import_module(library + ".polys.densetools"), name
                )(*args)
            else:
                result = args[0].integrate(*args[1:])
        except Exception as error:
            if type(error).__name__ != "ExactQuotientFailed":
                raise
            return type(error).__name__, str(error)
        return tagged(result if dense else result.to_list(), library)

    assert observed("sympy_bela") == observed("sympy")
