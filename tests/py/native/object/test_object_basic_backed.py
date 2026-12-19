"""Basic-backed classes (`Layout::BasicBacked`): instance identity and
per-instance state separate from the interned node. Quaternion's
`_real_field`/`_norm` and `set_norm`, against live SymPy."""

import copy
import pickle
import weakref

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def observe(m, script):
    try:
        return ("ok", script(m))
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def same(script):
    assert observe(sympy_bela, script) == observe(sympy, script)


def test_per_instance_state_beside_one_node():
    def script(m):
        q, r = m.Quaternion(1, 2, 3, 4), m.Quaternion(1, 2, 3, 4)
        q.set_norm(30**0.5)
        return [
            sorted(vars(q).items(), key=str),
            sorted(vars(r).items(), key=str),
            q is r,
            q == r,
            hash(q) == hash(r),
            str(q.norm()),
            str(r.norm()),
            len({q, r}),
        ]

    same(script)


def test_set_norm_follows_sympy():
    for norm in [None, 2, -1, 5, "x", 30**0.5]:

        def script(m, norm=norm):
            q = m.Quaternion(1, 2, 3, 4)
            q.set_norm(norm)
            return [str(q._norm), type(q._norm).__name__]

        same(script)


def test_symbolic_and_constructor_norms():
    def script(m):
        x = m.Symbol("x")
        q = m.Quaternion(x, 1, 0, 0, norm=1)
        r = m.Quaternion(x, 1, 0, 0, real_field=False)
        q.set_norm(None)
        return [str(q.norm()), r.real_field, sorted(vars(r).items(), key=str)]

    same(script)


def test_copies_pickle_and_subclasses():
    def script(m):
        q = m.Quaternion(1, 2, 3, 4, norm=30**0.5)
        out = [sorted(vars(copy.copy(q)).items(), key=str), copy.deepcopy(q) == q]
        out.append(sorted(vars(pickle.loads(pickle.dumps(q))).items(), key=str))

        class Sub(m.Quaternion):
            pass

        s = Sub(1, 2, 3, 4)
        s.set_norm(30**0.5)
        out += [type(s).__name__, str(s._norm), s == q]
        return out

    same(script)


@pytest.mark.parametrize("peer_first", [True, False])
def test_a_reachable_equal_node_does_not_pin_another_objects_cycle(
    peer_first, collect_young
):
    class Probe(sympy_bela.Basic):
        pass

    if peer_first:
        peer, value = Probe(), Probe()
    else:
        value, peer = Probe(), Probe()
    assert peer == value and peer is not value
    peer.payload = "still live"
    value.payload = [value]
    ref = weakref.ref(value)
    del value
    collect_young()
    assert ref() is None
    assert peer.payload == "still live"
