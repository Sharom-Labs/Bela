"""High-order finite-difference stencils for the 3D acoustic wave equation,
simplified and reduced by common-subexpression elimination before code
generation, as in Devito (seismic imaging) and pystencils/lbmpy.

These frameworks build each stencil symbolically, expand and collect it so
coefficients are shared, then run ``cse`` and print C/CUDA. The symbolic
phase runs in Python before any generated code does, and it grows with the
discretization order and the number of fields.

``--size`` is the spatial order of accuracy (an even number).

    python examples/workloads/stencil.py --backend sympy --size 8
"""

from _common import Timer, module, parse, report


def main():
    args = parse(__doc__.splitlines()[0], "spatial order of accuracy (even)", 8)
    sp = module(args.backend)
    order = int(args.size)
    radius = order // 2
    x, y, z, t = sp.symbols("x y z t")
    hx, hy, hz, dt = sp.symbols("h_x h_y h_z dt", positive=True)
    u = sp.Function("u")
    vp = sp.Function("v_p")(x, y, z)
    src = sp.Function("s")(x, y, z, t)
    timer = Timer()

    with timer("finite-difference weights"):
        offsets = list(range(-radius, radius + 1))
        weights = sp.finite_diff_weights(2, offsets, 0)[2][-1]

    with timer("discretize Laplacian"):
        field = u(x, y, z, t)
        laplacian = 0
        for var, h in ((x, hx), (y, hy), (z, hz)):
            for k, wk in zip(offsets, weights):
                laplacian += wk * field.subs(var, var + k * h) / h**2
        laplacian = sp.expand(laplacian)

    with timer("update equation"):
        forward, backward = u(x, y, z, t + dt), u(x, y, z, t - dt)
        pde = (forward - 2 * field + backward) / dt**2 - vp**2 * laplacian - src
        update = sp.solve(pde, forward)[0]
        update = sp.collect(sp.expand(update), [hx, hy, hz])

    with timer("as_finite_difference"):
        derivative = sp.Derivative(field, x, 2).as_finite_difference(
            [x + k * hx for k in offsets]
        )

    with timer("cse"):
        replacements, reduced = sp.cse([update, derivative], optimizations="basic")

    with timer("count ops"):
        ops = sp.count_ops(reduced) + sum(sp.count_ops(e) for _, e in replacements)

    report(
        args,
        timer,
        [weights, laplacian, update, derivative, replacements, reduced],
        order=order,
        operations=ops,
    )


if __name__ == "__main__":
    main()
