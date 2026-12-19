"""AssocOp raw helpers preserve receiver and commutativity instance slots."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def setup(module, op, subclass):
    cls = getattr(module, op)
    if subclass:
        members = (
            {"_hashable_content": lambda self: self.args} if subclass == "keyed" else {}
        )
        if subclass in ("declared_true", "declared_false", "declared_none"):
            members["is_commutative"] = {
                "declared_true": True,
                "declared_false": False,
                "declared_none": None,
            }[subclass]
        cls = type(
            op + "Child" + (subclass if isinstance(subclass, str) else ""),
            (cls,),
            members,
        )

    class Unknown(module.Expr):
        pass

    x, y = module.symbols("x y")
    nc = module.Symbol("nc", commutative=False)
    unknown = Unknown(module.Symbol("u"))
    return cls, {
        "commutative": (x, y),
        "noncommutative": (nc, x),
        "unknown": (unknown, x),
    }


def observe(module, value):
    return (
        type(value).__name__,
        tuple(module.srepr(a) for a in value.args),
        value.is_commutative,
    )


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize(
    "subclass",
    [False, True, "keyed", "declared_true", "declared_false", "declared_none"],
)
@pytest.mark.parametrize("original", ["commutative", "noncommutative", "unknown"])
@pytest.mark.parametrize("replacement", ["commutative", "noncommutative", "unknown"])
@pytest.mark.parametrize("reeval", [False, True])
def test_rawargs_inherit_receiver_commutativity_except_noncommutative_reevaluation(
    op, subclass, original, replacement, reeval
):
    def run(module):
        cls, cases = setup(module, op, subclass)
        receiver = cls._from_args(cases[original])
        result = receiver._new_rawargs(*cases[replacement], reeval=reeval)
        return observe(module, result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize(
    "subclass",
    [False, True, "keyed", "declared_true", "declared_false", "declared_none"],
)
@pytest.mark.parametrize("args", ["commutative", "noncommutative", "unknown"])
@pytest.mark.parametrize("commutativity", [None, False, True])
def test_from_args_respects_explicit_commutativity_instance_slot(
    op, subclass, args, commutativity
):
    def run(module):
        cls, cases = setup(module, op, subclass)
        result = cls._from_args(cases[args], is_commutative=commutativity)
        return observe(module, result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize(
    "subclass",
    [False, True, "keyed", "declared_true", "declared_false", "declared_none"],
)
@pytest.mark.parametrize("commutativity", [None, False, True])
def test_raw_helpers_still_collapse_empty_and_singleton_arguments(
    op, subclass, commutativity
):
    def run(module):
        cls, cases = setup(module, op, subclass)
        x = cases["commutative"][0]
        receiver = cls._from_args(cases["commutative"])
        values = [
            cls._from_args((), commutativity),
            cls._from_args((x,), commutativity),
            receiver._new_rawargs(),
            receiver._new_rawargs(x),
        ]
        return [observe(module, value) for value in values]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize(
    "subclass",
    [False, True, "keyed", "declared_true", "declared_false", "declared_none"],
)
def test_snapshot_variants_remain_equal_with_equal_hashes(op, subclass):
    for module in (sympy, sympy_bela):
        cls, cases = setup(module, op, subclass)
        variants = [
            cls._from_args(cases["commutative"], value) for value in (None, False, True)
        ]
        assert variants[0] == variants[1] == variants[2]
        assert len({hash(value) for value in variants}) == 1
        assert [value.is_commutative for value in variants] == [True, False, True]


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize(
    "declaration", ["declared_true", "declared_false", "declared_none"]
)
@pytest.mark.parametrize("args", ["commutative", "noncommutative", "unknown"])
@pytest.mark.parametrize("evaluate", [False, True])
def test_constructor_slot_shadows_class_declaration(op, declaration, args, evaluate):
    def run(module):
        cls, cases = setup(module, op, declaration)
        return observe(module, cls(*cases[args], evaluate=evaluate))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("op", ["Add", "Mul"])
@pytest.mark.parametrize("module", [sympy, sympy_bela])
def test_rawargs_propagates_user_from_args_exception(op, module):
    armed = False

    class Hooked(getattr(module, op)):
        @classmethod
        def _from_args(cls, args, is_commutative=None):
            if armed:
                raise ValueError("raw-hook-failure")
            return super()._from_args(args, is_commutative)

    x, y = module.symbols("x y")
    receiver = Hooked(x, y)
    armed = True
    with pytest.raises(ValueError, match="^raw-hook-failure$"):
        receiver._new_rawargs(y, x)
