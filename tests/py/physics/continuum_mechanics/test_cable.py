"""``Cable`` against SymPy: loads, lengths, supports, solves, tension and
binding errors, plus the independently verified SymPy corrections."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from verified_sympy_bugs import corrected


def module(root):
    return importlib.import_module(root + ".physics.continuum_mechanics.cable")


def outcome(f):
    try:
        return "ok", str(f())
    except (TypeError, ValueError, KeyError, AttributeError, IndexError) as exc:
        return type(exc).__name__, str(exc)


def test_verified_distance_bug():
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 0), ("B", 4, 3))

        def run(obj=obj):
            obj.apply_length(4)
            return obj.length

        results.append(outcome(run))
    assert 4**2 + 3**2 == 25 and 4**2 < 25
    assert results[1] == corrected(
        ("Cable.apply_length", "3-4-5", "length=4"), results[0]
    )


def test_verified_distributed_removal_bug():
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 0), ("B", 4, 3))
        obj.apply_load(0, ("w", 9))
        mapping = obj.loads["distributed"]

        def run(obj=obj, mapping=mapping):
            obj.remove_loads("w")
            assert obj.loads["distributed"] is mapping
            return obj.loads

        results.append(outcome(run))
    assert results[1] == corrected(("Cable.remove_loads", "distributed-w"), results[0])


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_point_removal_and_aliases(root):
    obj = module(root).Cable(("A", 0, 0), ("B", 4, 3))
    obj.apply_load(-1, ("P", 2, 1, 9, 90))
    mapping, positions = obj.loads["point_load"], obj.loads_position
    assert obj.remove_loads("P") is None
    assert mapping == positions == {}
    assert obj.loads["point_load"] is mapping and obj.loads_position is positions
    with pytest.raises(ValueError, match="Error removing load P: no such load exists"):
        obj.remove_loads("P")
    assert obj.remove_loads() is None


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_length_identity_and_boundary(root):
    obj = module(root).Cable(("A", 0, 0), ("B", 4, 3))
    length = 12345678910111213
    assert obj.apply_length(length) is None
    assert obj.length == length
    assert obj.apply_length(5) is None and obj.length == 5


@pytest.mark.parametrize(
    "call",
    [
        (-1, ("P", 2, 1, 9, 90)),
        (0, ("w", 9)),
        (-1, ("P", 5, 1, 9, 90)),
        (-1, ("P", -1, 1, 9, 90)),
        (2, ("P", 1)),
        (-1, ()),
        (0, ()),
        (0, ("w",)),
        (-1, ("P", 2, 1, 9)),
    ],
)
def test_apply_load(call):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 0), ("B", 4, 3))

        def run(obj=obj):
            obj.apply_load(*call)
            return (obj.loads, obj.loads_position)

        results.append(outcome(run))
    assert results[0] == results[1]


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_load_modes_and_duplicate_labels(root):
    mod = module(root)
    obj = mod.Cable(("A", 0, 0), ("B", 4, 3))
    obj.apply_load(0, ("w", 9))
    with pytest.raises(ValueError, match="Label already exists"):
        obj.apply_load(0, ("w", 4))
    with pytest.raises(ValueError, match="Distributed load already exists"):
        obj.apply_load(-1, ("P", 2, 1, 9, 90))
    obj = mod.Cable(("A", 0, 0), ("B", 4, 3))
    obj.apply_load(-1, ("P", 2, 1, 9, 90))
    with pytest.raises(ValueError, match="Label already exists"):
        obj.apply_load(-1, ("P", 2, 1, 9, 90))
    with pytest.raises(ValueError, match=r"Point load\(s\) already exist"):
        obj.apply_load(0, ("w", 9))


@pytest.mark.parametrize("x", [0, 2, 5, 10, -1, 11])
def test_tension_at(x):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 10), ("B", 10, 10))
        obj.apply_load(0, ("w", 9))
        obj.solve(5, 1)
        results.append(outcome(lambda obj=obj: obj.tension_at(x)))
    assert results[0] == results[1]


def point_solution(lib, reverse):
    cable = module(lib.__name__).Cable(("A", 0, 10), ("B", 10, 10))
    loads = [("P", 2, 7, 3, 270), ("Q", 5, 4, 5, 270)]
    for load in reversed(loads) if reverse else loads:
        cable.apply_load(-1, load)
    tension, reactions = cable.tension, cable.reaction_loads
    assert cable.solve("ignored") is None
    assert cable.tension is tension
    assert cable.reaction_loads is reactions
    result = (
        str(tension),
        str(reactions),
        str(cable.length),
        str(cable._tension_func.subs(lib.Symbol("x"), 4)),
    )
    assert cable.solve() is None
    assert result == (
        str(tension),
        str(reactions),
        str(cable.length),
        str(cable._tension_func.subs(lib.Symbol("x"), 4)),
    )
    return result


@pytest.mark.parametrize("reverse", [False, True])
def test_point_load_solve(reverse):
    assert point_solution(sympy_bela, reverse) == point_solution(sympy, reverse)


def test_distributed_load_solve():
    results = []
    for lib in (sympy, sympy_bela):
        cable = module(lib.__name__).Cable(("A", 0, 40), ("B", 100, 20))
        cable.apply_load(0, ("load", 850))
        tension, reactions = cable.tension, cable.reaction_loads
        with pytest.raises(ValueError, match="Provide the lowest point"):
            cable.solve()
        assert cable.solve(60, "ignored") is None
        assert cable.tension is tension and cable.reaction_loads is reactions
        results.append(
            (
                str(tension),
                str(reactions),
                str(cable._lowest_y_global),
                str(cable.tension_at(50)),
            )
        )
    assert results[0] == results[1]


def test_solve_without_loads_is_noop():
    for lib in (sympy, sympy_bela):
        cable = module(lib.__name__).Cable(("A", 0, 10), ("B", 10, 10))
        before = str(cable.tension), str(cable.reaction_loads)
        assert cable.solve(object()) is None
        assert before == (str(cable.tension), str(cable.reaction_loads))


def test_verified_point_label_bug():
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 10), ("B", 10, 10))
        obj.apply_load(-1, ("P", 5, 5, 9, 270))

        def run(obj=obj):
            obj.change_support("B", ("C", 8, 10))
            return obj.supports

        results.append(outcome(run))
    left, load, right = 0, 5, 8
    assert left < load < right
    assert results[1] == corrected(
        ("Cable.change_support", "point-label-vs-coordinate"), results[0]
    )


@pytest.mark.parametrize("label", ["P", "long-label", 123])
def test_coordinate_check_rejects_before_mutation(label):
    obj = module("sympy_bela").Cable(("A", 0, 10), ("B", 10, 10))
    obj.apply_load(-1, (label, 5, 5, 9, 270))
    before = (str(obj.supports), str(obj._support_labels), str(obj.reaction_loads))
    with pytest.raises(ValueError, match="throw an existing load out of range"):
        obj.change_support("B", ("C", 4, 10))
    assert before == (
        str(obj.supports),
        str(obj._support_labels),
        str(obj.reaction_loads),
    )
    assert obj.loads_position[label] == [5, 5]


@pytest.mark.parametrize(
    "label,new",
    [
        ("A", ("C", -2, 6)),
        ("A", ("C", 12, 6)),
        ("B", ("C", -2, 6)),
        ("B", ("C", 12, 6)),
        ("missing", ("C", 12, 6)),
        ("A", ()),
    ],
)
def test_change_support_without_point_loads(label, new):
    results = []
    for root in ("sympy", "sympy_bela"):
        obj = module(root).Cable(("A", 0, 10), ("B", 10, 10))
        result = outcome(lambda obj=obj: obj.change_support(label, new))
        results.append(
            (
                result,
                str(obj.supports),
                str(obj.left_support),
                str(obj.right_support),
                str(obj.reaction_loads),
                str(obj._support_labels),
            )
        )
    assert results[0] == results[1]


BINDING = [
    ("apply_length", [], {}),
    ("apply_length", [None, 1], {}),
    ("apply_length", [None], {}),
    ("apply_length", [None, 1, 2], {}),
    ("remove_loads", [], {}),
    ("remove_loads", [None, "P"], {}),
    ("remove_loads", [None], {"bad": 1}),
    ("apply_load", [], {}),
    ("apply_load", [None, -1, None], {}),
    ("apply_load", [None], {}),
    ("apply_load", [None, 0, (), 1], {}),
    ("tension_at", [], {}),
    ("tension_at", [None, 1], {}),
    ("tension_at", [None], {"bad": 1}),
    ("change_support", [], {}),
    ("change_support", [None], {}),
    ("change_support", [None, "A", ()], {}),
    ("change_support", [None, "A", (), 1], {}),
    ("change_support", [None], {"bad": 1}),
]


@pytest.mark.parametrize("name,args,kw", BINDING)
def test_binding_errors(name, args, kw):
    results = [
        outcome(lambda root=root: getattr(module(root).Cable, name)(*args, **kw))
        for root in ("sympy", "sympy_bela")
    ]
    assert results[0] == results[1]
    assert str(inspect.signature(getattr(module("sympy").Cable, name))) == str(
        inspect.signature(getattr(module("sympy_bela").Cable, name))
    )
