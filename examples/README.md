# bela examples

SymPy's own example notebooks and demo scripts, set up to run on bela. They
are generated from a vendored copy of SymPy's examples repository (see
[Where they come from](#where-they-come-from) and
[Attribution](#attribution)) and changed as little as possible: the code
imports `bela` where it imported `sympy`, and selected demo scripts call an
expression variable `expr`, not `e`. The original examples remain intact. bela aims to give
exactly SymPy 1.14's results, and `tests/py/examples/test_examples*.py` check that it
does, cell by cell.

| Directory | What | Run with |
| --- | --- | --- |
| `jupyter/` | 20 notebooks (`.ipynb`) | Jupyter / JupyterLab / VS Code |
| `marimo/` | the same 20 notebooks as [marimo](https://marimo.io) apps (`.py`) | `marimo edit`, `marimo run`, or plain `python` |
| `scripts/` | 24 beginner, intermediate and advanced demo scripts | `python` |

For an offline static browser demo, see [wasm/](wasm/).

## Running them

From a checkout, after `just setup` (which installs the dev dependencies:
IPython, nbformat, marimo, matplotlib, NumPy and SciPy):

```sh
just examples                       # run everything headless and report
just examples spin density          # only the examples with these names

uv run jupyter lab examples/jupyter # Jupyter (install jupyterlab yourself)
uv run marimo edit examples/marimo/spin.py
uv run marimo run examples/marimo/spin.py     # as a read-only web app
uv run python examples/marimo/spin.py         # headless, as a script
uv run python examples/scripts/beginner/basic.py
```

`just examples` runs each Jupyter notebook cell by cell in an IPython shell
(as a kernel does), each marimo notebook as `python <file>`, and each script,
with matplotlib's off-screen Agg backend, and reports cells that raise.

The notebooks are stored **without outputs**: what they show is whatever the
installed bela computes, and the conformance tests (below) are what prove it
is SymPy's output, so stored outputs would only go stale.

## Where they come from

SymPy keeps its examples in
[sympy/sympy-notebooks](https://github.com/sympy/sympy-notebooks) (they
left SymPy's own repository in August 2024, after the `sympy-1.13.3` tag).
`upstream/` is a pristine copy of that repository at the commit
`upstream/UPSTREAM` names, upstream `LICENSE` included; nothing in it is
edited by hand. `jupyter/`, `marimo/` and `scripts/` are **generated** from
it, by `just examples-sync` (just/examples/examples_sync.py, using
just/examples/_example_generate.py), and `patches.toml` says how: which upstream
files become examples, which are left out and why, and every fix beyond
the mechanical changes below. Don't edit the generated files; change
`patches.toml` (or the generator) and regenerate.

```sh
just examples-sync                # fetch upstream's latest commit, show the
                                  # commits and files changed since ours,
                                  # replace upstream/, regenerate
just examples-sync --regenerate   # regenerate from upstream/ only
just examples-sync --check        # are the generated files current?
```

The fetch is read-only (GitHub's API and the commit's tarball, unpacked in
a temporary directory). A sync reports, and exits nonzero for, a fix whose
`old` text upstream no longer has, and an upstream file `patches.toml`
doesn't list yet. `tests/py/examples/test_examples.py` fails on either too, and when
a generated file isn't what the generator makes.

Included: all 20 notebooks (`notebooks/`, the beginner tutorial
`sympy_in_10_minutes` and the five `plot_*` notebooks, and one advanced and
two intermediate ones), and the scripts upstream's old `all.py` ran in a terminal, except
`advanced/pidigits.py` (interactive, and pure mpmath), plus
`beginner/plot_examples.py`. Left out (`patches.toml` lists each with its
reason): the windowed scripts (pyglet, GTK, interactive matplotlib windows),
the autowrap scripts (they compile C extensions with a system compiler), and
upstream's README, environment file and stylesheet.

### Changes from upstream

Mechanical, for every file:

* the name `sympy` in code (not in strings, comments or markdown) becomes
  `bela`: `import sympy`/`from sympy...` import bela, and a bare
  `import sympy` that the code uses as `sympy.X` reads `sympy_bela.X`;
* scripts listed under `expression-alias-scripts` use `expr` instead of the
  Python variable `e`; names inside strings do not change;
* notebooks are converted to nbformat 4.5 (heading cells become markdown
  headings), stored without outputs, with cell ids `<name>-<n>`; trailing
  newlines of code cells and trailing empty code cells are dropped.

Beyond that, only what SymPy 1.14 and a current Jupyter need to run the
code at all, each a recorded fix in `patches.toml`:

* `%load_ext sympyprinting` (an IPython extension SymPy removed long ago):
  `init_printing()`, which replaced it (density, fidelity, qubits, trace).
* Python 2 `print t.doit()`: `print(t.doit())` (density).
* The QFT demo builds its undefined `Re(M)` and `Im(M)` display labels
  explicitly so strict text parsing does not treat them as native notation.
* `%pylab inline` (gone from IPython): `from numpy import pi`, the one pylab
  name the notebook uses; `figsize` now comes from
  `IPython.core.pylabtools` instead of `matplotlib.pyplot` (fresnel_integrals).
* `from sympy.matrices.matrices import Matrix` (moved): `from sympy_bela.matrices
  import Matrix` (qubits, trace).
* `from sympy.physics.quantum.tests.test_sho1d import *` dropped: bela ships
  no SymPy test modules and the notebook uses nothing from it (sho1d_example).
* `N().rewrite('a')` and the like: `N.rewrite('a')`, since operators are no
  longer callable (sho1d_example).
* `polygon_integrate`, `distance_to_side` and `intersection` take one more
  argument than when the notebook was written; the calls pass it as the
  SymPy 1.14 docstrings do (IntegrationOverPolytopes).
* `mac.get_monomials_set()` (removed): `mac.get_monomials_of_certain_degree(mac.degree_m)`
  (Macaulay_resultant).
* schwarzschild used `exp`, `sin`, `simplify`, `f` and `g` without defining
  them; the first cell imports the first three and defines `f` and `g` as
  undefined functions.
* limit_examples_advanced: the limit of
  `exp(exp(exp(digamma(digamma(digamma(x))))))/x` runs for many minutes in
  SymPy 1.14, so that one cell is commented out.
* sympy_in_10_minutes: `%matplotlib notebook` (the classic Notebook's
  backend) becomes `%matplotlib inline`; the matplotlib style
  `seaborn-notebook` is `seaborn-v0_8-notebook` since matplotlib 3.6; the
  stylesheet the last cell loads is read from `../upstream/styles/`.
* the `plot_*` notebooks were written for an isympy session: the first cell
  also runs `from sympy import *` and `from sympy.abc import x, y`.
  plot_intro switched a finished plot to the text backend
  (`pt.backend = plot_backends['text']`), which SymPy 1.14 no longer allows;
  the cell makes the plot again with `backend=plot_backends['text']`.

Still failing exactly as in SymPy 1.14: in IntegrationOverPolytopes,
`plot_polytope` raises `NotImplementedError`, so the first demo cell and the
plotting cell stop there (`just examples` reports them as known).

Where bela shows itself, a cell cannot be SymPy's, and
`KNOWN_DIFFERENCES` in `tests/py/support/example_compare.py` lists those parts
(each must differ; everything else in the notebook must match):
sympy_in_10_minutes's `init_session()` banner (it names the package and
version), `help(integrate)` and `integrate??` (bela's docstring and source),
and plot_intro's `help(plot)` and the like. One is a bela bug: in
plot_colors, SymPy raises `AttributeError` when a `line_color` lambda applies
`sin` to the sampled array, and bela plots it (as in
`scripts/beginner/plot_examples.py`; the marimo version is a strict xfail).

### marimo versions

`marimo/<name>.py` is generated from `jupyter/<name>.ipynb` by
just/examples/_example_marimo.py, so both flavours have the same cells in the same
order, markdown as markdown cells. marimo requires a few mechanical changes
to code cells:

* `from M import *` (not allowed in marimo) lists the names the notebook uses;
* IPython's `_` (previous output) and `Out[n]` (the n-th cell's output)
  become a name, `out_<n>`, that the cell also assigns;
* IPython-only lines (magics such as `%matplotlib inline`, `name??` help)
  become comments;
* a name one cell imports twice keeps only its last import;
* a variable defined in several cells is renamed (`p_1`, `p_2`, ...) by
  marimo's own converter, which also reformats those cells (dropping their
  comments), makes single-cell temporaries cell-private (`_t`), drops imports
  an earlier cell already made, and adds an `import marimo as mo` cell for
  the markdown.

What a marimo app can't do that a Jupyter kernel can is a `marimo-patch`
fix in `patches.toml`: sympy_in_10_minutes's `init_session()` (which sets
up an IPython session) becomes what it does, the imports, common symbols
and `init_printing()`.

## Conformance tests

`tests/py/examples/test_examples.py` (Jupyter), `test_examples_marimo.py` and
`test_examples_scripts.py` run every example with bela and with SymPy (the
same source with its `bela` imports importing `sympy`) in fresh processes,
and compare each cell: printed text, displays and paged help (`name?`) in order (the text/plain
and text/latex forms; whether an image is shown), warnings, the error's type
and message, and the result's repr and str. Only things that legitimately
differ are normalised: object addresses, set element order (it follows
hashes), file paths and the package name in error messages. SymPy's records
are cached reference answers. The marimo tests also check that each marimo
file is what the generator makes from its Jupyter notebook, and that every
marimo cell's output is the value the Jupyter cell shows.

## Attribution

`upstream/` is a copy of [sympy/sympy-notebooks](https://github.com/sympy/sympy-notebooks),
Copyright (c) 2016 SymPy Development Team, under the 3-clause BSD license in
[upstream/LICENSE](upstream/LICENSE). The notebooks and scripts are derived
from it, and from SymPy's `examples/` directory it came from, Copyright (c)
2006-2023 SymPy Development Team, used under the 3-clause BSD license
reproduced in [LICENSE-SymPy](LICENSE-SymPy).
