# Upstream-reported correction adopted by sympy-Bela

SymPy PR 30454 corrects the
principal-branch derivative of `asech`. For real `x < -1`, differentiating
`asech(x) = I*acos(1/x)` gives a positive imaginary derivative; 1.14's
`-1/(x*sqrt(1 - x**2))` has the opposite sign. Bela adopts master's
`-sqrt(1/(x + 1))/(x*sqrt(1 - x))`, independently checked by 80-digit
numerical differentiation at real and complex points. See the explicit
[compatibility deviation and guard expectations](../differences-from-sympy.md).

SymPy PR 30353 fixes wrong signs in
`li(z).rewrite(Shi/Chi)` and `erfi(z).rewrite(expint)`. The corrected erfi
formula agrees analytically with its uppergamma rewrite; the li correction
follows from `Ei(log(z))`. Bela adopts both, with independent 80-digit
checks across the branch cuts and explicit
[reviewed compatibility deviations](../differences-from-sympy.md).

SymPy PR 30562, commit
`b159f4793619737fe71faabcc986ea2ac7f22517`, preserves the requested
expansion variable in Sinc's series method instead of rebinding it to its
argument. For example, `series(sinc(sqrt(x)),x,0,6)` has coefficients
`(-1)**k/(2*k+1)!` at `x**k`, directly from Sinc's defining even entire
series. Version 1.14 instead leaves the defining ratio unexpanded. This is
an existing adopted correction, not a new waiver: twelve legacy findings
reconfirm under the isolated authentic method change with complete outcomes
and fresh hash seeds 0/1/42. See [the guarded adoption and independent
regressions](../differences-from-sympy.md).

A follow-up Hunt 4 replay exposed a domain loss even with the requested
variable preserved: `Piecewise((sinc(y), x > 0), (x, True)).nseries(x, 0, 3)`
returned `sin(y)/y` on the positive branch in pre-fix Bela. Setting `y=0`
must give 1 throughout that branch, but the rewritten coefficient gives
NaN. Pinned SymPy 1.14.0 instead inserted `1-y**2/6+O(y**3)`, truncating
in `y`, not the requested variable `x`. For each fixed `y`, the exact
positive-side germ in `x` is the constant `sinc(y)`. Bela now keeps
that constant when its argument may vanish. The regression checks both
`_eval_nseries` and the nested `Piecewise` specialization. The historical
literal fixture keeps the original 1.14 and master outputs unchanged.

Hunt 4 also replayed the direct third-order series hook in `x`, with an
independent symbol `y`. Pinned SymPy expands `sinc(y)` in `y`; for
`sinc(2*y)` and the literal mutation `sinc(3*y)`, it returns `sin(k*y)/(k*y)`,
which is undefined at `y=0`. The requested coefficient is constant in `x`
and takes value 1 at `y=0`. Both Bela interfaces retained the exact sinc
coefficient in all three refuted cases.

The order-zero mutation of `sinc(y)._eval_nseries(x, 0, None)` also
returns an order term in the wrong germ: `O(1, y)` includes `1/x` when
`x` is fixed and nonzero, whereas `O(1, x)` does not. Bela retains the
exact coefficient in `x`.
