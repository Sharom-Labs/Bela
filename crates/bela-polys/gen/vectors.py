# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Generate golden test vectors for bela-polys from SymPy's dense polys.

Each line is `op dom u arg... => result`. Values contain no spaces: a list
is `[a,b]`, a tuple `(a;b)`, a dict `{k:v,...}` in insertion order, a bool
`T` or `F`, a coefficient `5` or `2/3`, and `-inf` is SymPy's -oo degree.
A result of `err:Name` means SymPy raised that exception.

    uv run crates/bela-polys/gen/vectors.py --out crates/bela-polys/tests/data/vectors.txt

Without --out the vectors go to stdout; an optional bare number is the round count.
"""

# The lambdas passed to `run` are called at once, so late binding is harmless.
# ruff: noqa: B023

import random
import sys

import sympy
from sympy.external.gmpy import GROUND_TYPES
from sympy.polys import densearith as A
from sympy.polys import densebasic as B
from sympy.polys import densetools as T
from sympy.polys import euclidtools as E
from sympy.polys import factortools as F
from sympy.polys import galoistools as G
from sympy.polys import orthopolys as O
from sympy.polys import sqfreetools as S
from sympy.polys.domains import CC, QQ, RR, ZZ, ComplexField, RealField
from sympy.polys.domains.gaussiandomains import QQ_I, ZZ_I, GaussianElement
from sympy.polys.fields import FracElement
from sympy.polys.rings import PolyElement, ring

assert GROUND_TYPES == "python", "vectors must come from the python ground types"

DOMS = {"ZZ": ZZ, "QQ": QQ}


def enc(x):
    if hasattr(x, "_mpf_"):
        return "r" + "_".join(str(v) for v in x._mpf_)
    if hasattr(x, "_mpc_"):
        re, im = x._mpc_
        return "(r" + "_".join(map(str, re)) + ";r" + "_".join(map(str, im)) + ")"
    if isinstance(x, GaussianElement):
        return "(" + enc(x.x) + ";" + enc(x.y) + ")"
    if isinstance(x, FracElement):
        return "(" + enc(x.numer) + ";" + enc(x.denom) + ")"
    if isinstance(x, PolyElement):
        return "{" + ",".join(f"{enc(m)}:{enc(c)}" for m, c in x.terms()) + "}"
    if isinstance(x, bool):
        return "T" if x else "F"
    if isinstance(x, list):
        return "[" + ",".join(enc(v) for v in x) + "]"
    if isinstance(x, tuple):
        return "(" + ";".join(enc(v) for v in x) + ")"
    if isinstance(x, dict):
        return "{" + ",".join(f"{enc(k)}:{enc(v)}" for k, v in x.items()) + "}"
    if isinstance(x, float):
        assert x == float("-inf")
        return "-inf"
    return str(x)


def rand_coef(rng, K, big=False):
    if rng.random() < 0.15:
        return K(0)
    hi = 10**30 if big else rng.choice([3, 10, 1000])
    n = rng.randint(-hi, hi)
    if K == QQ and rng.random() < 0.5:
        return QQ(n, rng.randint(1, 12))
    return K(n)


def rand_dmp(rng, u, K, deg=None, big=False):
    if deg is None:
        deg = rng.choice([-1, 0, 1, 1, 2, 2, 3, 4, 6])
    if u == 0:
        f = [rand_coef(rng, K, big) for _ in range(deg + 1)]
        if f and rng.random() < 0.9:
            f[0] = f[0] or K(1)
        return B.dup_strip(f)
    f = [
        rand_dmp(rng, u - 1, K, rng.choice([-1, 0, 1, 2, 3]), big)
        for _ in range(deg + 1)
    ]
    return B.dmp_strip(f, u)


def rand_ground(rng, u, K):
    """A coefficient of `K[X]` at level `u` (a ground element when `u == 0`)."""
    if u == 0:
        return rand_coef(rng, K)
    return rand_dmp(rng, u - 1, K)


def deflatable(rng, u, K):
    f = rand_dmp(rng, u, K)
    m = [rng.choice([1, 1, 2, 3]) for _ in range(u + 1)]
    return B.dmp_inflate(f, m, u, K)


def multi_deflate(polys, u, K):
    """`dmp_multi_deflate`, with the polys as a list whatever SymPy returns."""
    b, polys = B.dmp_multi_deflate(polys, u, K)
    return b, list(polys)


def ordered_resultant_vector(op, dom, u, args, result):
    """Only replace the scalar covered by the pinned odd-degree-swap bug."""
    if op not in ("dup_prs_resultant", "prs_resultant", "resultant"):
        return result
    f, g = args
    m, n = B.dmp_degree(f, u), B.dmp_degree(g, u)
    if m == float("-inf") or not (m < n and m % 2 == n % 2 == 1):
        return result
    if not u and dom not in DOMS:
        # Over other coefficient rings (including inexact ones), keep the
        # pinned descending-order PRS and its rounding; row parity only
        # changes the final sign, not the calculation of the magnitude.
        scalar, prs = result
        return (-scalar, prs) if scalar else result
    k = DOMS[dom]
    ys = sympy.symbols(f"y:{u}")

    def expr(c):
        if not u:
            return k.to_sympy(c)
        return sum(
            k.to_sympy(coef) * sympy.prod(y**e for y, e in zip(ys, powers))
            for powers, coef in B.dmp_to_dict(c, u - 1, k).items()
        )

    rows = [
        [0] * i + [expr(c) for c in poly] + [0] * (copies - i - 1)
        for poly, copies in ((f, n), (g, m))
        for i in range(copies)
    ]
    determinant = sympy.Matrix(rows).det(method="domain-ge")
    if u:
        terms = sympy.Poly(determinant, *ys, domain=k).rep.to_dict()
        scalar = B.dmp_from_dict(terms, u - 1, k)
    else:
        scalar = k.from_sympy(determinant)
    old = result if op == "resultant" else result[0]
    assert scalar == (A.dmp_neg(old, u - 1, k) if u else -old)
    return scalar if op == "resultant" else (scalar, result[1])


def run(op, dom, u, args, fn):
    try:
        value = fn()
    except Exception as e:  # noqa: BLE001 - the exception name is the vector
        res = "err:" + type(e).__name__
    else:
        res = enc(ordered_resultant_vector(op, dom, u, args, value))
    if op not in ("mul", "sqr") and len(res) > 4000:  # coefficient blowup
        return
    print(op, dom, u, *(enc(a) for a in args), "=>", res)


def main():
    args = sys.argv[1:]
    if "--out" in args:  # a shell `>` would re-encode (PowerShell) or add CRLF
        i = args.index("--out")
        sys.stdout = open(args[i + 1], "w", encoding="utf-8", newline="\n")  # noqa: SIM115
        del args[i : i + 2]
    rng = random.Random(1234)
    for _ in range(int(args[0]) if args else 60):
        for dom, K in DOMS.items():
            for u in (0, 1, 2):
                big = rng.random() < 0.05
                f, g = rand_dmp(rng, u, K, big=big), rand_dmp(rng, u, K, big=big)
                c, gr = rand_coef(rng, K), rand_ground(rng, u, K)
                i, n = rng.randint(0, 5), rng.randint(0, 2 if big else 4)
                fg = A.dmp_mul(f, g, u, K)

                # densebasic
                run("lc", dom, u, [f], lambda: B.dmp_LC(f, K))
                run("tc", dom, u, [f], lambda: B.dmp_TC(f, K))
                run("ground_lc", dom, u, [f], lambda: B.dmp_ground_LC(f, u, K))
                run("ground_tc", dom, u, [f], lambda: B.dmp_ground_TC(f, u, K))
                run("true_lt", dom, u, [f], lambda: B.dmp_true_LT(f, u, K))
                run("degree", dom, u, [f], lambda: B.dmp_degree(f, u))
                j = rng.randint(0, u)
                run("degree_in", dom, u, [f, j], lambda: B.dmp_degree_in(f, j, u))
                run("degree_list", dom, u, [f], lambda: B.dmp_degree_list(f, u))
                if u == 0:
                    run("dup_nth", dom, u, [f, n], lambda: B.dup_nth(f, n, K))
                elif not B.dmp_zero_p(f, u):  # SymPy indexes by -oo for zero
                    run("nth", dom, u, [f, n], lambda: B.dmp_nth(f, n, u, K))
                nn = [rng.randint(0, 3) for _ in range(u + 1)]
                run(
                    "ground_nth", dom, u, [f, nn], lambda: B.dmp_ground_nth(f, nn, u, K)
                )
                run("zero_p", dom, u, [f], lambda: B.dmp_zero_p(f, u))
                run("one_p", dom, u, [f], lambda: B.dmp_one_p(f, u, K))
                run("ground_p", dom, u, [f], lambda: B.dmp_ground_p(f, None, u))
                run("ground_p_c", dom, u, [f, c], lambda: B.dmp_ground_p(f, c, u))
                run("negative_p", dom, u, [f], lambda: B.dmp_negative_p(f, u, K))
                run("positive_p", dom, u, [f], lambda: B.dmp_positive_p(f, u, K))
                run("to_dict", dom, u, [f], lambda: B.dmp_to_dict(f, u))
                run(
                    "to_dict_zero",
                    dom,
                    u,
                    [f],
                    lambda: B.dmp_to_dict(f, u, K, zero=True),
                )
                d = list(B.dmp_to_dict(f, u).items())
                rng.shuffle(d)
                d = dict(d)
                run("from_dict", dom, u, [d], lambda: B.dmp_from_dict(d, u, K))
                if u > 0:
                    a, b = sorted(rng.sample(range(u + 1), 2))  # SymPy needs i < j
                    run("swap", dom, u, [f, a, b], lambda: B.dmp_swap(f, a, b, u, K))
                    p = list(range(u + 1))
                    rng.shuffle(p)
                    run("permute", dom, u, [f, p], lambda: B.dmp_permute(f, p, u, K))
                    jj = sorted(rng.sample(range(u + 1), rng.randint(1, u + 1)))
                    run("include", dom, u, [f, jj], lambda: B.dmp_include(f, jj, u, K))
                ll = rng.randint(0, 2)
                run("raise", dom, u, [f, ll], lambda: B.dmp_raise(f, ll, u, K))
                h = deflatable(rng, u, K)
                run("deflate", dom, u, [h], lambda: B.dmp_deflate(h, u, K))
                h2 = B.dmp_inflate(rand_dmp(rng, u, K), [2] * (u + 1), u, K)
                run(
                    "multi_deflate",
                    dom,
                    u,
                    [[h, h2]],
                    lambda: multi_deflate([h, h2], u, K),
                )
                m = [rng.randint(1, 3) for _ in range(u + 1)]
                run("inflate", dom, u, [f, m], lambda: B.dmp_inflate(f, m, u, K))
                e = B.dmp_include(f, [0], u, K) if u > 0 and rng.random() < 0.5 else f
                ue = u + 1 if e is not f else u
                run("exclude", dom, ue, [e], lambda: B.dmp_exclude(e, ue, K))
                t = A.dmp_mul_term(
                    f, B.dmp_one(u - 1, K) if u else K(1), rng.randint(0, 3), u, K
                )
                run("terms_gcd", dom, u, [t], lambda: B.dmp_terms_gcd(t, u, K))
                s0, s1 = sorted([rng.randint(0, 5), rng.randint(0, 5)])
                run("slice", dom, u, [f, s0, s1], lambda: B.dmp_slice(f, s0, s1, u, K))
                run(
                    "slice_in",
                    dom,
                    u,
                    [f, s0, s1, j],
                    lambda: B.dmp_slice_in(f, s0, s1, j, u, K),
                )
                if u == 0:
                    run("reverse", dom, u, [f], lambda: B.dup_reverse(f))
                    run("lshift", dom, u, [f, n], lambda: A.dup_lshift(f, n, K))
                    run("rshift", dom, u, [f, n], lambda: A.dup_rshift(f, n, K))
                if dom == "ZZ":
                    run("convert", dom, u, [f], lambda: B.dmp_convert(f, u, ZZ, QQ))

                # densearith
                run(
                    "add_term",
                    dom,
                    u,
                    [f, gr, i],
                    lambda: A.dmp_add_term(f, gr, i, u, K),
                )
                run(
                    "sub_term",
                    dom,
                    u,
                    [f, gr, i],
                    lambda: A.dmp_sub_term(f, gr, i, u, K),
                )
                run(
                    "mul_term",
                    dom,
                    u,
                    [f, gr, i],
                    lambda: A.dmp_mul_term(f, gr, i, u, K),
                )
                run("add_ground", dom, u, [f, c], lambda: A.dmp_add_ground(f, c, u, K))
                if u or c:  # SymPy negates the list `[]` for a zero `c` at u=0
                    run(
                        "sub_ground",
                        dom,
                        u,
                        [f, c],
                        lambda: A.dmp_sub_ground(f, c, u, K),
                    )
                run("mul_ground", dom, u, [f, c], lambda: A.dmp_mul_ground(f, c, u, K))
                run("quo_ground", dom, u, [f, c], lambda: A.dmp_quo_ground(f, c, u, K))
                run(
                    "exquo_ground",
                    dom,
                    u,
                    [f, c],
                    lambda: A.dmp_exquo_ground(f, c, u, K),
                )
                c3 = K(rng.choice([1, 2, 3, -2]))
                f3 = A.dmp_mul_ground(f, c3, u, K)
                run(
                    "exquo_ground",
                    dom,
                    u,
                    [f3, c3],
                    lambda: A.dmp_exquo_ground(f3, c3, u, K),
                )
                run("neg", dom, u, [f], lambda: A.dmp_neg(f, u, K))
                run("abs", dom, u, [f], lambda: A.dmp_abs(f, u, K))
                run("add", dom, u, [f, g], lambda: A.dmp_add(f, g, u, K))
                run("sub", dom, u, [f, g], lambda: A.dmp_sub(f, g, u, K))
                run("sub", dom, u, [f, f], lambda: A.dmp_sub(f, f, u, K))
                run("mul", dom, u, [f, g], lambda: A.dmp_mul(f, g, u, K))
                run("sqr", dom, u, [f], lambda: A.dmp_sqr(f, u, K))
                run("pow", dom, u, [f, n], lambda: A.dmp_pow(f, n, u, K))
                run("add_mul", dom, u, [f, g, f], lambda: A.dmp_add_mul(f, g, f, u, K))
                run("sub_mul", dom, u, [f, g, f], lambda: A.dmp_sub_mul(f, g, f, u, K))
                for a, b in ((f, g), (fg, g), (A.dmp_add(fg, f, u, K), g)):
                    for op in (
                        "pdiv",
                        "prem",
                        "pquo",
                        "pexquo",
                        "rr_div",
                        "div",
                        "rem",
                        "quo",
                        "exquo",
                    ):
                        if op == "rr_div" and dom == "QQ":  # MPQ % MPQ is a TypeError
                            continue
                        fn = getattr(A, "dmp_" + op)
                        run(op, dom, u, [a, b], lambda: fn(a, b, u, K))
                    if dom == "QQ":
                        run("ff_div", dom, u, [a, b], lambda: A.dmp_ff_div(a, b, u, K))
                run("max_norm", dom, u, [f], lambda: A.dmp_max_norm(f, u, K))
                run("l1_norm", dom, u, [f], lambda: A.dmp_l1_norm(f, u, K))
                run(
                    "l2_norm_squared",
                    dom,
                    u,
                    [f],
                    lambda: A.dmp_l2_norm_squared(f, u, K),
                )
                ps = [
                    rand_dmp(rng, u, K, rng.randint(0, 2))
                    for _ in range(rng.randint(0, 3))
                ]
                run("expand", dom, u, [ps], lambda: A.dmp_expand(ps, u, K))

    # Karatsuba sizes in dup_mul.
    for dom, K in DOMS.items():
        for deg in (99, 100, 150, 257):
            f, g = (
                rand_dmp(rng, 0, K, deg),
                rand_dmp(rng, 0, K, deg + rng.randint(-5, 5)),
            )
            run("mul", dom, 0, [f, g], lambda: A.dmp_mul(f, g, 0, K))
            run("sqr", dom, 0, [f], lambda: A.dmp_sqr(f, 0, K))

    tools(rng)
    euclid(rng)
    sqfree(rng)
    galois(rng)
    factor(rng)
    rings(rng)


def eval_tail_ground(f, a, u, K):
    """`dmp_eval_tail` at a point, with SymPy's `[]` for zero as `0`."""
    r = T.dmp_eval_tail(f, a, u, K)
    return K.zero if r == [] else r


