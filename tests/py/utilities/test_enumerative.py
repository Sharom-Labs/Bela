"""``sympy_bela.utilities.enumerative`` against SymPy's: the same states in the
same order, the same counts and traverser statistics."""

import copy
import inspect
import pickle
import types

import pytest
import sympy.utilities.enumerative as sp
import sympy_bela.sympy.utilities.enumerative as rs


def states(gen):
    out = []
    for f, lpart, pstack in gen:
        out.append((f[: lpart + 2], lpart, [repr(p) for p in pstack[: f[lpart + 1]]]))
    return out


MULTS = [
    [1],
    [2],
    [3],
    [1, 1],
    [2, 1],
    [2, 2],
    [3, 1],
    [1, 2, 1],
    [2, 1, 1],
    [3, 1, 1],
    [4, 3, 1],
    [3, 3, 2],
]
# Too many partitions to enumerate state by state; counted only.
LARGE = [[3, 2, 1], [3, 3, 3], [4, 4, 4, 2]]


@pytest.mark.parametrize("m", MULTS)
def test_taocp_states(m):
    assert states(rs.multiset_partitions_taocp(m)) == states(
        sp.multiset_partitions_taocp(m)
    )
    assert all(
        type(p) is rs.PartComponent
        for s in rs.multiset_partitions_taocp(m)
        for p in s[2]
    )
    want = [sp.list_visitor(s, "abc") for s in sp.multiset_partitions_taocp(m)]
    got = [rs.list_visitor(s, "abc") for s in rs.multiset_partitions_taocp(m)]
    assert got == want


@pytest.mark.parametrize("m", MULTS)
@pytest.mark.parametrize(
    ("name", "extra"),
    [
        ("enum_all", ()),
        ("enum_small", (2,)),
        ("enum_large", (1,)),
        ("enum_range", (1, 3)),
    ],
)
def test_traverser_enumerations(m, name, extra):
    runs = []
    for lib in (rs, sp):
        owner = lib.MultisetPartitionTraverser()
        gen = getattr(owner, name)(m, *extra)
        assert isinstance(gen, types.GeneratorType)
        records = []
        for state in gen:
            records.append(
                (
                    states([state]),
                    state[0] is owner.f and state[2] is owner.pstack,
                    all(type(p) is lib.PartComponent for p in state[2]),
                    lib.list_visitor(state, "abcdef"),
                )
            )
        runs.append((records, owner.k1, owner.k2, owner.p1, owner.discarded))
    assert runs[0] == runs[1]


@pytest.mark.parametrize("m", MULTS + LARGE)
def test_counts(m):
    owner = rs.MultisetPartitionTraverser()
    count = owner.count_partitions(m)
    assert count == sp.MultisetPartitionTraverser().count_partitions(m)
    assert owner.count_partitions(m) == count
    if sum(m) <= 8:
        assert rs.MultisetPartitionTraverser().count_partitions_slow(m) == (
            sp.MultisetPartitionTraverser().count_partitions_slow(m)
        )


def test_visitors_and_components():
    s1 = next(iter(rs.multiset_partitions_taocp([2, 1])))
    s2 = next(iter(sp.multiset_partitions_taocp([2, 1])))
    assert rs.factoring_visitor(s1, [2, 3]) == sp.factoring_visitor(s2, [2, 3])
    p, q = rs.PartComponent(), sp.PartComponent()
    assert repr(p) == repr(q) and p == rs.PartComponent()
    p.v = 3
    assert p != rs.PartComponent()
    assert rs.part_key(s1[2][:2]) == sp.part_key(s2[2][:2])
    for lib in (rs, sp):
        values = [
            lib.factoring_visitor(state, [2, 3])
            for state in lib.multiset_partitions_taocp([2, 1])
        ]
        assert values == [[12], [4, 3], [6, 2], [2, 2, 3]]


