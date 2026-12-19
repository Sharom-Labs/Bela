"""Object-L layouts: namedtuple-backed classes (`Layout::TupleSubclass`,
contract A7.3c, G17) with `sympy.physics.mechanics.loads.LoadBase` as the
proof class, side by side with live SymPy; C-created instances exported as
real namedtuple subclasses; and the G16 follow-up (a natively created Basic
with a mutable raw argument publishes, the argument built first)."""

import copy
import importlib
import pickle

import pytest

reference = importlib.import_module("sympy.physics.mechanics.loads")
ours = importlib.import_module("sympy_bela.physics.mechanics.loads")


def run(script):
    out = []
    for m in (ours, reference):
        try:
            out.append(("ok", script(m)))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out.append((type(e).__name__, str(e)))
    assert out[0] == out[1]
    return out[0]


@pytest.mark.parametrize(
    "script",
    [
        lambda m: m.LoadBase(1, 2),
        lambda m: m.LoadBase(1),
        lambda m: m.LoadBase(),
        lambda m: m.LoadBase(1, 2, 3),
        lambda m: m.LoadBase(1, vector=2, x=3),
        lambda m: m.LoadBase(location=1, vector=2),
        lambda m: m.LoadBase(1, 2) + 1,
        lambda m: 1 + m.LoadBase(1, 2),
        lambda m: m.LoadBase(1, 2) * None,
        lambda m: None * m.LoadBase(1, 2),
        lambda m: m.LoadBase.__radd__ is m.LoadBase.__add__,
        lambda m: m.LoadBase.__rmul__ is m.LoadBase.__mul__,
    ],
)
def test_construction_and_operators(script):
    out = run(lambda m: repr(script(m)))
    assert out[0] in ("ok", "TypeError")


def test_namedtuple_behaviour():
    def script(m):
        p = m.LoadBase(1, 2)
        r = [repr(p), p.location, p.vector, p[0], p[-1], len(p), 2 in p]
        r += [p == (1, 2), hash(p) == hash((1, 2)), {p: 1}[(1, 2)]]
        r += [m.LoadBase._fields, p._asdict(), repr(p._replace(vector=5))]
        r += [repr(m.LoadBase._make([3, 4])), p.count(1), p.index(2), vars(p)]
        r += [p.__getnewargs__(), isinstance(p, tuple)]
        for f in (lambda: setattr(p, "location", 3), lambda: p.__setitem__(0, 1)):
            try:
                f()
            except Exception as e:  # noqa: BLE001
                r.append((type(e).__name__, str(e)))
        p.extra = 1
        r.append(vars(p))
        return r

    run(script)


def test_copies_and_pickles():
    def script(m):
        p = m.LoadBase(1, [2])
        p.extra = {"k": 1}
        r = []
        for q in (copy.copy(p), copy.deepcopy(p)):
            r += [repr(q), vars(q), q[1] is p[1], q.extra is p.extra]
        for proto in range(6):
            q = pickle.loads(pickle.dumps(m.LoadBase(1, 2), proto))
            r.append((proto, repr(q), type(q).__name__))
        return r

    run(script)


def test_subclass_overrides():
    def script(m):
        class Child(m.LoadBase):
            def __add__(self, other):
                return "child"

        c = Child(1, 2)
        return [
            c + 1,
            repr(c),
            c * 1 if False else None,
            type(c._replace(location=0)).__name__,
        ]

    run(script)
    # The subclass's own `__mul__` lookup still reaches the table method.
    with pytest.raises(TypeError, match="'Child' and 'int'"):
        type("Child", (ours.LoadBase,), {})(1, 2) * 1