def tools(rng):
    for _ in range(60):
        for dom, K in DOMS.items():
            for u in (0, 1, 2):
                f, g = rand_dmp(rng, u, K), rand_dmp(rng, u, K)
                m, j = rng.randint(0, 3), rng.randint(0, u)
                a = K(rng.randint(-3, 3))
                run("integrate", dom, u, [f, m], lambda: T.dmp_integrate(f, m, u, K))
                run(
                    "integrate_in",
                    dom,
                    u,
                    [f, m, j],
                    lambda: T.dmp_integrate_in(f, m, j, u, K),
                )
                run("diff", dom, u, [f, m], lambda: T.dmp_diff(f, m, u, K))
                run("diff_in", dom, u, [f, m, j], lambda: T.dmp_diff_in(f, m, j, u, K))
                if u == 0:
                    run("dup_eval", dom, u, [f, a], lambda: T.dup_eval(f, a, K))
                    run("real_imag", dom, u, [f], lambda: T.dup_real_imag(f, K))
                    run("mirror", dom, u, [f], lambda: T.dup_mirror(f, K))
                    run("scale", dom, u, [f, a], lambda: T.dup_scale(f, a, K))
                    run("shift", dom, u, [f, a], lambda: T.dup_shift(f, a, K))
                    p, q = rand_dmp(rng, 0, K, 2), rand_dmp(rng, 0, K, 1)
                    run(
                        "transform",
                        dom,
                        u,
                        [f, p, q],
                        lambda: T.dup_transform(f, p, q, K),
                    )
                    h = rand_dmp(rng, 0, K, rng.randint(2, 3))
                    fh = T.dup_compose(rand_dmp(rng, 0, K, rng.randint(1, 3)), h, K)
                    run("decompose", dom, u, [fh], lambda: T.dup_decompose(fh, K))
                    run("decompose", dom, u, [f], lambda: T.dup_decompose(f, K))
                    run(
                        "sign_variations",
                        dom,
                        u,
                        [f],
                        lambda: T.dup_sign_variations(f, K),
                    )
                    n = rng.randint(1, 9)
                    r = f[:-1] + [K(rng.choice([1, -1, 2]))] if f else [K(1)]
                    run("revert", dom, u, [r, n], lambda: T.dup_revert(r, n, K))
                    if dom == "ZZ":
                        pp = K(rng.choice([2, 3, 5, 7, 11, 101]))
                        run("trunc", dom, u, [f, pp], lambda: T.dup_trunc(f, pp, K))
                else:
                    run("eval", dom, u, [f, a], lambda: T.dmp_eval(f, a, u, K))
                    run(
                        "eval_in",
                        dom,
                        u,
                        [f, a, j],
                        lambda: T.dmp_eval_in(f, a, j, u, K),
                    )
                    av = [K(rng.randint(-3, 3)) for _ in range(rng.randint(0, u))]
                    run(
                        "eval_tail",
                        dom,
                        u,
                        [f, av],
                        lambda: T.dmp_eval_tail(f, av, u, K),
                    )
                    run(
                        "diff_eval_in",
                        dom,
                        u,
                        [f, m, a, j],
                        lambda: T.dmp_diff_eval_in(f, m, a, j, u, K),
                    )
                    if dom == "ZZ":
                        pp = rand_dmp(rng, u - 1, K, rng.randint(0, 2))
                        run(
                            "dmp_trunc",
                            dom,
                            u,
                            [f, pp],
                            lambda: T.dmp_trunc(f, pp, u, K),
                        )
                av = [K(rng.randint(-3, 3)) for _ in range(u + 1)]
                run(
                    "eval_tail_ground",
                    dom,
                    u,
                    [f, av],
                    lambda: eval_tail_ground(f, av, u, K),
                )
                if dom == "ZZ":
                    pp = K(rng.choice([2, 3, 5, 7, 11, 101]))
                    run(
                        "ground_trunc",
                        dom,
                        u,
                        [f, pp],
                        lambda: T.dmp_ground_trunc(f, pp, u, K),
                    )
                run("ground_monic", dom, u, [f], lambda: T.dmp_ground_monic(f, u, K))
                run(
                    "ground_content", dom, u, [f], lambda: T.dmp_ground_content(f, u, K)
                )
                run(
                    "ground_primitive",
                    dom,
                    u,
                    [f],
                    lambda: T.dmp_ground_primitive(f, u, K),
                )
                c = K(rng.choice([1, 2, 6, -4]))
                fc, gc = A.dmp_mul_ground(f, c, u, K), A.dmp_mul_ground(g, c, u, K)
                run(
                    "ground_extract",
                    dom,
                    u,
                    [fc, gc],
                    lambda: T.dmp_ground_extract(fc, gc, u, K),
                )
                av = [K(rng.choice([0, 0, 1, -2])) for _ in range(u + 1)]
                run("shift_multi", dom, u, [f, av], lambda: T.dmp_shift(f, av, u, K))
                run("compose", dom, u, [f, g], lambda: T.dmp_compose(f, g, u, K))
                for cv in (False, True):
                    tag = "clear_denoms_c" if cv else "clear_denoms"
                    run(
                        tag,
                        dom,
                        u,
                        [f],
                        lambda: T.dmp_clear_denoms(f, u, K, convert=cv),
                    )


