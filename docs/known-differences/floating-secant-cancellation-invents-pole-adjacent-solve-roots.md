# Root candidates near a floating-point secant pole

In 1.14, `solve(sec(x)/(-2.5/((x+y)*cos(x))),x)` returns two
53-bit Float approximations to pi/2 and 3*pi/2, as well as `-y`.
Native returns only the generic root `-y`. Raw `1794852377:285` has an
additional `Abs(0)` inside sec's argument; the actual differential shrinker
removed that wrapper (descriptor cost **16→13**, 40 attempts), preserving
both complete outcomes. Both descriptors are retained.

This is not acceptable rounding of real roots. After normal construction,
the expression is `c*(x+y)*cos(x)*sec(x)`, where c is the nonzero stored
53-bit Float coefficient near -0.4. By the definition `sec(x)=1/cos(x)`,
on the original domain cos(x)!=0 this is exactly c*(x+y), so its only
generic zero is x=-y. Values at a secant pole are undefined, not extra
zeros. The generic candidate retains the original domain restriction;
parameter values placing it at a pole are not claimed as defined roots.

Choose the allowed parameter y=0. Each extra Float is a nonzero dyadic
rational, so it cannot equal a cosine pole (a nonzero rational multiple of
irrational pi). Its original value is defined and nonzero. More strongly,
384-bit Arb arithmetic encloses the **entire** enlarged rounding cell with
radius 2^-49 around each 53-bit candidate. The exact stored coefficient
times each cell excludes zero: values are near **-0.62831853** and
**-1.88495559**. At any pole lying inside such a cell the original is
undefined; everywhere else the exact field identity proves the same
nonzero enclosure. Thus no valid root is hidden by rounding uncertainty.
The witness is independent of both solvers and no epsilon test is used.

`tests/py/fuzz/solvers/test_fuzz_backlog_float_secant_solve.py` proves the exact
identity after replacing Float atoms by their exact dyadics, the complete
native candidate, the two Arb obstructions, and a genuine-cosine-root
control obtained by replacing the secant numerator by 1. Both complete
literal raw/reviewed tuples are pinned under
`FLOAT_SECANT_SOLVE_CORRECTIONS`, not a general Float-root waiver.
Reference drift fails closed and unlisted cases are unchanged. No copied
upstream assertion or TEST_EDITS entry is changed. The generic fuzzer's
rounded-input self-check remains explicitly unknown; these manual Arb
certificates are not misreported as newly emitted self-check findings.
