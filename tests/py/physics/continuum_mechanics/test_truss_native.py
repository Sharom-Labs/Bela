"""Truss mutators, errors with partial state, solve, copy and pickle against
SymPy, compared through the public properties."""

import pytest


def freeze(value):
    if isinstance(value, dict):
        return ("dict", [(freeze(k), freeze(v)) for k, v in value.items()])
    if isinstance(value, (tuple, list)):
        return type(value).__name__, [freeze(v) for v in value]
    return type(value).__name__, str(value)


PUBLIC_STATE = (
    "nodes",
    "node_labels",
    "node_positions",
    "members",
    "member_lengths",
    "supports",
    "loads",
    "reaction_loads",
    "internal_forces",
)


def observe(module, action):
    t = module.Truss()
    try:
        result = action(t)
        error = None
    except Exception as exc:  # noqa: BLE001 - compare live exception and partial state
        result = None
        error = type(exc).__name__, str(exc)
    public = {name: getattr(t, name) for name in PUBLIC_STATE}
    return error, freeze(result), freeze(public)


def both(action):
    from sympy.physics.continuum_mechanics import truss as reference
    from sympy_bela.sympy.physics.continuum_mechanics import truss as ours

    assert observe(ours, action) == observe(reference, action)


def nodes(t):
    t.add_node(("A", 0, 0), ("B", 3, 0), ("C", 2, 2))


def test_state_mutators():
    def run(t):
        nodes(t)
        t.add_member(("AB", "A", "B"), ("AC", "A", "C"))
        t.change_member_label(("AC", "BC"))
        t.remove_member("BC")
        t.apply_load(("C", 5, 90), ("C", 2, 0))
        t.apply_support(("A", "pinned"), ("B", "roller"))
        t.apply_support(("A", "roller"), ("B", "pinned"))
        t.remove_support("A", "B")
        t.remove_load(("C", 5, 90), ("C", 2, 0))
        t.change_node_label(("C", "D"))
        t.remove_node("D")
        return t.nodes, t.members, t.loads, t.node_labels

    both(run)


@pytest.mark.parametrize(
    "action",
    [
        lambda t: t.add_node(("A", 1, 1), ("A", 2, 2)),
        lambda t: t.add_node(("A", 1, 1), ("B", 1, 1)),
        lambda t: t.add_node(("A", 1)),
        lambda t: t.remove_node("missing"),
        lambda t: t.add_member(("M", "A", "B")),
        lambda t: t.remove_member("missing"),
        lambda t: t.apply_support(("missing", "pinned")),
        lambda t: t.remove_support("missing"),
        lambda t: t.remove_load(("missing", 1, 90)),
        lambda t: t.change_member_label(("missing", "new")),
        lambda t: t.change_node_label(("missing", "new")),
        lambda t: t.solve(),
    ],
)
def test_errors_and_partial_mutations(action):
    both(action)


@pytest.mark.parametrize("support", ["pinned", "roller"])
def test_relabel_support_preserves_source_error_and_partial_state(support):
    def run(t):
        nodes(t)
        t.apply_support(("A", support))
        t.change_node_label(("A", "D"))

    both(run)


def test_solve():
    def run(t):
        t.add_node(
            ("node_1", 0, 0), ("node_2", 6, 0), ("node_3", 2, 2), ("node_4", 2, 0)
        )
        t.add_member(
            ("member_1", "node_1", "node_4"),
            ("member_2", "node_2", "node_4"),
            ("member_3", "node_1", "node_3"),
            ("member_4", "node_2", "node_3"),
            ("member_5", "node_3", "node_4"),
        )
        t.apply_load(("node_4", 10, 270))
        t.apply_support(("node_1", "pinned"), ("node_2", "roller"))
        t.solve()
        return t.reaction_loads, t.internal_forces

    both(run)


@pytest.mark.parametrize("protocol", range(6))
def test_copy_deepcopy_pickle_and_direct_state(protocol):
    import copy
    import pickle

    def run(t):
        nodes(t)
        t.add_member(("AB", "A", "B"))
        t.marker = t.members
        shallow, deep = copy.copy(t), copy.deepcopy(t)
        assert shallow.members is t.members
        assert deep.members is not t.members
        assert deep.marker is deep.members
        restored = pickle.loads(pickle.dumps(t, protocol=protocol))
        assert restored.marker is restored.members
        return (
            (shallow.nodes, shallow.members),
            (deep.nodes, deep.members),
            (restored.nodes, restored.members, restored.loads),
        )

    both(run)