def small_dmp(rng, u, K):
    return rand_dmp(rng, u, K, rng.choice([-1, 0, 1, 1, 2, 2, 3]))


def tiny_dmp(rng, u, K):
    """Degree at most 1 or 2 in every variable, for the slow u=2 resultants."""
    if u == 0:
        return B.dup_strip([K(rng.randint(-3, 3)) for _ in range(rng.randint(0, 2))])
    return B.dmp_strip([tiny_dmp(rng, u - 1, K) for _ in range(rng.randint(1, 3))], u)


def euclid(rng):
    for _ in range(80):
        for dom, K in DOMS.items():
            for u in (0, 1, 2):
                h = small_dmp(rng, u, K)
                p, q = small_dmp(rng, u, K), small_dmp(rng, u, K)
                f, g = A.dmp_mul(p, h, u, K), A.dmp_mul(q, h, u, K)
                for a, b in ((f, g), (p, q)):
                    if u == 0:
                        if dom == "QQ":
                            run(
                                "half_gcdex",
                                dom,
                                u,
                                [a, b],
                                lambda: E.dup_half_gcdex(a, b, K),
                            )
                            run("gcdex", dom, u, [a, b], lambda: E.dup_gcdex(a, b, K))
                            run("invert", dom, u, [a, b], lambda: E.dup_invert(a, b, K))
                            run(
                                "euclidean_prs",
                                dom,
                                u,
                                [a, b],
                                lambda: E.dup_euclidean_prs(a, b, K),
                            )
                        else:
                            run(
                                "primitive_prs",
                                dom,
                                u,
                                [a, b],
                                lambda: E.dup_primitive_prs(a, b, K),
                            )
                        run(
                            "dup_subres",
                            dom,
                            u,
                            [a, b],
                            lambda: E.dup_inner_subresultants(a, b, K),
                        )
                        run(
                            "dup_prs_resultant",
                            dom,
                            u,
                            [a, b],
                            lambda: E.dup_prs_resultant(a, b, K),
                        )
                        run(
                            "dup_discriminant",
                            dom,
                            u,
                            [a],
                            lambda: E.dup_discriminant(a, K),
                        )
                    else:
                        ra, rb = (
                            (tiny_dmp(rng, u, K), tiny_dmp(rng, u, K))
                            if u == 2
                            else (a, b)
                        )
                        run(
                            "subres",
                            dom,
                            u,
                            [ra, rb],
                            lambda: E.dmp_inner_subresultants(ra, rb, u, K),
                        )
                        run(
                            "prs_resultant",
                            dom,
                            u,
                            [ra, rb],
                            lambda: E.dmp_prs_resultant(ra, rb, u, K),
                        )
                        run(
                            "resultant",
                            dom,
                            u,
                            [ra, rb],
                            lambda: E.dmp_resultant(ra, rb, u, K),
                        )
                        run(
                            "discriminant",
                            dom,
                            u,
                            [ra],
                            lambda: E.dmp_discriminant(ra, u, K),
                        )
                        run("content", dom, u, [a], lambda: E.dmp_content(a, u, K))
                        run("primitive", dom, u, [a], lambda: E.dmp_primitive(a, u, K))
                    # The PRS gcds are slow at u=2 (SymPy takes seconds), so use
                    # small inputs there, with a common factor.
                    if u == 2:
                        th = tiny_dmp(rng, u, K)
                        pa = A.dmp_mul(tiny_dmp(rng, u, K), th, u, K)
                        pb = A.dmp_mul(tiny_dmp(rng, u, K), th, u, K)
                    else:
                        pa, pb = a, b
                    if dom == "ZZ":
                        run(
                            "rr_prs_gcd",
                            dom,
                            u,
                            [pa, pb],
                            lambda: E.dmp_rr_prs_gcd(pa, pb, u, K),
                        )
                        run(
                            "zz_heu_gcd",
                            dom,
                            u,
                            [a, b],
                            lambda: E.dmp_zz_heu_gcd(a, b, u, K),
                        )
                    else:
                        run(
                            "ff_prs_gcd",
                            dom,
                            u,
                            [pa, pb],
                            lambda: E.dmp_ff_prs_gcd(pa, pb, u, K),
                        )
                        # dmp_qq_heu_gcd lacks the u == 0 dispatch (TypeError in SymPy)
                        qq_heu = (
                            E.dmp_qq_heu_gcd
                            if u
                            else lambda a, b, _, K: E.dup_qq_heu_gcd(a, b, K)
                        )
                        run("qq_heu_gcd", dom, u, [a, b], lambda: qq_heu(a, b, u, K))
                    run(
                        "inner_gcd", dom, u, [a, b], lambda: E.dmp_inner_gcd(a, b, u, K)
                    )
                    run("lcm", dom, u, [a, b], lambda: E.dmp_lcm(a, b, u, K))
                    run("cancel", dom, u, [a, b], lambda: E.dmp_cancel(a, b, u, K))
                    run(
                        "cancel_parts",
                        dom,
                        u,
                        [a, b],
                        lambda: E.dmp_cancel(a, b, u, K, include=False),
                    )


