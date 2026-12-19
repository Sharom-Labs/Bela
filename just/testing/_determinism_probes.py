"""Child modes for determinism.py. Only stable labels, never sorted answers."""

import gc
import json
import os
import random
import runpy
import sys
import time
from pathlib import Path

from just.testing.determinism import ROOT, dump


def renderer(s, e):
    return [str(e), s.srepr(e), s.latex(e), s.pretty(e, use_unicode=False)]


def build_terms(s, creation, insertion):
    symbols = {i: s.Symbol(f"term_{i}") for i in creation}
    terms = [
        symbols[i] ** (i % 3 + 1) + (i + 1) * symbols[(i + 1) % len(symbols)]
        for i in insertion
    ]
    return s.Add(*terms)


def attempt(f):
    try:
        return f()
    except Exception as exc:  # noqa: BLE001 - exceptions are externally visible answers
        return ["error", type(exc).__name__, str(exc)]


def construction(seed):
    import sympy_bela as a
    import sympy_bela.sympy as s
    from sympy_bela.sympy.core.cache import clear_cache

    from just.corpora._corpora_worker import run

    out = {}
    rng = random.Random(seed)

    def order(size):
        result = list(range(size))
        if seed:
            rng.shuffle(result)
        return result

    for trial in range(8):
        create, insert = order(6), order(6)
        key = f"construction/{trial}"
        clear_cache()
        e = build_terms(s, create, insert)
        out[f"{key}/terms"] = renderer(s, e)
        v = s.Symbol("v")
        exact_zero = s.Ne(0, s.sin(v))
        float_zero = s.Ne(s.Float("0.0"), v**2)
        args = [exact_zero, float_zero, v]
        out[f"{key}/boolean-ties"] = renderer(s, s.Or(*(args[i] for i in order(3))))
        p = s.Pow(v, s.Float(1), evaluate=False)
        order_tie = [v, p]
        out[f"{key}/power-ties"] = renderer(
            s, s.Add(*(order_tie[i] for i in order(2)), evaluate=False)
        )

        # Python iteration and each symbolic container are independent observations.
        # The string keys collide only if the selected process hash happens to;
        # use independent same-name symbolic identities as a second set sample.
        keys = tuple(map(s.Symbol, ("alpha", "beta", "gamma", "delta", "eta", "theta")))
        dictionary = {keys[i]: s.Integer(i) for i in insert}
        as_set = set()
        for i in insert:
            as_set.add(keys[i])
        out[f"{key}/python-dict"] = repr(list(dictionary.items()))
        out[f"{key}/python-set"] = repr(list(as_set))
        collision_set = set()
        for i in order(4):
            collision_set.add(s.Integer(i * 8))
        out[f"{key}/python-set-collisions"] = repr(list(collision_set))
        out[f"{key}/symbolic-set"] = [
            s.srepr(s.FiniteSet(*dictionary)),
            [s.srepr(k) for k in s.FiniteSet(*dictionary)],
        ]
        out[f"{key}/symbolic-dict"] = s.srepr(s.Dict(dictionary))
        out[f"{key}/symbolic-dict-iteration"] = repr(list(s.Dict(dictionary).items()))
        subclasses = [
            s.Symbol("same", real=True),
            s.Symbol("same", positive=True),
            s.Symbol("same"),
        ]
        tied = s.FiniteSet(*(subclasses[i] for i in order(3)))
        out[f"{key}/same-name-set"] = [s.srepr(tied), [s.srepr(x) for x in tied]]
        equal = [s.Symbol("same", real=True), s.Symbol("same", real=True, finite=True)]
        out[f"{key}/equal-set-representative"] = s.srepr(
            s.FiniteSet(*(equal[i] for i in order(2)))
        )

        # Label the four identity roles before varying allocation. Keep the
        # process-local base and allocation effect as separate observations.
        origin = s.Dummy("origin").dummy_index
        fresh = {i: s.Dummy() for i in order(4)}
        explicit = {i: s.Dummy("d", dummy_index=12340 + i) for i in order(4)}
        out[f"{key}/dummy-raw"] = [s.srepr(fresh[i]) for i in range(4)]
        out[f"{key}/dummy-role-offsets"] = [
            fresh[i].dummy_index - origin for i in range(4)
        ]
        out[f"{key}/dummy-explicit"] = [s.srepr(explicit[i]) for i in range(4)]
        out[f"{key}/dummy-polynomial"] = renderer(
            s, sum((i + 1) * fresh[i] for i in range(4))
        )

        # Cache warming visits the same expressions in a different order;
        # the observed query list always uses its original logical order.
        queries = [
            lambda v=v: s.simplify(s.sin(v) ** 2 + s.cos(v) ** 2),
            lambda v=v: s.limit((s.exp(v) - 1) / v, v, 0),
            lambda v=v: s.factor((v + 2) ** 2 - 4),
            lambda v=v: s.solve([v**2 - 1], v, dict=True),
        ]
        clear_cache()
        out[f"{key}/cold"] = [s.srepr(f()) for f in queries]
        for i in order(len(queries)):
            queries[i]()
        out[f"{key}/warm"] = [s.srepr(f()) for f in queries]
        clear_cache()
        out[f"{key}/cleared"] = [s.srepr(f()) for f in queries]
        out[f"{key}/held-after-clear"] = renderer(s, e)
        # Structurally distinct, mathematically equal Subs share a compatible
        # Add/Mul constructor cache key. Observe the second binding explicitly.
        f, w = s.Function("cache_f"), s.Symbol("w")
        one, two = s.Subs(f(v), v, 0), s.Subs(f(w), w, 0)
        for construct in (s.Add, s.Mul):
            clear_cache()
            out[f"{key}/{construct.__name__}-representative-cold"] = s.srepr(
                construct(two, 2)
            )
            clear_cache()
            construct(one, 2)
            out[f"{key}/{construct.__name__}-representative-warm"] = s.srepr(
                construct(two, 2)
            )

    # Deliberately exercise liveness, not timing. Keep a strong reference
    # for the negative control, then drop it and clear caches explicitly.
    x = a.Symbol("determinism_liveness", domain=a.Reals)
    out["liveness/held"] = attempt(
        lambda: repr(a.Symbol("determinism_liveness", domain=a.Integers))
    )
    del x
    gc.collect()
    out["liveness/dropped"] = attempt(
        lambda: repr(a.Symbol("determinism_liveness", domain=a.Integers))
    )
    # The public cache switch today is exposed by the SymPy dialect.
    clear_cache()
    gc.collect()
    out["liveness/cleared"] = attempt(
        lambda: repr(a.Symbol("determinism_liveness", domain=a.Integers))
    )

    corpus = [
        json.loads(row)
        for row in (ROOT / "tests/corpora/known_good.jsonl")
        .read_text(encoding="utf-8")
        .splitlines()
        if row
    ]
    groups = {p["kind"]: [] for p in corpus}
    for problem in corpus:
        if len(groups[problem["kind"]]) < 3:
            groups[problem["kind"]].append(problem)
    samples = [p for group in groups.values() for p in group]
    for i in order(len(samples)):
        p = samples[i]
        reply = run("sympy_bela", p)
        del reply["time"]
        out[f"corpus/{p['id']}"] = reply
    return out


