# Supported Python versions

## Supported range

| | Versions |
| --- | --- |
| bela (`requires-python`) | CPython **3.11 and later** |
| Wheel | One full-ABI CPython 3.11 wheel and one `cp312-abi3` wheel per platform (PyO3 `abi3-py312`) for CPython ≥ 3.12 |
| Runtime dependency | `mpmath>=1.1.0,<1.5` (SymPy 1.14 itself allows only mpmath below 1.4; installed together, mpmath stays at 1.3) |
| SymPy 1.14 (the reference) | CPython ≥ 3.9; classifiers up to 3.13, runs on 3.14 and 3.15 |
| Free-threaded builds (`3.13t`, `3.14t`) | not supported: abi3 extensions don't load there. 3.15's `abi3t` (PEP 803, PyO3's `abi3t-py315`) is the planned route |
| PyPy, GraalPy | not supported (no abi3) |

bela follows the interpreter it runs on wherever SymPy's observable
behavior comes from CPython itself, so its answers, messages and
warnings match SymPy 1.14 *on the same Python version*.

## Choosing the native wheel allocator

Native wheels use mimalloc for the Rust extension, not for CPython. To build
an ABI3 wheel with the system allocator instead, keep the ABI feature but
omit mimalloc:

```sh
maturin build --no-default-features --features=abi3-py312 -i 3.12
```

For a CPython 3.11 wheel, the release build uses
`maturin build --no-default-features --features=mimalloc -i 3.11`. Omit
`--features=mimalloc` for the system allocator. This is a build-time choice,
not an environment switch for an installed wheel. WASM keeps its existing
allocator regardless of the Cargo feature.

## Running the matrix

```
just test-python-matrix                       # 3.11, 3.12, 3.13, 3.14, 3.15
just test-python-matrix --python 3.14.7 --python 3.13.3
just test-python-matrix --full                # all of tests/py, whole guards
just test-python-matrix --no-guard -- tests/py/core -q
```

`just/testing/test_python_matrix.py` builds a `cp311-cp311` wheel for CPython
3.11 and shares one `cp312-abi3` wheel across newer interpreters. For each
interpreter it:

1. finds it with `uv python find --system` (installing it with `uv python
   install` when missing, unless `--no-install`);
2. installs the wheel alone into a bare environment and runs a smoke check
   (catches undeclared runtime dependencies);
3. creates a throwaway environment under `target/python-matrix/`, installs
   `uv.lock`'s dependencies and the wheel (when a dependency has no wheel
   for a pre-release and fails to build, the others are installed one by
   one and the missing ones are listed);
4. runs the selection through `just/testing/test_python.py` with SymPy references
   computed live by the same interpreter (`--reference-mode=live`);
5. deletes the environment (`--keep` keeps it).

The default selection excludes the costliest comparison suites and limits
the SymPy-suite guard to selected modules. The run reports pass/fail counts
and writes JUnit XML and `summary.json` under `target/python-matrix/`.

The reference cache (`~/.cache/bela/reference-cache`, shared by all checkouts,
or `$BELA_REFERENCE_CACHE`) keys every entry by the full `sys.version`, so cached SymPy answers are never reused across interpreter
versions; the matrix bypasses it anyway.

## Version-specific behavior bela reproduces

