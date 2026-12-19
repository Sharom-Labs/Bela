# Shared Python/C API cases

These are **reviewed test inputs**, not generated code. Each Python module
exports `CASES`; `just/native/_native_cases.py` discovers them in sorted path order.
Keep helper code outside this directory. Existing consumers import the cases
through `_native_cases_data`, which resolves to this fixture directory. Nested
directories are namespace packages, so new case modules need no registration
or per-directory boilerplate.

Organize cases by the owning API subsystem, not migration round or file length:

- `polys/`: polynomial operations, domains, rings, number fields, AGCA and
  domain matrices; `dense/` separates basic representation, arithmetic,
  algorithms and the `IPolys` ring-method bridge.
- `matrices/`: explicit matrices versus symbolic matrix expressions.
- `ntheory/`: primes, factorization, residues and other arithmetic.
- Other top-level modules follow SymPy's API module boundaries.

A logical module may be lengthy. Split further only when there is a meaningful
API boundary. Keep each operation's cases together, including error cases and
loop/comprehension-generated inputs. `just/native/_native_case_order.py` preserves the
pre-split evaluation schedule because existing differential tests are sensitive
to earlier calls. Its counts refer to cases, not source lines; they do not
partition the source files. New cases appended to logical modules run after that
historical prefix automatically. If removing cases, review that schedule too.
Generated C headers keep the same execution order via small functions called
from the common harness.

`just/native/native_migrate.py --write-cases` routes harvested cases by their canonical
SymPy name using `just/native/_native_case_layout.py`. Keep that routing consistent with
the catalog when moving an operation.

`just/capi/gen_capi_native_tests.py` verifies these cases through SymPy and bela and
emits **generated, do-not-edit** headers under `tests/c/native_ops/` with the same
logical hierarchy. `tests/c/native_ops.c` remains the single executable's common
harness. The C runner already fingerprints all test headers, so a changed group
invalidates its cached build. `--check` checks every generated file and rejects
stale headers too.

Owner relocations may keep a historical logical case ID while moving its source
and generated header. `_native_case_layout.CASE_PATHS` lists those exact
exceptions; unmapped IDs keep their existing paths. Catalog discovery sorts the
logical IDs, and both case writers and the C renderer use the same mapping.
Thus moving a fixture cannot reorder the case stream or rename C test functions.
