# Bela corrections-1225 validation against `ad3ad2a5`

The original Python short summary has 182 entries: 29 new regressions,
111 tooling entries, six example entries, and 36 other baseline entries.
Counts are summary entries, not test totals; a collection error can stand
for a whole file. The 29 new failures are accounted for:

- 20 equality cases have defined, unequal values (or an unequal component
  of a closed complex value). The constancy case has two defined values.
  The tests pin the witnesses; see [the equality adoption](../known-differences/equals-certified-counterexamples.md).
- `07e3e246` made ADJ/LU bypass the user zero callback in eight cases.
  The public witness search no longer participates in that decision, so
  the callback is called and its exception propagates as before. The caller
  audit also found that a certified entry mismatch could skip a later matrix
  callback, and that unequal sides could make `Relational.equals` falsely
  reject equivalent predicates. Both composite callers now use the original
  comparison protocol for their component checks.
- Incomplete elliptic integrals lost precision by rounding the inputs
  before computing a square-root radicand near zero. A guarded evaluation
  from the original inputs now covers incomplete F, E and Pi. The reported
  Pi value and three neighbors are checked at 15, 25 and 40 digits against
  independent quadrature.

## Resolved baseline tooling and examples

- Retired machine-wide scheduler, build-queue, wait-log and memory-admission
  tests; the public export has only local job budgeting. Retired tests for
  the removed core-peel report, artifact-pruning tools, fast gate, all-suite
  orchestrator and quick/thread-local runners. The obsolete quick-runner and
  compiler-wrapper expectations in surviving files were also removed or
  replaced with current behavior checks.
- Restored local subprocess budgeting and thread caps. Pre-merge no longer
  depends on the removed slot logger; real-world wheel builds use the public
  build budget; guard prestart uses the cache lock and atomic records. Startup
  checks run in a fresh interpreter so a previously started forkserver does
  not determine the result. Added the missing known-difference seed coverage.
- Regenerated the stale Marimo tutorial, refreshed four missing example
  reference rows, and reconciled the relativity record with the actual
  generated source and SymPy 1.14 output. The pinned-master result is still
  checked in full. `just examples-sync` works offline by default again.

The whole affected tooling files passed on replay (458 tests). On one run,
`test_suite_selection.py::test_guard_failure_quotes_the_edited_assertion`
timed out waiting for its child; the unchanged whole-file rerun passed that
case in 1.14 seconds. The combined examples, elliptic and difference-validation
run passed 719 tests with four existing skips. The matrix, relational,
equality and numeric-boundary run passed 9,187 tests with one existing skip.
The relevant upstream guard slice passed all 374 names.

## Remaining Bela Python faults (35)

These are strict parity defects on the same CPython 3.15/SymPy 1.14 build
before and after the fixes. They concern exception text, not computed
mathematical values. Paths below are relative to `tests/py/`.

- `api_surface/test_sympy_api_parity.py::test_same_as_sympy[interpolating_poly(3, x, X=None)]` — Unpacking `None` into `Tuple`: Bela names the receiver; this interpreter reports `Value`.
- `api_surface/test_sympy_api_parity.py::test_same_as_sympy[interpolating_poly(3, x, Y=None)]` — Unpacking `None` into `Tuple`: Bela names the receiver; this interpreter reports `Value`.
- `combinatorics/test_free_group_native.py::test_runtime_symbol_aliases_match_in_both_hosts[__weakref__-free_group]` — Read-only `__weakref__`: Bela names `FreeGroup`; CPython names `object`.
- `combinatorics/test_free_group_native.py::test_runtime_symbol_aliases_match_in_both_hosts[__weakref__-xfree_group]` — Read-only `__weakref__`: Bela names `FreeGroup`; CPython names `object`.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-A]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-B]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-C]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-D]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-E]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6--3-F]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-A]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-B]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-C]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-D]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-E]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-0-F]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-A]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-B]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-C]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-D]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-E]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3-F]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-3.0-E]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-A]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-B]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-C]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-D]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-E]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `liealgebras/test_native_basic_root_protocol.py::test_basic_root_mutated_rank_and_index_errors[index6-True-F]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `physics/secondquant/test_bosonic_basis.py::test_fixed_basis_sequence_levels_errors[levels0]` — `%`-formatting error text: Bela omits CPython’s argument counts.
- `physics/secondquant/test_bosonic_basis.py::test_fixed_basis_sequence_levels_errors[levels2]` — `%`-formatting error text: Bela omits CPython’s argument counts.
- `sets/test_conditionset.py::test_same_as_sympy[ConditionSet((x, y), x > 1, S.Integers**2).as_relational(z)]` — Unpacking a non-iterable `Symbol`: Bela names the `Lambda`; CPython reports `Value`.
- `utilities/test_iterables_native_protocols.py::test_rotation_remainder_before_slice_index[items1-1.5-rotate_left]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `utilities/test_iterables_native_protocols.py::test_rotation_remainder_before_slice_index[items1-1.5-rotate_right]` — Slice-index error text: Bela includes `or None`; CPython omits it.
- `utilities/test_iterables_native_protocols.py::test_rotation_remainder_before_slice_index[items1-1.5-rotations]` — Slice-index error text: Bela includes `or None`; CPython omits it.

## Remaining reference/environment failures

- `physics/units/test_unit_system_native.py::test_extend_rejects_non_mapping_derived_units[sympy]` — the reference host lets the mapping’s `Missing(AttributeError)` escape from `__getitem__`; the test expects `TypeError`. Bela’s leg passes.
- `utilities/_compilation/tests/test_compilation.py::test_compile_sources` (must-pass SymPy guard) — importing the compiled module fails because its initializer does not return an extension module.
- `utilities/_compilation/tests/test_compilation.py::test_compile_link_import_strings` (must-pass SymPy guard) — importing the compiled `_sigmoid` module fails for the same reason.

## Standalone Rust check

The supplied full Rust run at `ad3ad2a5` passed 3,289 tests. The separate
`pydev` crate run below is not that workspace run: it exposes six baseline
failures. Restoring the affected Rust source to `ad3ad2a5` and running the same
packages, profile, and job budget reproduces all six with the same assertions.
The installed engine integration harness passes (117 passed, 2 ignored).
Scoped Clippy diagnostics in `bela-ball-eval` (`algebraic_zero.rs`) and
`bela-simplify` (generated traces and `fu/trig_split_filter.rs`) also reproduce
on the baseline. `bela-special` passes Clippy.

- `bela_simplify::fu::osborne_tests::both_exact_pr_29121_originals_have_no_unbound_rotation_dummy` — the strict comparison gets the uncontracted hyperbolic product rather than the expected closed form.
- `bela_simplify::nsimplify::tests::parses_identify_formulas` — displayed terms are in the opposite order (`sqrt(5)/2 + 1/2`).
- `bela_simplify::simplify::subexpr::tests::subexpr_ephemeral_dummy_requests_serial_replay` — no parallel region runs in the one-slot check.
- `bela_simplify::simplify::subexpr::tests::subexpr_serial_identity_units_and_caller_memos` — the standalone harness does not install the `bela-evalf` numeric hook.
- `hyperexpand_peel::strict_and_full_hyper_services_keep_the_same_elementary_answer` — the standalone harness does not install the `bela-evalf` numeric hook.
- `hyperexpand_peel::traversal_expands_hyper_before_meijer_and_retains_support_conditions` — the standalone harness does not install the `bela-evalf` numeric hook.
