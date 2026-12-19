# Native result traces

`docs/design/result-traces.md` is the design, committed separately before code.
The recorder/checker depends only on `bela-core` and `bela-ball-eval`.
Simplify opts into recording; no dependency points back to it or the adapters.

```python
from sympy_bela import Symbol, tan
from sympy_bela.ext import trace_fu_rule, trace_simplify, check_trace

x = Symbol("x", real=True)
result, trace = trace_fu_rule(tan(x), "TR2")
print(trace["text"])
# trace["steps"] is structured: rule, pass, before, after, readable terms,
# parameters, conditions, justification and local-candidate scope.
report = check_trace(trace, samples=4, seed=1729, max_bits=512)
assert report["proof"] is False
```

Native operations: `trace_simplify(expr)`, `trace_fu(expr)`,
`trace_trigsimp(expr)`, `trace_fu_rule(expr, rule)` and
`check_trace(trace, *, samples=4, seed=1729, max_bits=512)`.
The same operation descriptors and portable dict/tuple/expression codec work
from C (`bela_op_find` / `bela_op_call`). No Python argument handling or
mathematical implementation is added. There is no SymPy-dialect `trace=` flag.

A version-1 trace is an event log, **not a linear proof chain**. Strategy search
records unselected local candidates too. Opaque cancel/factor/together calls are
single implementation-contract events, not invented internal derivations.
Both sides being defined and named rule preconditions are explicit obligations;
none is labelled proved. The returned trace owns its input/result and immutable
DAG references. The 10000-event cap is reported as `truncated`.

The build-time Rust syntax transformer in `bela-simplify/build.rs` generates
trace-only counterparts inside each opted-in source module. Original method
bodies, signatures, callers, hooks and caches are unchanged. Only trace-only
counterparts access the recorder's scoped TLS. They route recursive calls
within the opted-in family, bypass simplify's cross-call result memo and the
trig single-expression cross-call memo, and preserve local traversal sharing.
A generated family is maintained from one algorithm source, not a handwritten
second simplifier. Adding an independent pass requires explicitly opting its
source/method family into the generator; nothing globally enables recording.

The Rust disabled-path test runs ordinary Fu, trigsimp and simplify with cold
memos **inside an active recording session** and asserts zero recorder entries
and zero events. This detects an accidental TLS probe even if it emits no step.
`just result-trace-bench` measures only ordinary simplify, with fresh symbols to
avoid result-memo hits, using the existing trig/rational benchmark expressions
and six trig-sum components. Compare its parent/build distributions; it is not
a comparison between two aliases of an instrumented path.
`just result-trace-engine-bench` performs an interleaved original-parent/current
comparison; results and verification scope are recorded in
`docs/notes/result-traces-stage1.md`.

The spot checker uses actual stage-3 certified balls at exact rational sample
points. It checks every step independently, lowers standard trig quotients,
respects all symbol-assumption facts, and rejects undefined points. Sampling
unsupported assumptions (e.g. irrational-only symbols), unsupported functions,
wide enclosures and exhausted budgets return `unknown`. Disjoint enclosures
provide a certified numerical counterexample with exact substitutions. Tight
overlap is only `consistent` numerical evidence, **never an identity proof**.
Complex universal identities cannot be proved by finite real samples.

Limits: 1–32 requested admissible samples per step, 16–4096 node-precision bits,
32 free symbols per step, substitution depth 256, at most 4096 sample attempts
per report, and the stage-3 arithmetic/traversal budgets. Up to four times the
requested sample count is attempted per step. Seed, cap, individual sample
statuses/reasons and exact witnesses are returned. A truncated, empty or partly
unknown report is never labelled wholly consistent. An assumptions engine or
future Lean 4 exporter can attach proof references to the existing primitive
obligations; this stage does not manufacture proof terms from random tests.
