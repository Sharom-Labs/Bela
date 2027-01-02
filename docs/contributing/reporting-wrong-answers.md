# Report a suspected wrong answer

Search the [known differences](../differences-from-sympy.md) and existing issues in this repository. Then open a GitHub issue with:

1. A small runnable Python example using `import sympy_bela.sympy as sympy`.
2. The sympy-Bela version and the observed result or error.
3. The expected result and why it is correct. State the domain and any assumptions. If the result is a proposed root or antiderivative, show what happens when you substitute it or differentiate it.

Remove private paths, inputs, and credentials before sharing the example. Compare with SymPy in a separate process so the two libraries do not share objects or import aliases. If evidence establishes that SymPy's result is wrong, see [reporting a verified SymPy bug](reporting-a-sympy-bug.md).