def sqfree(rng):
    for _ in range(60):
        for dom, K in DOMS.items():
            for u in (0, 1, 2):
                mk = tiny_dmp if u == 2 else small_dmp
                f = B.dmp_one(u, K)
                for _ in range(rng.randint(0, 3)):
                    f = A.dmp_mul(
                        f, A.dmp_pow(mk(rng, u, K), rng.randint(1, 3), u, K), u, K
                    )
                f = A.dmp_mul_ground(f, K(rng.choice([1, -1, 2, -6])), u, K)
                for a in (f, mk(rng, u, K)):
                    run("sqf_p", dom, u, [a], lambda: S.dmp_sqf_p(a, u, K))
                    run("sqf_part", dom, u, [a], lambda: S.dmp_sqf_part(a, u, K))
                    run("sqf_list", dom, u, [a], lambda: S.dmp_sqf_list(a, u, K))
                    run(
                        "sqf_list_all",
                        dom,
                        u,
                        [a],
                        lambda: S.dmp_sqf_list(a, u, K, all=True),
                    )
                    run(
                        "sqf_list_include",
                        dom,
                        u,
                        [a],
                        lambda: S.dmp_sqf_list_include(a, u, K),
                    )
                    if u == 0:
                        run("gff_list", dom, u, [a], lambda: S.dup_gff_list(a, K))
                if u == 0:
                    # A rising-factorial product, so the gff is nontrivial.
                    g = B.dup_strip([K(1), K(rng.randint(-3, 3))])
                    ff = B.dup_strip([K(1)])
                    for j in range(rng.randint(1, 4)):
                        ff = A.dup_mul(ff, T.dup_shift(g, K(-j), K), K)
                    ff = A.dup_mul(
                        ff, A.dup_mul(g, T.dup_shift(g, K(rng.randint(-5, 5)), K), K), K
                    )
                    run("gff_list", dom, u, [ff], lambda: S.dup_gff_list(ff, K))


