"""``sympy.simplify.fu``: Fu's trigonometric simplification and its rules.

The rules and ``fu`` (with any ``measure``) run in Rust
(``crates/bela-core/src/build/fu.rs``).
"""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify


def _rule(name, rv, max=4, pow=False):
    return _r._fu_rule(name, sympify(rv), int(max), bool(pow))


TR0 = _r._native_function("TR0", _sys.modules[__name__])
TR1 = _r._native_function("TR1", _sys.modules[__name__])
TR2 = _r._native_function("TR2", _sys.modules[__name__])
TR2i = _r._native_function("TR2i", _sys.modules[__name__])
TR3 = _r._native_function("TR3", _sys.modules[__name__])
TR4 = _r._native_function("TR4", _sys.modules[__name__])
TR5 = _r._native_function("TR5", _sys.modules[__name__])
TR6 = _r._native_function("TR6", _sys.modules[__name__])
TR7 = _r._native_function("TR7", _sys.modules[__name__])
TR8 = _r._native_function("TR8", _sys.modules[__name__])
TR9 = _r._native_function("TR9", _sys.modules[__name__])
TR10 = _r._native_function("TR10", _sys.modules[__name__])
TR10i = _r._native_function("TR10i", _sys.modules[__name__])
TR11 = _r._native_function("TR11", _sys.modules[__name__])


def _TR11(rv):
    """TR11 where a half-angle function is on the other side."""
    return _rule("_TR11", rv)


TR12 = _r._native_function("TR12", _sys.modules[__name__])
TR12i = _r._native_function("TR12i", _sys.modules[__name__])
TR13 = _r._native_function("TR13", _sys.modules[__name__])
TRmorrie = _r._native_function("TRmorrie", _sys.modules[__name__])
TR14 = _r._native_function("TR14", _sys.modules[__name__])
TR15 = _r._native_function("TR15", _sys.modules[__name__])
TR16 = _r._native_function("TR16", _sys.modules[__name__])
TR111 = _r._native_function("TR111", _sys.modules[__name__])
TR22 = _r._native_function("TR22", _sys.modules[__name__])
TRpower = _r._native_function("TRpower", _sys.modules[__name__])
L = _r._native_function("L", _sys.modules[__name__])
sincos_to_sum = _r._native_function("sincos_to_sum", _sys.modules[__name__])


def hyper_as_trig(rv):
    """Return an expression containing hyperbolic functions in terms of
    trigonometric functions, and a function to undo it."""
    e, d, reps = _r._hyper_as_trig(sympify(rv))

    def back(x):
        return _r._hyper_as_trig_back(sympify(x), d, reps)

    return e, back


# SymPy's default ``measure``, a lambda as there.
_default_measure = lambda x: (L(x), x.count_ops())


def _TR56(rv, f, g, h, max, pow):
    """Helper for TR5 and TR6 to replace f**2 with h(g**2)."""
    from sympy_bela.ntheory import perfect_power

    def _f(rv):
        if not (rv.is_Pow and rv.base.func == f):
            return rv
        if not rv.exp.is_real:
            return rv
        if (rv.exp < 0) == True:
            return rv
        if (rv.exp > max) == True:
            return rv
        if rv.exp == 1:
            return rv
        if rv.exp == 2:
            return h(g(rv.base.args[0]) ** 2)
        if rv.exp % 2 == 1:
            e = rv.exp // 2
            return f(rv.base.args[0]) * h(g(rv.base.args[0]) ** 2) ** e
        elif rv.exp == 4:
            e = 2
        elif not pow:
            if rv.exp % 2:
                return rv
            e = rv.exp // 2
        else:
            p = perfect_power(rv.exp)
            if not p:
                return rv
            e = rv.exp // 2
        return h(g(rv.base.args[0]) ** 2) ** e

    return _bottom_up(rv, _f)


def _bottom_up(rv, F):
    """``sympy.core.traversal.bottom_up(rv, F)``."""
    args = getattr(rv, "args", None)
    if args:
        new = tuple(_bottom_up(a, F) for a in args)
        if new != args:
            rv = rv.func(*new)
        rv = F(rv)
    return rv


def process_common_addends(rv, do, key2=None, key1=True):
    """Apply ``do`` to addends of ``rv`` that (if ``key1=True``) share at
    least a common absolute value of their coefficient and the value of
    ``key2`` when applied to the argument."""
    from collections import defaultdict

    from sympy_bela.core import Add, S

    absc = defaultdict(list)
    if key1:
        for a in rv.args:
            c, a = a.as_coeff_Mul()
            if c < 0:
                c = -c
                a = -a
            absc[(c, key2(a) if key2 else 1)].append(a)
    elif key2:
        for a in rv.args:
            absc[(S.One, key2(a))].append(a)
    else:
        raise ValueError("must have at least one key")
    args = []
    hit = False
    for k in absc:
        v = absc[k]
        c, _ = k
        if len(v) > 1:
            e = Add(*v, evaluate=False)
            new = do(e)
            if new != e:
                e = new
                hit = True
            args.append(c * e)
        else:
            args.append(c * v[0])
    if hit:
        rv = Add(*args)
    return rv


trig_split = _r._native_function("trig_split", _sys.modules[__name__])
as_f_sign_1 = _r._native_function("as_f_sign_1", _sys.modules[__name__])


def _osborne(e, d):
    """Replace all hyperbolic functions with trig functions using the
    Osborne rule."""
    return _r._osborne(sympify(e), sympify(d), False)


def _osbornei(e, d):
    """Replace all trig functions with hyperbolic functions using the
    Osborne rule."""
    return _r._osborne(sympify(e), sympify(d), True)


def _identity(x):
    return x


CTR1 = [(TR5, TR0), (TR6, TR0), _identity]
CTR2 = (TR11, [(TR5, TR0), (TR6, TR0), TR0])
CTR3 = [(TRmorrie, TR8, TR0), (TRmorrie, TR8, TR10i, TR0), _identity]
CTR4 = [(TR4, TR10i), _identity]
RL1 = (TR4, TR3, TR4, TR12, TR4, TR13, TR4, TR0)
RL2 = [
    (TR4, TR3, TR10, TR4, TR3, TR11),
    (TR5, TR7, TR11, TR4),
    (CTR3, CTR1, TR9, CTR2, TR4, TR9, TR9, CTR4),
    _identity,
]


fu = _r._native_function("fu", _sys.modules[__name__])


fufuncs = [
    "TR0",
    "TR1",
    "TR2",
    "TR3",
    "TR4",
    "TR5",
    "TR6",
    "TR7",
    "TR8",
    "TR9",
    "TR10",
    "TR10i",
    "TR11",
    "TR12",
    "TR13",
    "L",
    "TR2i",
    "TRmorrie",
    "TR12i",
    "TR14",
    "TR15",
    "TR16",
    "TR111",
    "TR22",
]
FU = {k: globals()[k] for k in fufuncs}
