"""Rewrite strategies against SymPy's ``sympy.strategies``: the generic
combinators, the rules on one node, the traversals (with ``basic_fns``
and ``expr_fns``), strategic trees and the branching strategies. Each case
runs against both packages; results are compared by ``srepr`` (in order,
for the branching ones, which are lazy and must yield in SymPy's order)."""

import importlib
import io

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def lib(pkg):
    """The strategies modules and core names of `pkg`."""
    name = pkg.__name__
    mods = ["core", "rl", "traverse", "tree", "tools", "util", "branch", "branch.core"]
    ns = {
        m.replace(".", "_"): importlib.import_module(f"{name}.strategies.{m}")
        for m in mods
    }
    ns["bt"] = importlib.import_module(f"{name}.strategies.branch.traverse")
    ns["btools"] = importlib.import_module(f"{name}.strategies.branch.tools")
    for n in ("Basic", "S", "Add", "Mul", "Symbol", "Integer", "srepr", "sin"):
        ns[n] = getattr(pkg, n)
    ns["x"], ns["y"], ns["z"] = pkg.symbols("x y z")
    return ns


def posdec(x):
    return x - 1 if x > 0 else x


def inc(x):
    return x + 1


def dec(x):
    return x - 1


def branch5(x):
    if 0 < x < 5:
        yield x - 1
    elif 5 < x < 10:
        yield x + 1
    elif x == 5:
        yield x + 1
        yield x - 1
    else:
        yield x


def binc(x):
    yield x + 1


def show(ns, v):
    """`v` comparable across the packages."""
    if isinstance(v, (list, tuple)):
        return [show(ns, w) for w in v]
    return ns["srepr"](v) if isinstance(v, ns["Basic"]) else v


def case_core(ns):
    c = ns["core"]
    out = [
        c.exhaust(posdec)(7),
        c.condition(lambda x: x % 2 == 0, posdec)(4),
        c.chain(posdec, inc, inc)(5),
        c.null_safe(lambda x: None)(3),
        c.tryit(lambda x: 1 / 0, ZeroDivisionError)(3),
        c.do_one(lambda x: x, posdec, inc)(5),
        c.switch(lambda x: x % 3, {0: inc, 1: dec})(4),
        c.minimize(inc, dec)(4),
        c.minimize(inc, dec, objective=lambda x: -x)(4),
        c.memoize(posdec)(9),
        c.identity(3),
    ]
    f = io.StringIO()
    c.debug(posdec, f)(5)
    out.append(f.getvalue())
    out.append(c.exhaust(posdec).__name__)
    return out


def case_rl(ns):
    rl, B, S, x, y = ns["rl"], ns["Basic"], ns["S"], ns["x"], ns["y"]
    e = B(S(0), S(1), B(S(2), S(0)), S(0))
    return [
        rl.rm_id(lambda a: a == 0)(e),
        rl.rm_id(lambda a: a == 0)(B(S(0), S(0))),
        rl.flatten(B(S(1), B(S(2), B(S(3))), S(4))),
        rl.unpack(B(S(5))),
        rl.sort(str)(B(S(3), S(1), S(2))),
        rl.distribute(ns["Mul"], ns["Add"])(
            ns["Mul"](2, ns["Add"](x, y), evaluate=False)
        ),
        rl.subs(x, y)(x),
        rl.rebuild(B.__new__(ns["Add"], S(1), S(2), x)),
        rl.glom(
            lambda a: a.as_coeff_Mul()[1],
            lambda a: a.as_coeff_Mul()[0],
            lambda c, a: c * a,
        )(ns["Add"](x, 2 * x, y, evaluate=False)).args.__len__(),
    ]


def zero_symbols(e, ns):
    return ns["S"].Zero if isinstance(e, ns["Symbol"]) else e