def rand_gf(rng, p, deg=None, monic=False):
    if deg is None:
        deg = rng.choice([-1, 0, 1, 2, 3, 4, 5, 6, 8])
    f = [ZZ(rng.randrange(p)) for _ in range(deg + 1)]
    if f and (monic or rng.random() < 0.8):
        f[0] = ZZ(1) if monic else (f[0] or ZZ(1))
    return G.gf_strip(f)


def galois(rng):
    gf_ops = {
        "gf_add": G.gf_add,
        "gf_sub": G.gf_sub,
        "gf_mul": G.gf_mul,
        "gf_div": G.gf_div,
        "gf_rem": G.gf_rem,
        "gf_quo": G.gf_quo,
        "gf_exquo": G.gf_exquo,
        "gf_gcd": G.gf_gcd,
        "gf_lcm": G.gf_lcm,
        "gf_cofactors": G.gf_cofactors,
        "gf_gcdex": G.gf_gcdex,
        "gf_compose": G.gf_compose,
    }
    unary = {
        "gf_neg": G.gf_neg,
        "gf_sqr": G.gf_sqr,
        "gf_monic": G.gf_monic,
        "gf_diff": G.gf_diff,
        "gf_sqf_p": G.gf_sqf_p,
        "gf_sqf_part": G.gf_sqf_part,
        "gf_sqf_list": G.gf_sqf_list,
        "gf_irred_p_ben_or": G.gf_irred_p_ben_or,
        "gf_irred_p_rabin": G.gf_irred_p_rabin,
        "gf_frobenius_monomial_base": G.gf_frobenius_monomial_base,
        "gf_factor": G.gf_factor,
    }
    for _ in range(40):
        for p in (2, 3, 5, 7, 11, 13, 101, 65537, 2147483647):
            P = ZZ(p)
            f, g = rand_gf(rng, p), rand_gf(rng, p)
            h = rand_gf(rng, p, rng.randint(1, 3))
            fh, gh = G.gf_mul(f, h, P, ZZ), G.gf_mul(g, h, P, ZZ)
            a, n = ZZ(rng.randrange(p)), rng.randint(0, 6)
            for name, fn in gf_ops.items():
                for x, y in ((f, g), (fh, gh)):
                    run(name, "ZZ", 0, [P, x, y], lambda: fn(x, y, P, ZZ))
            for name, fn in unary.items():
                for x in (f, fh):
                    if x or name != "gf_frobenius_monomial_base":  # IndexError on []
                        run(name, "ZZ", 0, [P, x], lambda: fn(x, P, ZZ))
            run("gf_int", "ZZ", 0, [P, a], lambda: G.gf_int(a, P))
            ints = [ZZ(rng.randint(-3 * p, 3 * p)) for _ in range(rng.randint(0, 5))]
            run(
                "gf_from_int_poly",
                "ZZ",
                0,
                [P, ints],
                lambda: G.gf_from_int_poly(ints, P),
            )
            run("gf_to_int_poly", "ZZ", 0, [P, f], lambda: G.gf_to_int_poly(f, P))
            run("gf_to_dict", "ZZ", 0, [P, f], lambda: G.gf_to_dict(f, P))
            run(
                "gf_add_ground",
                "ZZ",
                0,
                [P, f, a],
                lambda: G.gf_add_ground(f, a, P, ZZ),
            )
            run(
                "gf_sub_ground",
                "ZZ",
                0,
                [P, f, a],
                lambda: G.gf_sub_ground(f, a, P, ZZ),
            )
            run(
                "gf_mul_ground",
                "ZZ",
                0,
                [P, f, a],
                lambda: G.gf_mul_ground(f, a, P, ZZ),
            )
            run(
                "gf_quo_ground",
                "ZZ",
                0,
                [P, f, a],
                lambda: G.gf_quo_ground(f, a, P, ZZ),
            )
            run("gf_lshift", "ZZ", 0, [P, f, n], lambda: G.gf_lshift(f, n, ZZ))
            run("gf_rshift", "ZZ", 0, [P, f, n], lambda: G.gf_rshift(f, n, ZZ))
            run("gf_pow", "ZZ", 0, [P, f, n], lambda: G.gf_pow(f, n, P, ZZ))
            m = rand_gf(rng, p, rng.randint(1, 5))
            e = ZZ(rng.choice([0, 1, 2, 3, 7, p, p * p + 1]))
            run(
                "gf_pow_mod",
                "ZZ",
                0,
                [P, f, e, m],
                lambda: G.gf_pow_mod(f, e, m, P, ZZ),
            )
            run("gf_eval", "ZZ", 0, [P, f, a], lambda: G.gf_eval(f, a, P, ZZ))
            run(
                "gf_compose_mod",
                "ZZ",
                0,
                [P, f, g, m],
                lambda: G.gf_compose_mod(f, g, m, P, ZZ),
            )
            mm = rand_gf(rng, p, rng.randint(2, 5), monic=True)
            b = G.gf_frobenius_monomial_base(mm, P, ZZ)
            run(
                "gf_frobenius_map",
                "ZZ",
                0,
                [P, f, mm],
                lambda: G.gf_frobenius_map(f, mm, b, P, ZZ),
            )
            c = rand_gf(rng, p, 2)
            run(
                "gf_trace_map",
                "ZZ",
                0,
                [P, f, g, c, n, mm],
                lambda: G.gf_trace_map(f, g, c, n, mm, P, ZZ),
            )
            # factoring: square-free monic inputs, from products of random factors
            sq = G.gf_sqf_part(
                G.gf_mul(
                    rand_gf(rng, p, rng.randint(1, 4), True),
                    rand_gf(rng, p, rng.randint(1, 6), True),
                    P,
                    ZZ,
                ),
                P,
                ZZ,
            )
            if p <= 13:
                run("gf_qmatrix", "ZZ", 0, [P, sq], lambda: G.gf_Qmatrix(sq, P, ZZ))
                run("gf_berlekamp", "ZZ", 0, [P, sq], lambda: G.gf_berlekamp(sq, P, ZZ))
            run(
                "gf_ddf_zassenhaus",
                "ZZ",
                0,
                [P, sq],
                lambda: G.gf_ddf_zassenhaus(sq, P, ZZ),
            )
            run("gf_ddf_shoup", "ZZ", 0, [P, sq], lambda: G.gf_ddf_shoup(sq, P, ZZ))
            for fac, d in G.gf_ddf_zassenhaus(sq, P, ZZ):
                run(
                    "gf_edf_zassenhaus",
                    "ZZ",
                    0,
                    [P, fac, d],
                    lambda: G.gf_edf_zassenhaus(fac, d, P, ZZ),
                )
                run(
                    "gf_edf_shoup",
                    "ZZ",
                    0,
                    [P, fac, d],
                    lambda: G.gf_edf_shoup(fac, d, P, ZZ),
                )
            for meth in ("berlekamp", "zassenhaus", "shoup"):
                if meth == "berlekamp" and p > 13:
                    continue
                run(
                    "gf_factor_sqf_" + meth,
                    "ZZ",
                    0,
                    [P, sq],
                    lambda: G.gf_factor_sqf(sq, P, ZZ, method=meth),
                )
            big = G.gf_mul(
                G.gf_pow(rand_gf(rng, p, 2, True), rng.randint(1, 3), P, ZZ),
                G.gf_pow(
                    rand_gf(rng, p, 1, True), rng.randint(1, min(p, 7) + 1), P, ZZ
                ),
                P,
                ZZ,
            )
            run("gf_factor", "ZZ", 0, [P, big], lambda: G.gf_factor(big, P, ZZ))
            run("gf_sqf_list", "ZZ", 0, [P, big], lambda: G.gf_sqf_list(big, P, ZZ))
    us = [ZZ(rng.randint(0, 100)) for _ in range(3)]
    for ms in (
        [ZZ(3), ZZ(5), ZZ(7)],
        [ZZ(11), ZZ(13), ZZ(17)],
        [ZZ(101), ZZ(65537), ZZ(2147483647)],
    ):
        run("gf_crt", "ZZ", 0, [us, ms], lambda: G.gf_crt(us, ms, ZZ))


