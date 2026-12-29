"""`solve(..., algorithm="bela")`."""

import operator

import sage.all as sage

from sympy_bela import sympy as bela
from sympy_bela.sage import _systems, _to_bela, _to_sage
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._solution_sets import EVERY_NUMBER, EVERY_REAL, Problem, Target
from sympy_bela.sage._symbols import Assumptions, Names, is_expression, is_variable

# What Bela raises for an equation that it cannot solve.
UNSOLVED = (NotImplementedError, ValueError, TypeError, ArithmeticError)


def solve(
    f,
    *args,
    explicit_solutions=None,
    multiplicities=None,
    to_poly_solve=None,
    solution_dict=False,
    algorithm=None,
    domain=None,
):
    for name, value in (
        ("explicit_solutions", explicit_solutions),
        ("multiplicities", multiplicities),
        ("to_poly_solve", to_poly_solve),
    ):
        if value:
            raise ValueError(f'algorithm="bela" does not support {name}')
    if domain not in (None, "real", "complex"):
        raise ValueError('domain is "real" or "complex"')
    system = isinstance(f, (list, tuple))
    equations = [_equation(item) for item in (f if system else [f])]
    if False in equations and not is_expression(equations[equations.index(False)]):
        _variables(args, [e for e in equations if is_expression(e)], optional=True)
        return []
    equations = [e for e in equations if e is not True]
    if not equations:
        raise ValueError("no equation is left to solve")
    variables = _variables(args, equations)
    if system and len(equations) == 1 and len(variables) == 1:
        system = False
    if domain is not None and (system or len(variables) > 1):
        raise ValueError("domain works only with a single equation in one variable")
    if len(variables) == 1:
        answer = _one_variable(equations, variables[0], domain, system)
    else:
        answer = _systems.solve(equations, variables)
    return _dictionaries(answer, variables) if solution_dict else answer


def _equation(item):
    """A relation, or `True` or `False`."""
    if isinstance(item, bool):
        return item
    if not is_expression(item):
        _to_bela.refuse_symbolic(item)
        item = sage.SR(item)
    item = sage.SR(item)
    return item if item.is_relational() else item == 0


def _variables(args, equations, optional=False):
    if len(args) == 1 and isinstance(args[0], (list, tuple)):
        args = args[0]
    variables = list(args)
    if not variables:
        variables = sorted({v for e in equations for v in e.variables()}, key=str)
        if len(variables) != 1 and not optional:
            raise ValueError("name the variables to solve for")
    for v in variables:
        if not is_variable(v):
            raise TypeError(f"{v} is not a variable")
    if len(set(variables)) != len(variables):
        raise ValueError("a variable is named twice")
    return variables


def _dictionaries(answer, variables):
    single = len(variables) == 1 and not any(isinstance(s, list) for s in answer)
    result = []
    for solution in ([s] for s in answer) if single else answer:
        found = {}
        for relation in solution:
            left, right = relation.lhs(), relation.rhs()
            if (
                relation.operator() is not operator.eq
                or left not in variables
                or set(right.variables()) & set(variables)
            ):
                raise ValueError(
                    "solution_dict needs solutions of the form variable == value, "
                    f"not {relation}"
                )
            found[left] = right
        result.append(found)
    return result


def _one_variable(equations, variable, domain, nested):
    """Equations and inequalities that hold together, for one variable."""
    names, target = problem_names([variable])
    converter = _to_bela.Converter(names=names)
    real = (
        domain == "real"
        or target[0].facts.get("real")
        or any(e.operator() is not operator.eq for e in equations)
    )
    unchanged = [equations] if nested else list(equations)
    if real and target[0].facts.get("imaginary"):
        # An order between numbers that need not be real says nothing.
        return unchanged
    symbol = names.symbol(variable, {"real": True} if real else {})
    problem = Problem(symbol, target[0], bool(real))
    pieces = problem.solve([_relation(converter, e) for e in equations])
    back = _to_sage.Converter(names)
    if pieces is None:
        return unchanged
    try:
        answer = [_piece(back, variable, piece) for piece in pieces.found]
    except ConversionError:
        return unchanged
    if not pieces.complete:
        return ([p for p in answer] if nested else [p[0] for p in answer]) + unchanged
    if nested or any(
        len(p) != 1 or kind == "interval" for p, kind in _kinds(answer, pieces)
    ):
        if (
            len(answer) == 1
            and pieces.found[0] in (EVERY_REAL, EVERY_NUMBER)
            and not nested
        ):
            return answer[0]
        return answer
    return [p[0] for p in answer]


def _kinds(answer, pieces):
    return zip(answer, (piece[0] for piece in pieces.found), strict=True)


def problem_names(variables):
    """Names whose symbols for `variables` have no assumptions yet."""
    assumptions = Assumptions()
    targets = []
    for v in variables:
        facts = assumptions.facts.pop(str(v), {})
        targets.append(Target(facts, assumptions.bounds.get(str(v), [])))
    return Names(assumptions.facts), targets


def _relation(converter, equation):
    return converter.convert(equation)


def _piece(back, variable, piece):
    """The relations for one piece of the solution set."""
    if piece == EVERY_REAL:
        return [variable < sage.oo]
    if piece == EVERY_NUMBER:
        return [variable == variable]  # noqa: PLR0124
    kind, *data = piece
    if kind == "value":
        return [variable == back.build(data[0])]
    low, high, low_open, high_open = data
    relations = []
    if low != -bela.oo:
        end = back.build(low)
        relations.append(variable > end if low_open else variable >= end)
    if high != bela.oo:
        end = back.build(high)
        relations.append(variable < end if high_open else variable <= end)
    return relations
