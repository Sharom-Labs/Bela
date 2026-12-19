"""Term dunders use immutable fields, actual type identity, and host protocols."""

from sympy_bela.sympy.unify.core import Compound, CondVariable, Variable


def test_compound_formats_all_arguments_before_operator():
    class Item:
        def __init__(self, label):
            self.label = label

        def __str__(self):
            return self.label

    def arguments():
        yield Item("a")
        yield Item("b")

    assert str(Compound(Item("operator"), arguments())) == "operator[a, b]"


def test_actual_type_identity_precedes_field_equality():
    class Different(Variable):
        pass

    class Argument:
        def __eq__(self, other):
            raise AssertionError("fields compared for different types")

    equal = Variable(Argument()) == Different(Argument())
    assert not equal


def test_conditional_variable_string_uses_only_argument():
    class Validity:
        def __str__(self):
            raise AssertionError("validity must not be formatted")

    assert str(CondVariable("x", Validity())) == "CondVariable(x)"
