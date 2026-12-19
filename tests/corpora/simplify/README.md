# Simplification corpus

`cases.py` records exact input expressions, known simple target forms, source,
real domain, and deterministic rational sample points. Targets are useful
reference forms, not claims of global minimality. `x,y` are real; `p,q` are
positive real; `n` is a positive integer. Case-specific domain restrictions
(such as removed poles) affect the samples, not the symbolic assumptions
passed to `simplify`. A case with no free variables has one empty assignment.
Controls cover a form that should stay put, principal roots, and first-match
piecewise boundaries, including inactive singular branches.

## Provenance

- `simplify:`, `trigsimp:`, `sqrtdenest:`, `radsimp:`, `powsimp:` and
  `gammasimp:` reference the corresponding `test_<module>.py` and named test
  in [SymPy 1.14.0's `sympy/simplify/tests`](https://github.com/sympy/sympy/tree/sympy-1.14.0/sympy/simplify/tests).
  These are transcribed mathematical inputs and expected forms or adaptations
  as marked. SymPy is BSD-3-Clause; see [the notice](../../../LICENSES/SymPy.txt).
- [Fungrim](https://fungrim.org/), Fredrik Johansson's MIT mathematical
  functions benchmark/reference: entries [7dd050](https://fungrim.org/entry/7dd050/)
  and [a9ecff](https://fungrim.org/entry/a9ecff/), already recorded in the
  repository's [`known_good.jsonl`](../known_good.jsonl). See the
  [MIT notice](../LICENSES/Fungrim.txt).
- `Original:` cases were authored for this audit. No GPL corpus material is
  included. Citations are for attribution only; the runner does not use them.

## Stress families

The original 34 fixtures are retained. `stress_cases()` adds 285 original
fixtures: seven categories, with four structurally distinct families per
category and ten deterministic parameter choices per family, plus five
high-degree polynomial GCD cases. These are deliberately related fixtures,
not 319 independent draws from a workload.

| Category | How the targets were derived |
|---|---|
| Radicals | Expand squares and cubes of positive surds and take the principal root; rationalize conjugates. |
| Trig | Angle addition/subtraction and the cubic sine and quartic cosine multiple-angle polynomials. |
| Hyperbolic/exp | Addition identities and the exponential definitions of sinh, cosh and tanh. |
| Logs/exps and powers | Product and power rules on positive bases, with real exponents. |
| Piecewise | Compare piecewise clamps with `Min`/`Max`, including exact thresholds; use branch implication and min/max order identities. |
| Special functions | Gamma recurrence and reflection, the factorial/gamma relation, and adjacent binomial quotients. |
| Rational | Multiply known factors by coefficient convolution, then supply expanded inputs; also use finite geometric sums and the binomial theorem. The dense GCD tier reaches degree 195. |

## Run and interpret

With the project Python environment already installed (bela native
extension and reference SymPy) and the locked Rust dependencies cached:

```
just simp-audit --json target/simp-audit.json
```

The recipe builds the existing `oracle_trees` bridge with Cargo offline and
locked, and runs Python with uv offline and no environment sync. It won't
install missing prerequisites. `--repeats N` sets repeat calls after the timed
first call. `--timeout SEC` (default 2) limits each engine/case including
construction, checking, all simplify calls and result transfer. A spawned
worker is killed and replaced after a timeout; a timeout earns no size or
exact-target credit and is not classified as wrong. Worker startup has a
separate deadline and is not included in the case times.

- **Size:** every node occurrence in the expression tree costs one, including
  leaves, relationals and piecewise pairs. A verified result at or below the
  target size is a size hit. Exact hits use structural equality with the
  target, and `built` counts inputs already structurally equal to the target
  after normal CAS construction (including hold controls). Size alone can
  reward a different form, even an unchanged input, and does not capture all
  forms of readability. The ratio is summed result size / summed target size
  over verified cases only. `first ms` and `warm ms` sum the first-call times and per-case repeat
  medians of completed simplify calls. They exclude construction and
  refereeing. `wall ms` sums end-to-end case times, charging the configured
  deadline for timed-out cases; it excludes worker startup and teardown.
- **Correctness:** validate targets against the input on every sample. An
  independent postfix encoding substitutes exact rationals without symbolic
  CAS substitution or numeric `evalf`. `bela-ball-eval`/`bela-ball` enclose
  the residual (`result - input`) with up to 320 bits. Excluding zero is a
  certified counterexample. A residual interval containing zero and wholly
  within `[-10^-24, 10^-24]` certifies agreement to that absolute tolerance at
  the given point, **not** exact equality or an identity over the domain.
  All points must pass for a case to count toward the size or exact score.
- Piecewise selection uses interval comparisons with the original precedence;
  uncertain predicates are not guessed. `Min` and `Max` likewise require a
  provably ordered selected value. Bounded binomials and rising factorials
  use exact integer/rational arithmetic. Gamma at integer/half-integer
  arguments is independently reduced by exact recurrence; factorial at
  nonnegative integers is exact; empty-parameter hypergeometric uses the
  defining exponential series. The ball layer is real-only. Unsupported
  output heads, undecided branches and missing or wide enclosures are
  **unverified**, not passes or counterexamples. Explicit nonfinite output
  (or falling through every piecewise branch) at a defined point is **wrong**.
  The runner reports witnesses, writes raw counts and case details with
  `--json`, and exits nonzero on wrong results or simplifier errors.

## Frozen SymPy holdout

`held-out.json` is the mechanically mined scalar/real-ball slice of SymPy
1.14.0 (source paths, line offsets, SHA-256s and screening counts are recorded
in the manifest). It was frozen before scoring FullSimplify. Run
`just simp-audit --held-out --json target/held-out.json`; the three engines
still run their general simplifier (dialect, SymPy `simplify`, native
`FullSimplify`). The category names identify the upstream source operator,
not the measured operation. Specialized upstream targets are not promises
about what a general simplifier should return exactly.

The miner instruments direct test `assert operation(input, ...) == target`
comparisons (either orientation), keeping fixture setup and loops, and
captures direct doctest inputs with their printed expectations. It skips
calls with `force`, `inverse` or `rational` keywords and unsupported call
shapes, and preserves explicit symbol assumptions. It removes duplicate
inputs and overlaps with the stress corpus by alpha-equivalence of input
trees before fixture reconstruction (ignoring symbol facts and commutative
child order). The frozen set retains one upstream `Pow(E, x)` / `exp(x)`
pair that collapses under fixture construction, and has no constructed
alpha-overlap with the stress corpus. It keeps only
scalar expressions that round trip through the fixture grammar and have
certified targets at at least three deterministic rational assignments
(one empty assignment for constants). This screening runs with SymPy and
balls, **never** with a bela simplifier. The result is a real-slice benchmark,
not a random sample of upstream or evidence about complex branches, arbitrary
inputs, or end-to-end SymPy compatibility. The upstream BSD notice is linked
above.

To reproduce, with the oracle already built and the project environment
installed, run the maintainer-only miner with `PYTHONHASHSEED=0`:

```sh
uv run just/slots.py -n 1 -- uv run --no-sync python just/mine_simp_holdout.py target/reproduced-holdout.json
```

Use only trusted installed SymPy sources: mining executes fixture setup and
docstring examples. The output path must not already exist. Compare the
result byte for byte; don't replace the committed fixtures in a rule-pack PR.
See the [contributor guide](../../../docs/contributing/rule-packs.md) for the
combined judge.

### Stage 2 holdout scores (no rule tuning)

Stage 2 (`7d4a110b0`) on 206 cases from 193 test assertions/instantiations and
13 doctest examples, with 1,288 certified sample assignments per engine:

| Upstream operator | Cases | Dialect size / exact | SymPy size / exact | FullSimplify size / exact |
|---|---:|---:|---:|---:|
| logcombine | 14 | 13 / 12 | 13 / 12 | 13 / 11 |
| powsimp | 32 | 32 / 29 | 32 / 29 | 32 / 29 |
| radsimp | 35 | 30 / 13 | 30 / 13 | 30 / 13 |
| simplify | 24 | 24 / 23 | 24 / 23 | 24 / 23 |
| trigsimp | 101 | 99 / 97 | 99 / 97 | 99 / 97 |
| **Total** | **206** | **198 / 174** | **198 / 174** | **198 / 173** |

All three engines verified every case. There were no wrong results,
unverified results, errors, timeouts, or native dialect size regressions.
FullSimplify produced a smaller result on one input, `sympy-029` (15 → 13
nodes), trading an exact target match for a smaller verified expression.
The 319-case stress set gained 111 size hits, but the held-out set gained
none; the stress gain should not be extrapolated to this upstream slice.
The dialect already hit target size on 198 of 206 inputs here (34 were
constructed exactly as the target). The holdout and Rust rules were left
unchanged after scoring.

## Independent obfuscation holdout

`obfuscation.json` was frozen in `7c5193627` before the first scoring run. It
contains 336 synthetic cases (56 per family) and five external egg fixtures.
The generator (`just/generate_simp_obfuscation.py`, seed `0x53494D50`) imports
neither CAS. It draws an identity and integer parameters, starts with the
compact side as the target, constructs the expanded side, and applies the
same randomly chosen affine context to both. Its forward identities are
implemented independently of the native rewrite packs; some are necessarily
the mathematical inverses of common contractions. It uses the distributive
law; trig and hyperbolic angle identities; exponential splitting and the
hyperbolic definitions; conjugate rationalization with nonsquare radicands;
and ordered piecewise splits of perfect squares, with separate equality arms.
Variables are declared real. The sample grid includes both signs and zero;
for piecewise cases it hits split points 0 and 1 exactly. No engine outputs
or scores were used to select cases or targets. These are related parameter
families, not 341 independent workload draws.

The five `egg` cases transcribe arithmetic equality witnesses from
[egg v0.9.5 `tests/math.rs`](https://github.com/egraphs-good/egg/blob/c590048817a35236ce9910e7c1e0b1fac670822c/tests/math.rs)
under [egg's MIT license](../LICENSES/egg.txt), including specializing the
atom `five` to 5. These targets are upstream equality witnesses rather than
necessarily compact forms. Three cases already equal their targets after
ordinary construction. They are reported separately from the seeded set.

```sh
uv run just/generate_simp_obfuscation.py target/reproduced-obfuscation.json
just simp-audit --obfuscation --timeout 5 --json target/obfuscation.json
```

The first command should reproduce the frozen file byte for byte. For
scoring, the same independent real-ball checks apply, with the fixture
input and target reconstructed separately from the branch engine. Read
exact recovery and target-size hits together: for example, an expanded
polynomial can be as small as its factored target by this node metric
without recovering the target. A hit does not prove a universal identity.

### Results: frozen obfuscation holdout

SymPy 1.14.0, three timed repeats, 5 s outer deadline per case. Warm ms is
the sum of per-case median operation times (excluding the referee); case
wall s includes construction and checking and charges the deadline for
timeouts. Timing is from a shared machine.

| Family | Engine | Size hits | Exact | Wrong | Unverified | Errors | Timeouts | Warm ms | Case wall s |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| algebra | Dialect | 48/56 | 0 | 0 | 0 | 0 | 0 | 0.16 | 0.60 |
| algebra | SymPy | 48/56 | 0 | 0 | 0 | 0 | 0 | 146.84 | 1.02 |
| algebra | FullSimplify | 48/56 | 0 | 0 | 0 | 0 | 0 | 3.50 | 0.26 |
| egg | Dialect | 5/5 | 4 | 0 | 0 | 0 | 0 | 0.01 | 0.25 |
| egg | SymPy | 5/5 | 4 | 0 | 0 | 0 | 0 | 6.50 | 0.28 |
| egg | FullSimplify | 5/5 | 4 | 0 | 0 | 0 | 0 | 0.13 | 0.25 |
| exp | Dialect | 56/56 | 56 | 0 | 0 | 0 | 0 | 0.13 | 5.51 |
| exp | SymPy | 56/56 | 56 | 0 | 0 | 0 | 0 | 3230.42 | 18.83 |
| exp | FullSimplify | 56/56 | 56 | 0 | 0 | 0 | 0 | 137.99 | 6.49 |
| hyperbolic | Dialect | 12/56 | 12 | 0 | 0 | 0 | 0 | 0.15 | 18.94 |
| hyperbolic | SymPy | 12/56 | 12 | 0 | 0 | 0 | 5 | 10963.07 | 82.48 |
| hyperbolic | FullSimplify | 13/56 | 13 | 0 | 0 | 0 | 1 | 1049.35 | 25.14 |
| piecewise | Dialect | 3/56 | 0 | 0 | 0 | 0 | 0 | 0.10 | 0.36 |
| piecewise | SymPy | 3/56 | 0 | 0 | 0 | 0 | 0 | 1527.56 | 7.24 |
| piecewise | FullSimplify | 3/56 | 0 | 0 | 0 | 0 | 0 | 27.01 | 0.45 |
| radical | Dialect | 1/56 | 0 | 0 | 0 | 0 | 0 | 0.13 | 0.61 |
| radical | SymPy | 1/56 | 0 | 0 | 0 | 0 | 0 | 438.68 | 2.77 |
| radical | FullSimplify | 1/56 | 0 | 0 | 0 | 0 | 0 | 13.97 | 0.76 |
| trig | Dialect | 31/56 | 30 | 0 | 0 | 0 | 0 | 0.18 | 21.05 |
| trig | SymPy | 31/56 | 30 | 0 | 0 | 0 | 0 | 8170.09 | 51.79 |
| trig | FullSimplify | 31/56 | 30 | 0 | 0 | 0 | 0 | 17.15 | 17.31 |
| total | Dialect | 156/341 | 102 | 0 | 0 | 0 | 0 | 0.86 | 47.32 |
| total | SymPy | 156/341 | 102 | 0 | 0 | 0 | 5 | 24483.14 | 164.40 |
| total | FullSimplify | 157/341 | 103 | 0 | 0 | 0 | 1 | 1249.11 | 50.65 |

FullSimplify recovered one more exact target than either comparator, all of
the gain in the hyperbolic family. No result was classified wrong. Native
and SymPy both timed out on `hyperbolic-21`, which the dialect completed;
that is a runtime floor miss, not a different mathematical result. No
verified native output was larger than its verified dialect counterpart.
The measured gain on this holdout is much smaller than on the stress set.

On the original 206-case SymPy-derived holdout, all three engines now score
198 size hits and 174 exact matches, with zero wrong, unverified, errors,
or timeouts. The native exact-match floor is checked per case, not just by
total, and `sympy-029` is covered by a dedicated regression test.
