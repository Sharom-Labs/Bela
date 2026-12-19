"""Symbolic shape reasoning like PyTorch's ``torch.compile`` with dynamic
shapes, over a ResNet.

When a model is compiled or exported with dynamic batch size and image size,
PyTorch's ``ShapeEnv`` gives each dynamic dimension a positive integer SymPy
symbol with an example value (its "hint"), and every operator computes its
output sizes as SymPy expressions as the model is traced, layer by layer.
Sizes use PyTorch's own SymPy function ``FloorDiv`` (a ``sympy.Function``
subclass with its own ``eval`` rules) rather than ``floor``. Whenever the
traced code branches on a size (a convolution checking its input is at least
the kernel's extent, a residual addition checking both shapes match or
broadcast, a reshape checking divisibility), the ShapeEnv evaluates the
condition: it substitutes known replacements, expands, tries to decide it
statically, and otherwise decides it on the hints and records a guard; an
equality between two sizes becomes a replacement (``try_solve``). Finally
the guards are printed as source code. PyTorch avoids general ``simplify``.
A February 2026 PyTorch devlog reports a model whose export took 264 s,
dominated by this kind of reasoning.

This script traces the shapes of a ResNet the same way (``--size`` is the
ResNet depth: 18, 34, 50, 101 or 152), for a few input resolutions in turn,
as recompiles under different hints do.

    python examples/workloads/torch_shapes.py --backend sympy --size 50
"""

from _common import Timer, module, parse, report

BLOCKS = {
    18: ("basic", [2, 2, 2, 2]),
    34: ("basic", [3, 4, 6, 3]),
    50: ("bottleneck", [3, 4, 6, 3]),
    101: ("bottleneck", [3, 4, 23, 3]),
    152: ("bottleneck", [3, 8, 36, 3]),
}


def make_floordiv(sp):
    class FloorDiv(sp.Function):
        """PyTorch's ``FloorDiv``: ``base // divisor`` for integer sizes."""

        nargs = (2,)
        is_integer = True

        @classmethod
        def eval(cls, base, divisor):
            if divisor == 1:
                return base
            if base == 0:
                return sp.Integer(0)
            if isinstance(base, sp.Integer) and isinstance(divisor, sp.Integer):
                return base // divisor
            if isinstance(base, FloorDiv):
                return FloorDiv(base.args[0], base.args[1] * divisor)
            if isinstance(divisor, sp.Integer) and isinstance(base, sp.Add):
                # Terms with a coefficient divisible by the divisor come out.
                whole = [
                    t
                    for t in base.args
                    if t.as_coeff_Mul()[0] % divisor == 0 and t.is_integer
                ]
                if whole:
                    rest = sp.Add(*[t for t in base.args if t not in whole])
                    return sp.Add(*whole) / divisor + FloorDiv(rest, divisor)
            gcd = sp.gcd(base, divisor)
            if gcd != 1:
                return FloorDiv(sp.cancel(base / gcd), sp.cancel(divisor / gcd))
            return None

    return FloorDiv


class ShapeEnv:
    """The parts of PyTorch's ShapeEnv this workload exercises."""

    def __init__(self, sp, hints):
        self.sp = sp
        self.hints = hints
        self.replacements = {}
        self.guards = []
        self.static = 0

    def simplify(self, expr):
        return self.sp.expand(expr.xreplace(self.replacements))

    def bounds(self, expr):
        """Interval of ``expr`` given every size is at least 2 (PyTorch
        specializes sizes 0 and 1), by interval arithmetic over the
        expression, like PyTorch's value-range analysis."""
        sp = self.sp
        if expr.is_Integer:
            return expr, expr
        if expr.is_Symbol:
            return sp.Integer(2), sp.oo
        if expr.is_Add:
            lo, hi = sp.Integer(0), sp.Integer(0)
            for a in expr.args:
                alo, ahi = self.bounds(a)
                lo, hi = lo + alo, hi + ahi
            return lo, hi
        if expr.is_Mul:
            lo, hi = sp.Integer(1), sp.Integer(1)
            for a in expr.args:
                alo, ahi = self.bounds(a)
                ends = [x * y for x in (lo, hi) for y in (alo, ahi) if x != 0 or y.is_finite]
                lo, hi = sp.Min(*ends), sp.Max(*ends)
            return lo, hi
        if expr.func.__name__ == "FloorDiv" and expr.args[1].is_Integer:
            alo, ahi = self.bounds(expr.args[0])
            d = expr.args[1]
            return sp.floor(alo / d), (sp.floor(ahi / d) if ahi.is_finite else ahi)
        if isinstance(expr, sp.Mod) and expr.args[1].is_Integer:
            return sp.Integer(0), expr.args[1] - 1
        return -sp.oo, sp.oo

    def evaluate(self, rel):
        """Decide a relation over sizes, guarding on the hints if needed."""
        sp = self.sp
        if rel in (sp.true, sp.false):
            self.static += 1
            return bool(rel)
        rel = rel.func(self.simplify(rel.lhs), self.simplify(rel.rhs))
        if rel in (sp.true, sp.false):
            self.static += 1
            return bool(rel)
        diff = sp.expand(rel.lhs - rel.rhs)
        lo, hi = self.bounds(diff)
        by_range = {
            sp.Ge: True if lo >= 0 else False if hi < 0 else None,
            sp.Gt: True if lo > 0 else False if hi <= 0 else None,
            sp.Le: True if hi <= 0 else False if lo > 0 else None,
            sp.Lt: True if hi < 0 else False if lo >= 0 else None,
        }.get(rel.func)
        if by_range is not None:
            self.static += 1
            return by_range
        known = {
            sp.Ge: diff.is_nonnegative,
            sp.Gt: diff.is_positive,
            sp.Le: diff.is_nonpositive,
            sp.Lt: diff.is_negative,
            sp.Eq: diff.is_zero,
            sp.Ne: None if diff.is_zero is None else not diff.is_zero,
        }.get(rel.func)
        if known is not None:
            self.static += 1
            return known
        value = bool(rel.xreplace(self.hints))
        self.guards.append(rel if value else rel.negated)
        if value and rel.func is sp.Eq:
            self.solve_equality(diff)
        return value

    def solve_equality(self, diff):
        """Turn ``a == b`` into a replacement when it is linear in one size."""
        sp = self.sp
        for s in sorted(diff.free_symbols, key=str, reverse=True):
            solutions = sp.solve(diff, s)
            if len(solutions) == 1 and solutions[0].is_integer:
                self.replacements[s] = solutions[0]
                self.replacements = {
                    k: v.xreplace({s: solutions[0]})
                    for k, v in self.replacements.items()
                }
                return


