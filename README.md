# sympy-Bela

sympy-Bela is an independent, Rust-backed computer algebra system with a
SymPy-compatible Python API. It is not an official SymPy package.

## Install

In a uv project, run `uv add sympy-bela`. In an active Python environment,
run `python -m pip install sympy-bela`.

Bela requires Python 3.11 or newer. It does not require an installation of
SymPy. If a wheel is not available for your platform, building from source
requires a Rust toolchain.

## Opt-in SymPy imports

Add one import before anything in the process imports SymPy:

```python
import sympy_bela.auto
import sympy

x = sympy.Symbol("x")
assert sympy.diff(x**2, x) == 2*x
```

Subsequent `sympy` imports, including those from dependencies, use Bela.
The opt-in is inherited by Python children via `BELA_AUTO=1` when site
initialization is enabled. Remove that environment variable for a child
that should import real SymPy.

If a requested compatibility module is missing, Bela raises `ImportError`
instead of loading part of an installed SymPy. If SymPy is already loaded,
start a new process and import `sympy_bela.auto` first.

To use the compatibility API in just one module, import
`from sympy_bela import sympy` instead. It does not change how imports of
`sympy` resolve elsewhere. Values from the two libraries should not be mixed
as if they were interchangeable.

To use Bela in SageMath, see [Using Bela in
SageMath](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/sage.md).

To keep results in files, see [Saving
expressions](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/saving.md).

To evaluate a long expression many times, see [Fast numeric
functions](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/numeric-functions.md).

To solve partial differential equations, see [Partial differential
equations](https://github.com/Sharom-Labs/Bela/blob/main/docs/user/partial-differential-equations.md).

Bela is in alpha. The compatibility target is the SymPy 1.14 API, not a
claim of complete coverage.

The [change log](https://github.com/Sharom-Labs/Bela/blob/main/CHANGELOG.md)
says what is new, and which wrong answers were corrected.

## License

Bela is available under your choice of MIT, Apache 2.0, or BSD 3-Clause.
Third-party license notices are included with the distribution.
