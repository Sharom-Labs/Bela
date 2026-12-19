"""`cse` and its idioms through the shared native table give SymPy's
results, result types and errors: matrices of every class, `symbols`
drawn lazily from host iterators, host optimizations and `postprocess`,
`list=False` containers."""

import pytest
from compat_imports import import_compat


def run(mod):
    S = import_compat(mod)
    cm = __import__(f"{mod}.simplify.cse_main", fromlist=["cse"])
    opts = __import__(f"{mod}.simplify.cse_opts", fromlist=["sub_pre"])
    it = __import__(f"{mod}.utilities.iterables", fromlist=["numbered_symbols"])
    cse = cm.cse
    x, y, z, w = S.symbols("x y z w")
    e1 = (x + y) ** 2 + S.sin(x + y)
    M = S.Matrix([[x + y, (x + y) ** 2], [z, S.sin(x + y)]])
    out = []

    def t(label, fn):
        try:
            r = fn()
            out.append((label, repr(r) + " " + type(r).__name__))
        except Exception as e:  # noqa: BLE001 - every error is compared
            out.append((label, type(e).__name__ + ": " + str(e)))

    t(1, lambda: cse(e1))
    t(2, lambda: cse(e1, symbols=it.numbered_symbols("t")))
    t(3, lambda: cse(e1, symbols=S.symbols("a b c")))
    t(4, lambda: cse(e1, symbols=iter([S.Symbol("q")])))
    t(5, lambda: cse(e1, symbols=(s for s in [S.Dummy("d")])))
    t(6, lambda: cse(e1, symbols=[x + 1]))
    t(7, lambda: cse(M))
    t(8, lambda: cse(S.ImmutableMatrix(M)))
    t(9, lambda: cse(S.SparseMatrix(M)))
    t(10, lambda: cse(S.ImmutableSparseMatrix(M)))
    t(11, lambda: [type(r).__name__ for r in cse([M, S.ImmutableMatrix(M)])[1]])
    t(12, lambda: cse(e1, optimizations="basic"))
    t(13, lambda: cse(e1, optimizations=cm.basic_optimizations))
    t(14, lambda: cse(e1, optimizations=[(opts.sub_pre, opts.sub_post)]))
    t(15, lambda: cse(e1, optimizations=[(lambda e: e, None)]))
    t(16, lambda: cse(e1, optimizations=[(lambda e: e,)]))
    t(17, lambda: cse(e1, postprocess=cm.cse_separate))
    t(18, lambda: cse([S.Eq(w, x + y), e1], postprocess=cm.cse_separate))
    t(19, lambda: cse(e1, postprocess=cm.cse_release_variables))
    t(20, lambda: cse(e1, postprocess=lambda r, e: (len(r), len(e))))
    t(21, lambda: cse({e1}, list=False))
    t(22, lambda: cse({x: e1, y: x + y}, list=False))
    t(23, lambda: cse("(x+y)**2 + sin(x+y)", list=False))
    t(24, lambda: cse(2.5))
    t(25, lambda: cse(True))
    t(26, lambda: cse(S.Tuple(e1, x + y)))
    t(27, lambda: cse([x * y, M]))
    t(28, lambda: cse(e1, ignore=None))
    t(29, lambda: cse(e1, order=None))
    t(30, lambda: cm.preprocess_for_cse(x - y, "basic"))
    t(31, lambda: cm.cse_release_variables(*cse([(x + y) ** 2 + z, S.sin(x + y)])))
    t(32, lambda: cm.cse_release_variables([(x, y + 1)], [S.Matrix([[x]])]))
    t(33, lambda: cse(e1, symbols=5))
    return out


_SYMPY = dict(run("sympy"))
_BELA = dict(run("sympy_bela"))


@pytest.mark.parametrize("label", sorted(_SYMPY))
def test_matches_sympy(label):
    assert _BELA[label] == _SYMPY[label]
