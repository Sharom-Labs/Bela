# `dsolve` squares away the sign of a reciprocal radial chart

Replay seed: `tests/py/fuzz/document_seeds/dsolve-reciprocal-radial-inverse-sign.json`.

For the Abbasi occurrence 15390, pinned SymPy 1.14.0 solves
`x/y' - sqrt(x**2 + y**2) + y = 0` by returning four explicit
branches. The third branch at `C1=0` is
`-sqrt(2)*sqrt(4*x**4 - 4*x**2 + 1)/4`. At `x=1`, its value is
`-sqrt(2)/4` and its slope is `-sqrt(2)`. The original residual is
`-3*sqrt(2)/2`. Both the radicand and the slope divisor are nonzero
locally.

The witness was independently evaluated from the pinned replay in
`target/remote-int-ode/pinned-bernoulli-radius-retry.jsonl` (source SHA-256
`38305a1a7fd2c42199753506b43b4f4b85da0fd0b83102182f22bfeb29d9dd07`).
Regenerate it with `just cas-ode --only 15390 --engine sympy --jobs 1
--timeout 90 --verify-timeout 8`. The exact specialization is also tested
in `tests/py/solvers/ode/test_radial_principal_potential.py`.

Keep the relation `sqrt(x**2 + y**2) - y = C1` instead of squaring it.
Its derivative is the original residual times `y'/sqrt(x**2 + y**2)`,
which is nonzero on the regular chart where both divisions are defined.

## Radius drift (15389)

The related equation `(x+y*y')/sqrt(x**2+y**2)-m = 0` also loses the
radial sign after squaring. In the first pinned SymPy 1.14.0 return,
`m=1, C1=-2` gives `y=-sqrt(2)*sqrt(2-4*x)/2`. At `x=1/4`, its value
is `-sqrt(2)/2` and slope `sqrt(2)`, so the radius is `3/4` and the
original residual is `-2`. The substitution is regular. The pinned
return is byte-identical to the archived sympy-Bela return on this row.
Regenerate with `just cas-ode --only 15389 --engine sympy --jobs 1
--timeout 180 --verify-timeout 8` (input digest
`adf34516057edf9306d1fb56089c075f5db5ef8d385f041215e7c34636836fca`).
The unsquared first integral `sqrt(x**2+y**2)=C1+m*x` differentiates
to the original equation without choosing either sign of the squared
relation.
