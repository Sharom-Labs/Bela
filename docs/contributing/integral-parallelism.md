# State that affects independent integrals

The existing pool carries evaluation flags, precision, polynomial settings,
recursion depth, and the counter used to track newly numbered Dummies. The
integration subsystem also carries method switches for nested calculations.
Nested regions stay inline. Uncaptured scopes and pending errors keep a region
on the caller. Workers clear construction and registered subsystem memos after
each task without changing the caller's cache epoch.

Public Dummy numbers come from a process-wide counter. The pool discards a
result with a newly allocated Dummy and replays in order. That check alone
cannot rule out differences caused by temporary symbols: manual integration
retains its cache-key Dummy, heurisch has a separate private namespace, and
Meijer integration retains both temporary Dummies and rewrite memos. Candidate
selection, not just mathematical equivalence, needs to be checked in cold and
warm processes.

The rule deck is immutable and shared, while a Rubi call starts a fresh
language session and keeps its assumptions and work scopes on its thread.
The shared deck checks construction settings against those used to compile
it. A worker checks with the caller's captured settings, not its own defaults.
The pool runs nested regions inline, and the recursive evaluator grows its
stack when it needs more space, as do endpoint limits and series. Skipping
Rubi on the pool led to different candidate searches: a Fresnel primitive
kept an unsimplified gamma ratio, and `sin(x)/(x + 1)` was left unevaluated
instead of giving a `Ci`/`Si` expression. Workers now use the same rules as
the caller.

The scalar binding reads Python assumptions before detaching, then opens an
engine assumption scope during evaluation. Such scopes belong to the thread
that entered them. A batch under Python assumptions stays on the caller. A
worker must not consult the Python assumptions set or call a user function or
class. This includes undefined functions nested in an otherwise native
expression. Unsupported input shapes stay on the scalar path. They split a
list or tuple into runs: no work is prepared across a callback that can change
the settings for the next run.

The pool wait checks Python signals on the caller with the GIL released during
waits. Workers poll cancellation instead of running a Python signal handler.
Batch calls use this same wait. They accept completed worker results in input
order. When a result needs scalar replay, the rest of that run also uses the
scalar operation: a replayed warning, for example, may call Python and change
settings that would otherwise already have been captured.

To measure the cost of batch dispatch, run `python bench/independent_calls.py`
with the native extension built. The benchmark alternates scalar loops and
batches in fresh child processes, checking the returned forms. Each child has
five seconds, including setup and result serialization. Time medians cover
completed pairs and timeouts are reported separately. On macOS, single-thread
instruction counts include the whole child process, not just the timed call.
The load and idle capacity are sampled over the pairs; an idle-core equivalent
is the sum of the idle fractions across logical CPUs, and a near-idle CPU spent
at least 95% of the sample idle.

The mixed workload replaces one polynomial with the string `"sin(x**2)"`.
The scalar binding handles the string between the two runs of polynomial
requests. To time substantial integration work, use `python
bench/real_integrals.py`; it checks forms for 40 integrals and uses in-process
hardware counters to exclude import, rule-deck warmup and result formatting.
A two-thread request under load is not evidence that two cores were available.