def factor_input(rng, u, K, big=False):
    f = B.dmp_ground(K(rng.choice([1, 1, -1, 2, -6, 12])), u)
    for _ in range(rng.randint(1, 3 if u else 4)):
        g = (
            tiny_dmp(rng, u, K)
            if u == 2
            else rand_dmp(rng, u, K, rng.randint(1, 3), big=big)
        )
        f = A.dmp_mul(f, A.dmp_pow(g, rng.choice([1, 1, 1, 2, 3]), u, K), u, K)
    return f


def factor(rng):
    for _ in range(50):
        for dom, K in DOMS.items():
            for u in (0, 1, 2):
                for big in (False, True) if u < 2 else (False,):
                    f = factor_input(rng, u, K, big)
                    run("factor_list", dom, u, [f], lambda: F.dmp_factor_list(f, u, K))
                    run(
                        "factor_list_include",
                        dom,
                        u,
                        [f],
                        lambda: F.dmp_factor_list_include(f, u, K),
                    )
                    run(
                        "irreducible_p",
                        dom,
                        u,
                        [f],
                        lambda: F.dmp_irreducible_p(f, u, K),
                    )
                    if dom == "ZZ":
                        run("zz_factor", dom, u, [f], lambda: F.dmp_zz_factor(f, u, K))
                        if u == 0:
                            run(
                                "zz_mignotte_bound",
                                dom,
                                u,
                                [f],
                                lambda: F.dup_zz_mignotte_bound(f, K),
                            )
                            run(
                                "cyclotomic_p",
                                dom,
                                u,
                                [f],
                                lambda: F.dup_cyclotomic_p(f, K),
                            )
                            c, g = T.dup_primitive(f, K)
                            if g and K.is_negative(B.dup_LC(g, K)):
                                g = A.dup_neg(g, K)
                            g = S.dup_sqf_part(g, K) if g else g
                            if B.dup_degree(g) >= 1:
                                run(
                                    "zz_zassenhaus",
                                    dom,
                                    u,
                                    [g],
                                    lambda: F.dup_zz_zassenhaus(g, K),
                                )
                                run(
                                    "zz_factor_sqf",
                                    dom,
                                    u,
                                    [g],
                                    lambda: F.dup_zz_factor_sqf(g, K),
                                )
                        elif not B.dmp_zero_p(f, u):
                            run(
                                "dmp_zz_mignotte_bound",
                                dom,
                                u,
                                [f],
                                lambda: F.dmp_zz_mignotte_bound(f, u, K),
                            )
    for n in range(1, 40):
        for sign in (1, -1):
            f = [ZZ(1)] + [ZZ(0)] * (n - 1) + [ZZ(sign)]
            run(
                "cyclotomic_factor",
                "ZZ",
                0,
                [f],
                lambda: F.dup_zz_cyclotomic_factor(f, ZZ),
            )
            run("factor_list", "ZZ", 0, [f], lambda: F.dmp_factor_list(f, 0, ZZ))
        run("cyclotomic_poly", "ZZ", 0, [n], lambda: F.dup_zz_cyclotomic_poly(n, ZZ))
        c = F.dup_zz_cyclotomic_poly(n, ZZ)
        run("cyclotomic_p", "ZZ", 0, [c], lambda: F.dup_cyclotomic_p(c, ZZ))
        run(
            "cyclotomic_p",
            "QQ",
            0,
            [[QQ(x) for x in c]],
            lambda: F.dup_cyclotomic_p([QQ(x) for x in c], QQ),
        )
    # Orthogonal polynomials, over ZZ and QQ (and with RR parameters).
    for n in list(range(16)) + [63, 64, 65, 100]:
        run("chebyshevt", "ZZ", 0, [n], lambda: O.dup_chebyshevt(n, ZZ))
        if n > 30:
            continue
        run("chebyshevu", "ZZ", 0, [n], lambda: O.dup_chebyshevu(n, ZZ))
        run("hermite", "ZZ", 0, [n], lambda: O.dup_hermite(n, ZZ))
        run("hermite_prob", "ZZ", 0, [n], lambda: O.dup_hermite_prob(n, ZZ))
        run("legendre", "QQ", 0, [n], lambda: O.dup_legendre(n, QQ))
        run(
            "spherical_bessel_fn",
            "ZZ",
            0,
            [n],
            lambda: O.dup_spherical_bessel_fn(n, ZZ),
        )
        run(
            "spherical_bessel_fn_minus",
            "ZZ",
            0,
            [n],
            lambda: O.dup_spherical_bessel_fn_minus(n, ZZ),
        )
        for dom, K in (("QQ", QQ), ("RR", RR)):
            for p, q in (
                (K(1) / 3, K(-2) / 5),
                (K(0), K(0)),
                (K(5) / 2, K(7) / 4),
                (K(-1), K(-1)),
            ):
                run("jacobi", dom, 0, [n, p, q], lambda: O.dup_jacobi(n, p, q, K))
                run("gegenbauer", dom, 0, [n, p], lambda: O.dup_gegenbauer(n, p, K))
                run("laguerre", dom, 0, [n, q], lambda: O.dup_laguerre(n, q, K))
    # Hensel lifting from a Zassenhaus run.
    for _ in range(30):
        f = A.dup_mul(
            rand_dmp(rng, 0, ZZ, rng.randint(1, 4)),
            rand_dmp(rng, 0, ZZ, rng.randint(1, 4)),
            ZZ,
        )
        f = T.dup_primitive(f, ZZ)[1]
        if not f or B.dup_degree(f) < 2 or not S.dup_sqf_p(f, ZZ):
            continue
        if ZZ.is_negative(f[0]):
            f = A.dup_neg(f, ZZ)
        for p in (3, 5, 7, 11, 13):
            if f[0] % p and G.gf_sqf_p(G.gf_from_int_poly(f, p), p, ZZ):
                break
        else:
            continue
        P = ZZ(p)
        fs = [
            G.gf_to_int_poly(h, P)
            for h in G.gf_factor_sqf(G.gf_from_int_poly(f, P), P, ZZ)[1]
        ]
        for l in (1, 2, 5):
            run(
                "hensel_lift",
                "ZZ",
                0,
                [P, f, fs, l],
                lambda: F.dup_zz_hensel_lift(P, f, fs, l, ZZ),
            )


