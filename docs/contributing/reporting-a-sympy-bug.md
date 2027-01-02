# Document a verified difference from SymPy

A difference alone does not establish what result to expect. Search the
[evidence index](../known-differences-index.md) and existing issues before
adding a page. A documentation-only contribution need not change sympy-Bela
behavior or build its extension.

1. Minimize the input. Explain the correct result from definitions, exact
   arithmetic or a certified calculation independent of both engines. Exclude
   differences of convention and record domain restrictions or assumptions.
2. Save an executable witness (for example `witness.py`) and run it against
   an exact SymPy release in isolation. Assert the reference version and the
   observed outcome, including shape or type where it affects the claim.
   This command needs `git`, `just`, and `uv`, but not `just setup`:
   ```sh
   just slots -n 1 -- uv run --no-project --python 3.14 --with sympy==1.14.0 witness.py
   ```
3. Save the body in `evidence.md`, with the witness, command, exact observed
   result, independent argument and any upstream report or revision. Give the
   page a stable descriptive slug; do not use a number or edit legacy anchors.
   ```sh
   just add-known-difference descriptive-slug 'Descriptive title' evidence.md
   just gen-known-differences --check
   ```
   Review the individual page and generated index diff. The index check verifies
   structure, not the mathematical witness: report the witness result separately.
4. If this accompanies a Bela behavior change, also document the narrow
   exception in [known differences](../differences-from-sympy.md), and test the exact
   correction and neighboring cases without weakening compatibility guards.
