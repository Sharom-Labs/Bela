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
warm processes. For example, a worker returned a Fresnel primitive with an
unsimplified gamma ratio and left one sine integral unevaluated where the
caller returned a sine-integral expression. The batch therefore admits only
exact polynomial primitives to the pool; general and definite integration
uses the scalar descriptor for the whole batch. Cold and warm checks cover
both routes.

The scalar binding reads Python assumptions before detaching, then opens an
engine assumption scope during evaluation. Such scopes belong to the thread
that entered them. A batch under Python assumptions stays on the caller. A
worker must not consult the Python assumptions set or call a user function or
class. This includes undefined functions nested in an otherwise native
expression. Unsupported input shapes stay on the scalar path.

The pool wait checks Python signals on the caller with the GIL released during
waits. Workers poll cancellation instead of running a Python signal handler.
Batch calls use this same wait. They also use the scalar operation in order
when a task fails, leaves a warning or pending error, or returns a fresh Dummy.