def case_traverse(ns):
    t, B, S, x, y, z = ns["traverse"], ns["Basic"], ns["S"], ns["x"], ns["y"], ns["z"]
    e = B(x, y, B(x, z, B(S(1))))

    def zs(v):
        return zero_symbols(v, ns)

    def to_b2(v):
        if v.args and not isinstance(v.args[0], ns["Integer"]):
            return B(*reversed(v.args))
        return v

    expr = x + y**3
    return [
        t.top_down(zs)(e),
        t.bottom_up(zs)(e),
        t.sall(zs)(e),
        t.top_down_once(to_b2)(B(S(1.0), S(2.0), B(S(3), S(4)))),
        t.bottom_up_once(to_b2)(B(S(1), S(2), B(S(3.0), S(4.0)))),
        t.bottom_up(lambda v: v + 1, ns["util"].expr_fns)(expr),
        ns["rl"].rebuild(
            t.bottom_up(lambda v: B.__new__(ns["Add"], v, S(1)), t.basic_fns)(expr)
        ),
        ns["tools"].subs({x: y, y: x, B(z): B(S(7))})(B(x, B(y, B(z)))),
        ns["tools"].canon(
            lambda v: v - 1 if isinstance(v, ns["Integer"]) and v > 0 else v
        )(B(S(3), B(S(2)))),
        ns["tools"].typed({B: ns["rl"].rm_id(lambda a: a == 0)})(B(S(0), S(1))),
    ]


def case_tree(ns):
    tr, c = ns["tree"], ns["core"]
    tree = ([3, 3], [4, 1], 2)
    return [
        tr.treeapply(tree, {list: min, tuple: max}),
        tr.treeapply(tree, {list: lambda *a: sum(a), tuple: max}, leaf=lambda v: v * 2),
        tr.treeapply((inc, [dec, inc]), {list: c.chain, tuple: c.minimize})(5),
        tr.greedy([inc, (dec, dec), [inc, (inc, inc)]], objective=lambda v: -v)(10),
        tr.greedy([inc, dec])(10),
        sorted(tr.allresults([inc, (dec, inc), [dec, dec]])(3)),
        list(tr.allresults((inc, [inc, dec]))(3)),
        tr.brute(([inc, dec], lambda v: v**2), lambda v: -v)(2),
    ]


def case_branch(ns):
    b, bt, B, S = ns["branch_core"], ns["bt"], ns["Basic"], ns["S"]
    log = []
    f = io.StringIO()
    list(b.debug(binc, f)(2))

    def split5(v):
        if v == 5:
            yield v - 1
            yield v + 1

    def ibinc(v):
        if isinstance(v, ns["Integer"]):
            yield v + 1

    def ibranch5(v):
        if isinstance(v, ns["Integer"]):
            yield from branch5(v)

    return [
        list(b.exhaust(branch5)(5)),
        list(b.multiplex(binc, branch5)(5)),
        list(b.condition(lambda v: v % 2 == 0, branch5)(4)),
        list(b.condition(lambda v: v % 2 == 0, branch5)(5)),
        list(b.sfilter(lambda v: v % 2 == 0, lambda n: iter(range(n)))(9)),
        list(b.notempty(lambda v: iter(()))(5)),
        list(b.do_one(lambda v: iter(()), branch5, binc)(5)),
        list(b.chain(branch5, binc, branch5)(5)),
        list(b.chain()(2)),
        list(b.yieldify(inc)(3)),
        list(b.onaction(branch5, lambda r, i, o: log.append((i, o)))(5)),
        log,
        f.getvalue(),
        list(ns["branch"].identity(4)),
        list(bt.top_down(split5)(B(B(S(5), S(5)), S(1), S(5)))),
        list(bt.sall(b.do_one(ibinc, ns["branch"].identity))(B(S(1), B(S(2)), S(3)))),
        list(ns["btools"].canon(ibranch5)(B(S(2), B(S(5), S(3)), S(8)))),
    ]


CASES = [case_core, case_rl, case_traverse, case_tree, case_branch]


@pytest.mark.parametrize("case", CASES, ids=lambda c: c.__name__)
def test_against_sympy(case):
    r, s = lib(sympy_bela), lib(sympy)
    assert show(r, case(r)) == show(s, case(s))


def test_surface():
    import sympy.strategies as ss
    import sympy_bela.sympy.strategies as rs

    for mod in ("", ".branch"):
        sm = importlib.import_module(f"sympy.strategies{mod}")
        rm = importlib.import_module(f"sympy_bela.strategies{mod}")
        missing = [n for n in getattr(sm, "__all__", []) if not hasattr(rm, n)]
        assert not missing, (mod, missing)
    assert rs.rl.unpack is rs.unpack
    assert ss.traverse.basic_fns.keys() == rs.traverse.basic_fns.keys()