`bela_core::cpython` holds the followed CPython minor version (set by the
binding at import from `sys.version_info`; C API users get 3.14's).

- **`list.sort` with unordered keys** (NaN, mixed Float/Rational keys):
  3.13 changed `count_run` (equal elements extend a descending run). bela's
  port (`order/py_sort.rs`) follows 3.12's run detection on 3.12.
- **Built-in error messages** (`bela_core::cpython`,
  `crates/bela-py/src/cpython_messages.rs`): 3.14 reworded
  - zero division: `integer division or modulo by zero`, `integer modulo by
    zero`, `float division by zero`, `float floor division by zero`, `float
    modulo` (3.12) / `float modulo by zero` (3.13), `float divmod()`,
    `complex division by zero` all became `division by zero`; `0.0 cannot be
    raised to a negative power` became `zero to a negative power`;
  - `list.index`: `<repr> is not in list` became `list.index(x): x not in list`;
  - unpacking: `too many values to unpack (expected 2)` gained `, got 3`;
  - `math` domain errors: `math domain error` became specific messages
    (`expected a positive input`, `expected a nonnegative input, got -1.0`, ...);
  - 3.15 added argument counts to `%`-formatting errors (`not enough
    arguments for format string (got 0)`, `not all arguments converted
    during string formatting (required 1, got 2)`).

  Engine code writes the spelling that maps losslessly to every version
  (the per-operation 3.12/3.13 zero-division messages, `<repr> is not in
  list`, 3.14's unpacking and math messages, 3.15's `%`-format counts); the
  binding rewords it (`zero_division_message`, `value_message`,
  `type_message`). `Number.__mod__` by zero writes the Python operation
  SymPy reaches (`integer modulo by zero` for Integer and Float operands,
  `integer division or modulo by zero` for a Rational, mpmath's bare error
  for `Float % Float(0)`).
- **Integers too large to create:** 3.14 limits an integer to
  `(INT64_MAX - 1) / 30` digits and raises `OverflowError: too many digits
  in integer` beyond. 3.12/3.13 allow `(PY_SSIZE_T_MAX - 24) / 4` digits, so
  a left shift between the two limits (`1 << 2**64`, which mpmath's
  `man << exp` hits for `2**64`-sized exponents and working precisions)
  attempts the allocation and raises a bare `MemoryError`. `bela_mp::int::
  check_shl` computes the result's digit count as `long_lshift1` does;
  the middle range is `MpError::ShiftOverflow` / `PolyError::ShiftOverflow`
  / `Error::ShiftOverflow`, raised per version by the binding
  (`cpython_messages::shift_overflow`). A working precision too large for
  an `i64` is classified as `1 << prec`.
- **Complex multiplication rounding:** before 3.14, `_Py_c_prod` computed
  each part as one C expression (`a.real*b.real - a.imag*b.imag`), which
  clang on arm64 (python.org's and uv's macOS builds) contracts into fused
  multiply-adds; 3.14 rounds the four products separately. `as_terms()`'s
  complex coefficient keys then differ in the last bits (a mathematically
  real product keeps a `-5.7e-18j`, an overflowing one gives `inf+nanj`
  instead of `inf+infj`), which reorders `as_ordered_terms()`, `str` and
  `latex` of `tribonacci(Rational(1, 3)).rewrite(sqrt)`, quintic `roots`
  and expanded overflowing powers like `(3+I)**((6+E)**3)`. Whether and
  how an interpreter fuses is a property of its build, so the binding
  multiplies probe operands with the running interpreter at import and
  picks the matching `ProductForm` (`crates/bela-py/src/cpython_complex.rs`,
  `bela_core::order::python_complex`).
- **Deprecation-warning stack levels:** before 3.14, `warnings.warn`'s
  `skip_file_prefixes` doesn't skip frames on the way to the target frame,
  so `sympy_deprecation_warning` counts bela's module-loader frames itself
  (`python/sympy_bela/utilities/exceptions.py`).
- **Complex arithmetic with infinities:** 3.14's mixed real/complex
  arithmetic (`bela_core::order::python_complex::set_infinity_recovery`)
  and 3.14's unpacking counts in `physics.units`
  (`set_detailed_unpack_errors`) were already version-aware.
- **CPython 3.13 GC bug (every release through 3.13.12, and 3.14.0;
  fixed in 3.14.x):** the cyclic GC clears the values of a materialized
  inline `__dict__` (repro: `tests/fixtures/cpython_gc_inline_dict_repro.py`).
  bela no longer keeps such dicts invisible to the GC
  (`crates/bela-py/src/node_state.rs`). The default matrix's 3.13 and the
  development environment's 3.14.0 are both affected interpreters.

## Known remaining differences

- Engine sites that already write 3.14's `list.index(x): x not in list`
  (`matrix/det.rs`, `physics/quantum/gate/qasm.rs`) can't show 3.12/3.13's
  `<repr> is not in list`; each needs the operand's repr.
- `nsimplify(x, rational=True, tolerance=0.0)`: SymPy's `1/tolerance` says
  `float division by zero` on 3.12/3.13 for a float tolerance; bela's
  options carry the tolerance as an `f64` only and say `division by zero`
  (right for an int tolerance and on 3.14).
- The C API (`bela_core::api`) follows 3.14's messages; `api/misc.rs`'s
  `is_nthpow_residue`/`nthroot_mod` write `division by zero` directly.
- Complex products are probed only for the three forms seen in practice
  (plain, and either product fused); an interpreter built with another
  contraction falls back to plain rounding.
- 3.15 (alpha 7) changed other `%`-format messages (`format argument: %d
  requires a real number, not str`; no bela site writes one) and
  `f(**None)`'s message (`Value after ** must be a mapping, not NoneType`;
  bela follows this one). Recheck the 3.15 messages at its beta/rc.
- 3.15.0a7: the locked numpy, scipy, matplotlib and casadi wheels install
  but don't import (`unknown slot ID 85`: built for a later alpha), and
  numexpr has no wheel and fails to build. The matrix uninstalls
  dependencies that don't import, so their tests skip. Rerun when 3.15
  wheels exist.
- With `gmpy2` installed, SymPy's ground types (and so some messages and
  results) change; the matrix tests SymPy's pure-Python ground types only.

## Platform considerations

- `just/` scripts and the test harness use `pathlib`, `os.pathsep`,
  `sys.executable` and `venv/Scripts` vs `venv/bin`; locks use `fcntl` or
  `msvcrt`; `SIGALRM`/`setitimer`/`fork` uses are guarded and fall back
  (no per-test alarm on Windows: the test harness uses its
  hard timeout, `just/testing/pytest_hard_timeout.py`); the forkserver startup falls back to
  subprocesses where `forkserver` is unavailable.
- `justfile` sets `PYTHONUTF8=1` so files and child-process pipes are UTF-8
  on Windows before 3.15 (about a hundred `open`/`read_text` calls in the
  scripts use the default encoding).
- `.gitattributes` forces LF line endings, so golden files, guard lists
  and hashed sources are byte-identical in Windows checkouts.
- Rust: the only `cfg(target_os)` is macOS's `__sincos_stret`
  (`bela-mp`), with a portable fallback; `just test-c` links the static
  library with MSVC (`cl`) or `cc` and the platform's system libraries.

Only verifiable on those platforms: the abi3 wheel build and import
(manylinux/musllinux and MSVC), `just test-c` linking, `msvc`/`fcntl` slot
locks under contention, float `libm` results (Linux glibc and the MSVC CRT
may differ from macOS in the last bit, which SymPy inherits too, so
references must use the same platform and runtime), UTF-8 console output of
pretty printing on Windows terminals, and the per-test timeouts without
`SIGALRM`.