class Reports:
    def __init__(self, seed):
        self.seed = seed
        self.rows = {}
        self.order = []

    def pytest_collection_modifyitems(self, items):
        if self.seed:
            random.Random(self.seed).shuffle(items)

    def pytest_runtest_logstart(self, nodeid):
        self.order.append(nodeid)

    def pytest_runtest_logreport(self, report):
        self.rows[f"{report.nodeid}/{report.when}"] = [
            report.outcome,
            report.longreprtext if report.longrepr else "",
            report.sections,
            report.user_properties,
        ]


def test_order(seed, paths, target):
    import pytest

    plugin = Reports(seed)
    status = pytest.main(
        ["-n", "0", "--reference-mode=cached", "--tb=short", "-vv", *paths],
        plugins=[plugin],
    )
    target.with_suffix(".order").write_text(
        "\n".join(plugin.order) + "\n", encoding="utf-8"
    )
    if status not in (0, 1) or not plugin.order:
        raise SystemExit(
            f"invalid pytest collection/run ({status}); inspect {target}.log"
        )
    return plugin.rows


def parallel(seed, width, target):
    import sympy_bela.sympy as s
    from sympy_bela import _parallel
    from sympy_bela._engine import set_num_threads
    from sympy_bela.sympy.core.cache import clear_cache

    if width > int(os.environ.get("BELA_SLOTS", "0")):
        raise SystemExit("parallel probe must hold at least one slot per worker")
    # Reuse established operands that clear the actual region thresholds.
    fixtures = runpy.run_path(str(ROOT / "tests/py/core/parameters/test_parallel.py"))
    arithmetic = fixtures["phase2_cases"]()
    specialised = (
        "ecm",
        "ecm_bounds",
        "norm",
        "norm_bivariate",
        "resultant",
        "resultant_skipped_points",
        "sqf_part",
    )
    matrix = fixtures["phase1_cases"]()
    names = (
        "applyfunc_factor",
        "applyfunc_cancel",
        "trigsimp",
        "diff",
        "jacobian",
        "subs",
        "xreplace",
        "evalf",
        "evalf_30",
    )
    jobs = {
        **{k: job for k, job in arithmetic.items() if k in specialised},
        **{k: job for k, job in matrix.items() if k in names},
    }
    rng = random.Random(seed)
    entries = fixtures["heavy_entries"]()
    positions = list(range(len(entries)))
    if seed:
        rng.shuffle(positions)

    def permuted_simplify():
        m = s.Matrix(len(entries), 1, [entries[i] for i in positions]).applyfunc(
            s.simplify
        )
        by_role = dict(zip(positions, m, strict=True))
        return [s.srepr(by_role[i]) for i in range(len(entries))]

    def modular_rref():
        # Dense, well-conditioned over QQ, with one free column. At 126
        # rows this clears the production prime-wave threshold.
        n = 126
        m = s.Matrix(n, n + 1, lambda i, j: s.Rational(1, 3) + int(i == j))
        return s.srepr(m.rref())

    def sibling_simplify():
        terms = []
        for j in range(12):
            z = s.Symbol(f"sibling_{j}", positive=True)
            p = sum((k + j + 1) * z**k for k in range(9))
            g = sum(z**k for k in range(5))
            terms.append(s.atan(s.expand(p * g) / s.expand((z + j + 2) * g)))
        if seed:
            rng.shuffle(terms)
        return s.srepr(s.simplify(s.Add(*terms)))

    jobs.update(
        {
            "permuted-simplify": permuted_simplify,
            "sibling-simplify": sibling_simplify,
            "modular-rref": modular_rref,
        }
    )
    order = list(jobs)
    if seed:
        rng.shuffle(order)
    out, regions = {}, {}
    with set_num_threads(width):
        for key in order:
            clear_cache()
            if seed:
                for _ in range(rng.randrange(5)):
                    time.sleep(
                        0
                    )  # yield between engine calls; Rust probes yield in tasks
            before = _parallel._par_regions_run()
            out[key] = attempt(jobs[key])
            regions[key] = _parallel._par_regions_run() - before
    target.with_suffix(".regions.json").write_text(
        json.dumps(regions, indent=2), encoding="utf-8"
    )
    if any(bool(count) != (width > 1) for count in regions.values()):
        raise SystemExit(f"unexpected region counts: {regions}")
    return out


def main():
    path, mode, seed, *args = sys.argv[1:]
    target, seed = Path(path), int(seed)
    if mode == "pytest":
        result = test_order(seed, args, target)
    elif mode == "construction":
        result = construction(seed)
    elif mode == "parallel":
        result = parallel(seed, int(args[0]), target)
    else:
        raise SystemExit(f"unknown probe: {mode}")
    dump(target.with_suffix(".jsonl"), result)


if __name__ == "__main__":
    main()