def rand_spoly(rng, R, K, nterms=None, big=False):
    n = rng.randint(0, 5) if nterms is None else nterms
    p = R.zero
    for _ in range(n):
        m = tuple(rng.randint(0, 3) for _ in R.gens)
        p += R.term_new(m, rand_coef(rng, K, big))
    return p


def rings(rng):
    sops = {
        "s_add": lambda f, g: f + g,
        "s_sub": lambda f, g: f - g,
        "s_mul": lambda f, g: f * g,
        "s_div": lambda f, g: f.div(g),
        "s_rem": lambda f, g: f.rem(g),
        "s_quo": lambda f, g: f.quo(g),
        "s_exquo": lambda f, g: f.exquo(g),
        "s_gcd": lambda f, g: f.gcd(g),
        "s_cofactors": lambda f, g: f.cofactors(g),
        "s_lcm": lambda f, g: f.lcm(g),
        "s_cancel": lambda f, g: f.cancel(g),
    }
    for _ in range(40):
        for dom, K in DOMS.items():
            for names in ("x", "x,y", "x,y,z"):
                R = ring(names, K)[0]
                rdom = f"{dom}[{names}]"
                h = rand_spoly(rng, R, K, rng.randint(1, 3))
                f, g = rand_spoly(rng, R, K) * h, rand_spoly(rng, R, K) * h
                for name, fn in sops.items():
                    for a, b in (
                        (f, g),
                        (rand_spoly(rng, R, K), rand_spoly(rng, R, K)),
                    ):
                        run(name, rdom, 0, [a, b], lambda: fn(a, b))
                n = rng.randint(0, 4)
                run("s_pow", rdom, 0, [f, n], lambda: f**n)
                run("s_content", rdom, 0, [f], lambda: f.content())
                run("s_primitive", rdom, 0, [f], lambda: f.primitive())
                run("s_monic", rdom, 0, [f], lambda: f.monic())
                run("s_clear_denoms", rdom, 0, [f], lambda: f.clear_denoms())
                run("s_max_norm", rdom, 0, [f], lambda: f.max_norm())
                run("s_lc", rdom, 0, [f], lambda: f.LC)
                c = K(rng.choice([2, 3, -6]))
                run("s_quo_ground", rdom, 0, [f, c], lambda: f.quo_ground(c))
                run("s_trunc_ground", rdom, 0, [f, c], lambda: f.trunc_ground(c))
    # Dense algorithms over polynomial ring domains.
    for _ in range(40):
        for dom, K0 in DOMS.items():
            for names in ("a", "a,b"):
                K = (
                    K0[tuple(sympy.symbols(names))]
                    if "," in names
                    else K0[sympy.Symbol(names)]
                )
                kdom = f"{dom}[{names}]"
                R = K.ring
                for u in (0, 1):

                    def rd(deg=None):
                        if u == 0:
                            d = rng.randint(-1, 3) if deg is None else deg
                            return B.dup_strip(
                                [
                                    K(rand_spoly(rng, R, K0, rng.randint(0, 2)))
                                    for _ in range(d + 1)
                                ]
                            )
                        return B.dmp_strip(
                            [
                                B.dup_strip(
                                    [
                                        K(rand_spoly(rng, R, K0, rng.randint(0, 2)))
                                        for _ in range(rng.randint(0, 2))
                                    ]
                                )
                                for _ in range(rng.randint(0, 3))
                            ],
                            1,
                        )

                    h = rd(1) if u == 0 else rd()
                    f, g = A.dmp_mul(rd(), h, u, K), A.dmp_mul(rd(), h, u, K)
                    for op in ("add", "sub", "mul", "pdiv", "prem", "div", "exquo"):
                        fn = getattr(A, "dmp_" + op)
                        run(op, kdom, u, [f, g], lambda: fn(f, g, u, K))
                    run(
                        "ground_content",
                        kdom,
                        u,
                        [f],
                        lambda: T.dmp_ground_content(f, u, K),
                    )
                    run(
                        "ground_primitive",
                        kdom,
                        u,
                        [f],
                        lambda: T.dmp_ground_primitive(f, u, K),
                    )
                    run(
                        "inner_gcd",
                        kdom,
                        u,
                        [f, g],
                        lambda: E.dmp_inner_gcd(f, g, u, K),
                    )
                    run("cancel", kdom, u, [f, g], lambda: E.dmp_cancel(f, g, u, K))
                    run("sqf_list", kdom, u, [f], lambda: S.dmp_sqf_list(f, u, K))
                    run("factor_list", kdom, u, [f], lambda: F.dmp_factor_list(f, u, K))
                    run("inject", kdom, u, [f], lambda: B.dmp_inject(f, u, K))
                    run(
                        "inject_front",
                        kdom,
                        u,
                        [f],
                        lambda: B.dmp_inject(f, u, K, front=True),
                    )
                    w = u + len(K.gens)
                    inj = B.dmp_inject(f, u, K)[0]
                    run("eject", kdom, w, [inj], lambda: B.dmp_eject(inj, w, K))
                    if u == 0:
                        run(
                            "dup_subres",
                            kdom,
                            u,
                            [f, g],
                            lambda: E.dup_inner_subresultants(f, g, K),
                        )
                        run(
                            "dup_prs_resultant",
                            kdom,
                            u,
                            [f, g],
                            lambda: E.dup_prs_resultant(f, g, K),
                        )
    # Dense algorithms over the Gaussian domains.
    for _ in range(60):
        for kdom, K in (("ZZ_I", ZZ_I), ("QQ_I", QQ_I)):
            base = ZZ if K == ZZ_I else QQ
            for u in (0, 1):

                def gel():
                    return K(rand_coef(rng, base), rand_coef(rng, base))

                def rd(deg=None):
                    if u == 0:
                        d = rng.randint(-1, 3) if deg is None else deg
                        return B.dup_strip([gel() for _ in range(d + 1)])
                    return B.dmp_strip(
                        [
                            B.dup_strip([gel() for _ in range(rng.randint(0, 3))])
                            for _ in range(rng.randint(0, 3))
                        ],
                        1,
                    )

                h = rd(1) if u == 0 else rd()
                f, g = A.dmp_mul(rd(), h, u, K), A.dmp_mul(rd(), h, u, K)
                for op in (
                    "add",
                    "sub",
                    "mul",
                    "div",
                    "rem",
                    "quo",
                    "exquo",
                    "pdiv",
                    "prem",
                ):
                    fn = getattr(A, "dmp_" + op)
                    run(op, kdom, u, [f, g], lambda: fn(f, g, u, K))
                run(
                    "ground_content",
                    kdom,
                    u,
                    [f],
                    lambda: T.dmp_ground_content(f, u, K),
                )
                run(
                    "ground_primitive",
                    kdom,
                    u,
                    [f],
                    lambda: T.dmp_ground_primitive(f, u, K),
                )
                run("ground_monic", kdom, u, [f], lambda: T.dmp_ground_monic(f, u, K))
                run(
                    "clear_denoms_c",
                    kdom,
                    u,
                    [f],
                    lambda: T.dmp_clear_denoms(f, u, K, convert=True),
                )
                run("inner_gcd", kdom, u, [f, g], lambda: E.dmp_inner_gcd(f, g, u, K))
                run("lcm", kdom, u, [f, g], lambda: E.dmp_lcm(f, g, u, K))
                run("cancel", kdom, u, [f, g], lambda: E.dmp_cancel(f, g, u, K))
                run("sqf_list", kdom, u, [f], lambda: S.dmp_sqf_list(f, u, K))
                if u == 0:
                    run(
                        "dup_subres",
                        kdom,
                        u,
                        [f, g],
                        lambda: E.dup_inner_subresultants(f, g, K),
                    )
                    run(
                        "dup_prs_resultant",
                        kdom,
                        u,
                        [f, g],
                        lambda: E.dup_prs_resultant(f, g, K),
                    )
    # Dense algorithms over the float domains.
    for _ in range(60):
        for kdom, K in (
            ("RR", RR),
            ("CC", CC),
            ("RR100", RealField(100)),
            ("CC80", ComplexField(80)),
        ):
            for u in (0, 1):

                def fel():
                    if rng.random() < 0.15:
                        return K(0)
                    n = rng.randint(-20, 20)
                    d = rng.choice([1, 1, 2, 4, 3, 10, 7])
                    x = K.convert(QQ(n, d), QQ)
                    if K.is_ComplexField and rng.random() < 0.6:
                        x = x + K.convert(
                            QQ(rng.randint(-9, 9), rng.choice([1, 2, 5])), QQ
                        ) * K(0, 1)
                    return x

                def rd(deg=None):
                    if u == 0:
                        d = rng.randint(-1, 3) if deg is None else deg
                        return B.dup_strip([fel() for _ in range(d + 1)])
                    return B.dmp_strip(
                        [
                            B.dup_strip([fel() for _ in range(rng.randint(0, 3))])
                            for _ in range(rng.randint(0, 3))
                        ],
                        1,
                    )

                h = rd(1) if u == 0 else rd()
                f, g = A.dmp_mul(rd(), h, u, K), A.dmp_mul(rd(), h, u, K)
                for op in (
                    "add",
                    "sub",
                    "mul",
                    "div",
                    "rem",
                    "quo",
                    "exquo",
                    "pdiv",
                    "prem",
                ):
                    fn = getattr(A, "dmp_" + op)
                    run(op, kdom, u, [f, g], lambda: fn(f, g, u, K))
                run(
                    "ground_content",
                    kdom,
                    u,
                    [f],
                    lambda: T.dmp_ground_content(f, u, K),
                )
                run(
                    "ground_primitive",
                    kdom,
                    u,
                    [f],
                    lambda: T.dmp_ground_primitive(f, u, K),
                )
                run("ground_monic", kdom, u, [f], lambda: T.dmp_ground_monic(f, u, K))
                run("inner_gcd", kdom, u, [f, g], lambda: E.dmp_inner_gcd(f, g, u, K))
                run("lcm", kdom, u, [f, g], lambda: E.dmp_lcm(f, g, u, K))
                run("cancel", kdom, u, [f, g], lambda: E.dmp_cancel(f, g, u, K))
                # SymPy's sqf over CC and in two variables can take minutes.
                if u == 0 and K.is_RealField:
                    run("sqf_list", kdom, u, [f], lambda: S.dmp_sqf_list(f, u, K))
                run("factor_list", kdom, u, [f], lambda: F.dmp_factor_list(f, u, K))
                if u == 0:
                    run(
                        "dup_prs_resultant",
                        kdom,
                        u,
                        [f, g],
                        lambda: E.dup_prs_resultant(f, g, K),
                    )
    # Dense algorithms over fraction field domains.
    for _ in range(30):
        for dom, K0 in DOMS.items():
            for names in ("a", "a,b"):
                syms = sympy.symbols(names)
                K = (
                    K0.frac_field(*syms)
                    if isinstance(syms, tuple)
                    else K0.frac_field(syms)
                )
                kdom = f"{dom}({names})"
                R = K.field.ring
                for u in (0, 1):

                    def el():
                        n = rand_spoly(rng, R, K0, rng.randint(0, 2))
                        d = rand_spoly(rng, R, K0, rng.randint(1, 2)) or R.one
                        return K.field.new(n, d)

                    def rd(deg=None):
                        if u == 0:
                            d = rng.randint(-1, 2) if deg is None else deg
                            return B.dup_strip([el() for _ in range(d + 1)])
                        return B.dmp_strip(
                            [
                                B.dup_strip([el() for _ in range(rng.randint(0, 2))])
                                for _ in range(rng.randint(0, 2))
                            ],
                            1,
                        )

                    h = rd(1) if u == 0 else rd()
                    f, g = A.dmp_mul(rd(), h, u, K), A.dmp_mul(rd(), h, u, K)
                    for op in ("add", "sub", "mul", "div"):
                        fn = getattr(A, "dmp_" + op)
                        run(op, kdom, u, [f, g], lambda: fn(f, g, u, K))
                    run(
                        "ground_content",
                        kdom,
                        u,
                        [f],
                        lambda: T.dmp_ground_content(f, u, K),
                    )
                    run(
                        "ground_monic",
                        kdom,
                        u,
                        [f],
                        lambda: T.dmp_ground_monic(f, u, K),
                    )
                    run(
                        "clear_denoms_c",
                        kdom,
                        u,
                        [f],
                        lambda: T.dmp_clear_denoms(f, u, K, convert=True),
                    )
                    run(
                        "inner_gcd",
                        kdom,
                        u,
                        [f, g],
                        lambda: E.dmp_inner_gcd(f, g, u, K),
                    )
                    run("cancel", kdom, u, [f, g], lambda: E.dmp_cancel(f, g, u, K))
                    run("sqf_list", kdom, u, [f], lambda: S.dmp_sqf_list(f, u, K))
                    run("factor_list", kdom, u, [f], lambda: F.dmp_factor_list(f, u, K))


if __name__ == "__main__":
    main()
