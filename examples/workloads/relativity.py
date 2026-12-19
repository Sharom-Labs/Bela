"""Christoffel symbols, Riemann and Ricci tensors of a spacetime metric, as in
general-relativity packages (EinsteinPy, OGRePy).

Each component is a derivative of the metric followed by ``simplify``; for
rotating black holes the expressions are large, and this per-component
simplification is what makes SymPy slow on these problems.

``--size`` picks the metric: ``schwarzschild`` (quick), ``reissner_nordstrom``,
or ``kerr`` (slow on SymPy).

    python examples/workloads/relativity.py --backend sympy --size schwarzschild
"""

from _common import Timer, module, parse, report


def metric(sp, name):
    t, r, th, ph = sp.symbols("t r theta phi")
    M, Q, a = sp.symbols("M Q a", positive=True)
    coords = (t, r, th, ph)
    if name == "schwarzschild":
        f = 1 - 2 * M / r
        g = sp.diag(-f, 1 / f, r**2, r**2 * sp.sin(th) ** 2)
    elif name == "reissner_nordstrom":
        f = 1 - 2 * M / r + Q**2 / r**2
        g = sp.diag(-f, 1 / f, r**2, r**2 * sp.sin(th) ** 2)
    elif name == "kerr":
        sigma = r**2 + a**2 * sp.cos(th) ** 2
        delta = r**2 - 2 * M * r + a**2
        g = sp.zeros(4, 4)
        g[0, 0] = -(1 - 2 * M * r / sigma)
        g[0, 3] = g[3, 0] = -2 * M * a * r * sp.sin(th) ** 2 / sigma
        g[1, 1] = sigma / delta
        g[2, 2] = sigma
        g[3, 3] = (r**2 + a**2 + 2 * M * r * a**2 * sp.sin(th) ** 2 / sigma) * sp.sin(
            th
        ) ** 2
    else:
        raise SystemExit(f"unknown metric {name!r}")
    return g, coords


def main():
    args = parse(
        __doc__.splitlines()[0],
        "metric: schwarzschild, reissner_nordstrom or kerr",
        "schwarzschild",
    )
    sp = module(args.backend)
    g, x = metric(sp, args.size)
    n = 4
    t = Timer()

    with t("inverse metric"):
        ginv = sp.simplify(g.inv())

    # Each phase simplifies its independent components as one matrix
    # (``simplify(Matrix)`` is SymPy's element-wise ``simplify``, so the
    # values are those of simplifying each component; bela can spread the
    # entries over threads, see ``sympy_bela.engine.set_num_threads``).
    with t("Christoffel symbols"):
        index = [(a, b, c) for a in range(n) for b in range(n) for c in range(n)]
        raw = [
            sum(
                ginv[a, d] * (g[d, b].diff(x[c]) + g[d, c].diff(x[b]) - g[b, c].diff(x[d]))
                for d in range(n)
            )
            / 2
            for a, b, c in index
        ]
        values = list(sp.simplify(sp.Matrix(raw)))
        gamma = [[[None] * n for _ in range(n)] for _ in range(n)]
        for (a, b, c), v in zip(index, values):
            gamma[a][b][c] = v

    with t("Riemann tensor"):
        index = [
            (a, b, c, d)
            for a in range(n)
            for b in range(n)
            for c in range(n)
            for d in range(c + 1, n)
        ]
        raw = []
        for a, b, c, d in index:
            value = gamma[a][b][d].diff(x[c]) - gamma[a][b][c].diff(x[d])
            value += sum(
                gamma[a][c][e] * gamma[e][b][d] - gamma[a][d][e] * gamma[e][b][c]
                for e in range(n)
            )
            raw.append(value)
        riemann = dict(zip(index, sp.simplify(sp.Matrix(raw))))

    with t("Ricci tensor"):
        ricci = sp.simplify(
            sp.Matrix(
                n,
                n,
                lambda b, d: sum(
                    riemann.get((a, b, a, d), 0) - riemann.get((a, b, d, a), 0)
                    if a != d
                    else 0
                    for a in range(n)
                ),
            )
        )

    nonzero = sum(1 for v in riemann.values() if v != 0)
    report(args, t, [ginv, gamma, sorted(riemann.items()), ricci], nonzero_riemann=nonzero)


if __name__ == "__main__":
    main()