def test_part_component_repr_equality_copy_and_pickle():
    cls = rs.PartComponent
    pc = cls()
    assert repr(pc) == "c:0 u:0 v:0"
    pc.c, pc.u, pc.v = 2, 4, 3
    assert repr(pc) == "c:2 u:4 v:3"
    assert pc == copy.copy(pc) and pc == copy.deepcopy(pc)
    assert pc != object() and cls.__eq__(pc, object()) is False
    with pytest.raises(TypeError):
        hash(pc)
    for protocol in range(6):
        try:
            result = pickle.loads(pickle.dumps(pc, protocol))
        except TypeError as error:
            assert protocol < 2 and "slots" in str(error)
        else:
            assert result == pc and result is not pc


def test_list_visitor_keeps_component_objects():
    payload = []
    state = next(rs.multiset_partitions_taocp([2]))
    output = rs.list_visitor(state, [payload])
    assert output[0][0] is payload and output[0][1] is payload
    assert rs.part_key(state[2][:1]) == (2, 2)


@pytest.mark.parametrize("state", [None, [], [[], 0], [[], 0, [], 1]])
def test_list_visitor_unpack_errors(state):
    results = []
    for lib in (sp, rs):
        with pytest.raises((TypeError, ValueError)) as caught:
            lib.list_visitor(state, [])
        results.append((type(caught.value).__name__, str(caught.value)))
    assert results[0] == results[1]


@pytest.mark.parametrize(
    "name",
    [
        "db_trace",
        "decrement_part",
        "decrement_part_small",
        "decrement_part_large",
        "decrement_part_range",
        "spread_part_multiplicity",
        "top_part",
        "enum_all",
        "enum_small",
        "enum_large",
        "enum_range",
        "count_partitions_slow",
        "count_partitions",
    ],
)
def test_traverser_method_signatures(name):
    assert inspect.signature(
        getattr(rs.MultisetPartitionTraverser, name)
    ) == inspect.signature(getattr(sp.MultisetPartitionTraverser, name))


def test_traverser_copy_and_pickle():
    owner = rs.MultisetPartitionTraverser()
    owner._initialize_enumeration([2, 1])
    deep = copy.deepcopy(owner)
    assert deep.pstack == owner.pstack
    for protocol in range(6):
        try:
            result = pickle.loads(pickle.dumps(owner, protocol))
        except TypeError as error:
            assert protocol < 2 and "slots" in str(error)
            continue
        assert result.pstack == owner.pstack
        assert result.pstack[0] is not owner.pstack[0]
        assert result.count_partitions([2, 1]) == 4


def state_snapshot(state):
    f, lpart, stack = state
    return list(f), lpart, [(ps.c, ps.u, ps.v) for ps in stack]


@pytest.mark.parametrize(
    "method, args",
    [
        ("enum_all", ([],)),
        ("enum_all", ([0],)),
        ("enum_all", ([-1],)),
        ("enum_small", ([1], 0)),
        ("enum_large", ([1], 1)),
        ("enum_range", ([1], 0, 0)),
    ],
)
def test_traverser_boundary_results_and_errors(method, args):
    runs = []
    for lib in (sp, rs):
        owner = lib.MultisetPartitionTraverser()
        try:
            result = list(getattr(owner, method)(*args))
        except (IndexError, ValueError, TypeError, OverflowError) as error:
            runs.append((type(error).__name__, str(error)))
        else:
            runs.append([state_snapshot(state) for state in result])
    assert runs[0] == runs[1]


def aliasing(gen):
    """Which yielded states share their ``f`` and ``pstack`` lists (SymPy
    updates one pair in place), and the final contents seen through them."""
    got = list(gen)
    return (
        [s[0] is got[0][0] and s[2] is got[0][2] for s in got],
        [(s[0][:], s[1], [repr(p) for p in s[2]]) for s in got],
    )


@pytest.mark.parametrize("m", [[2, 1], [3, 2, 1]])
def test_states_share_lists_as_in_sympy(m):
    assert aliasing(rs.multiset_partitions_taocp(m)) == aliasing(
        sp.multiset_partitions_taocp(m)
    )
    assert aliasing(rs.MultisetPartitionTraverser().enum_range(m, 1, 3)) == aliasing(
        sp.MultisetPartitionTraverser().enum_range(m, 1, 3)
    )