def trace(sp, env, floordiv, depth, batch, height, width):
    """Trace a ResNet's tensor shapes, as its operators compute them."""
    kind, blocks = BLOCKS[depth]
    sizes = []

    def conv(shape, channels, kernel, stride, padding):
        b, _, h, w = shape
        extent = kernel  # dilation 1
        env.evaluate(sp.Ge(h + 2 * padding, extent))
        env.evaluate(sp.Ge(w + 2 * padding, extent))
        out = (
            b,
            channels,
            floordiv(h + 2 * padding - extent, stride) + 1,
            floordiv(w + 2 * padding - extent, stride) + 1,
        )
        out = tuple(env.simplify(sp.sympify(d)) for d in out)
        sizes.append(out)
        return out

    def add(x, y):
        # Elementwise broadcasting compares every dimension.
        for a, b in zip(x, y):
            if not env.evaluate(sp.Eq(a, b)):
                env.evaluate(sp.Eq(a, 1))
                env.evaluate(sp.Eq(b, 1))
        return x

    x = (batch, sp.Integer(3), height, width)
    x = conv(x, 64, 7, 2, 3)
    x = conv(x, 64, 3, 2, 1)  # max pool: same size arithmetic
    channels = 64
    for stage, count in enumerate(blocks):
        width_channels = 64 * 2**stage
        out_channels = width_channels * (4 if kind == "bottleneck" else 1)
        for block in range(count):
            stride = 2 if stage > 0 and block == 0 else 1
            if kind == "bottleneck":
                y = conv(x, width_channels, 1, 1, 0)
                y = conv(y, width_channels, 3, stride, 1)
                y = conv(y, out_channels, 1, 1, 0)
            else:
                y = conv(x, width_channels, 3, stride, 1)
                y = conv(y, width_channels, 3, 1, 1)
            if stride != 1 or channels != out_channels:
                x = conv(x, out_channels, 1, stride, 0)  # downsample branch
            x = add(y, x)
            channels = out_channels
    # Global average pool, flatten, then view(batch, -1) and a linear layer.
    b, c, _, _ = x
    numel = env.simplify(b * c)
    env.evaluate(sp.Eq(sp.Mod(numel, b), 0))
    flat = env.simplify(floordiv(numel, b))
    env.evaluate(sp.Eq(flat, c))
    return sizes


def main():
    args = parse(__doc__.splitlines()[0], "ResNet depth: 18, 34, 50, 101 or 152", 50)
    sp = module(args.backend)
    depth = int(args.size)
    floordiv = make_floordiv(sp)
    batch, height, width = sp.symbols("s0 s1 s2", integer=True, positive=True)
    t = Timer()
    results = []
    static = guards = 0
    # Recompiles: the same model traced under different example sizes.
    for hint_h, hint_w in ((224, 224), (320, 240), (512, 384)):
        hints = {batch: sp.Integer(8), height: sp.Integer(hint_h), width: sp.Integer(hint_w)}
        env = ShapeEnv(sp, hints)
        with t(f"trace {hint_h}x{hint_w}"):
            sizes = trace(sp, env, floordiv, depth, batch, height, width)
        with t(f"guard code {hint_h}x{hint_w}"):
            code = " and ".join(str(g) for g in env.guards)
        static += env.static
        guards += len(env.guards)
        results += [sizes, sorted(env.replacements.items(), key=str), code]
    report(args, t, results, depth=depth, static=static, guards=guards)


if __name__ == "__main__":
    main()
