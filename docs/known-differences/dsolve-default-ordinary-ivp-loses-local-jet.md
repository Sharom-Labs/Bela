# Default ordinary `dsolve` can omit IVP Taylor coefficients or fail to fit an off-centre IVP

Replay seed: `tests/py/fuzz/document_seeds/dsolve-default-ordinary-ivp-loses-local-jet.json`.

The pinned SymPy 1.14.0 witnesses are in
`tests/py/solvers/ode/test_default_ordinary_ivp.py`. These use the original
ODE and both prescribed conditions, not `checkodesol`.

For the zero-centred corpus IVPs 1742, 1788, 2363, 2544, 15181 and 23308,
the pinned return advertises order six but has a nonzero residual below
degree four. For example, `y'' + t*y' + y = 0`, `y(0)=0`, `y'(0)=1`
returns `t*(1-t**2/3) + O(t**6)`. The cubic residual is `-4*t**3/3`;
adding `t**5/15` cancels it. Case 23314, with zero value and slope, is
not a pinned bug: `O(x**6)` is the correct zero jet and is preserved
byte-for-byte.

For 18752 and 22100 the same pinned call raises `ValueError: Couldn't
solve for initial conditions`, although the actual data point is ordinary:

| ODE | Conditions | Leading coefficient at data point |
|---|---|---:|
| `(x-2)*y'' + y' + (x-2)*tan(x)*y = 0` | `y(3)=1`, `y'(3)=2` | 1 |
| `y'' + exp(x)*y' + (x+1)*y = 0` | `y(1)=0`, `y'(1)=0` | 1 |

The coefficients of the first operator are analytic at 3 (`cos(3) != 0`);
the second is entire. An order-six jet about the **data point** satisfies
both conditions and the original residual through cubic degree. A
polynomial whose remainder is about zero cannot establish the off-centre
value or slope. These are verified compatibility adoptions for regular
homogeneous default ordinary IVPs with exact value and first derivative at
one rational point. The recurrence differentiates the original operator's
coefficients at that point and uses the supplied data as its first two
coefficients. When the zero-centred legacy polynomial with its prescribed
constants already equals the correct jet, its representation is retained.

With `x0=1` and conditions at 1, SymPy raises the same error for
`y''-(x**2+2)*y=0`. The series at `x0` meets them. A series with `n=1` has no
slope to set, so it gets the usual six terms if a slope is prescribed.
