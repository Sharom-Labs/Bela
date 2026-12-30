"""``And`` and ``Or`` for SageMath, which takes single relations as conditions.

``a > 0 and b > 0`` is ``min_symbolic(a, b) > 0``, and with "or" it is the
maximum. SymPy has no conversion for them, so that SageMath can't take the
condition of an integral with two parameters.
"""


def to_sage(self):
    """This condition as one relation of SageMath."""
    # SageMath installs the conversions of the relations' sides first.
    from sage.interfaces.sympy import sympy_init

    sympy_init()
    size, strict = _size(self)
    return size > 0 if strict else size >= 0


def _size(condition):
    """``(d, strict)``: the condition is ``d > 0`` or ``d >= 0``."""
    from sage.functions.min_max import max_symbolic, min_symbolic
    from sympy_bela.core import relational as rel
    from sympy_bela.logic.boolalg import And, Or

    if isinstance(condition, (And, Or)):
        sizes, strict = zip(*map(_size, condition.args), strict=True)
        if len(set(strict)) == 1:
            combined = min_symbolic if isinstance(condition, And) else max_symbolic
            return combined(*sizes), strict[0]
    elif isinstance(condition, (rel.Ne, rel.Eq)):
        distance = abs(condition.lhs._sage_() - condition.rhs._sage_())
        return (distance, True) if isinstance(condition, rel.Ne) else (-distance, False)
    elif isinstance(condition, (rel.Gt, rel.Lt, rel.Ge, rel.Le)):
        strict = isinstance(condition, (rel.Gt, rel.Lt))
        return condition.gts._sage_() - condition.lts._sage_(), strict
    raise NotImplementedError("conversion to SageMath is not implemented")
