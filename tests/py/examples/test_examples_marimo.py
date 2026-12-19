"""The marimo notebooks (examples/marimo/) are the Jupyter notebooks'
cells, and give SymPy's answers.

* Each file is what just/examples/_example_marimo.py generates from its Jupyter
  notebook (``just examples-sync --regenerate``): the same cells in the
  same order, markdown as markdown, code changed only where marimo requires
  (and by the marimo-only fixes in examples/patches.toml).
* Run as ``App.run()`` runs it, each notebook's cell outputs (repr and str),
  printed text, warnings and error are SymPy's.
* Each code cell's output is the value the Jupyter cell shows.
"""

import ast
import json

import pytest
from example_compare import (
    EXAMPLES,
    JUPYTER,
    MARIMO,
    assert_same,
    generated,
    ids,
    bela_record,
)


def test_one_marimo_notebook_per_jupyter_notebook():
    assert [p.stem for p in MARIMO] == [p.stem for p in JUPYTER]


def _marimo_cells(path):
    """(kind, source) of each cell in a marimo file, skipping the
    ``import marimo as mo`` cell the converter adds."""
    cells = []
    for node in ast.parse(path.read_text(encoding="utf-8")).body:
        if isinstance(node, ast.FunctionDef) and any(
            "app.cell" in ast.unparse(d) for d in node.decorator_list
        ):
            body = ast.unparse(node.body)
            if body.startswith("mo.md("):
                cells.append("markdown")
            elif body != "import marimo as mo\nreturn (mo,)":
                cells.append("code")
    return cells


@pytest.mark.parametrize("path", JUPYTER, ids=ids(JUPYTER))
def test_marimo_notebook_has_the_jupyter_cells(path):
    marimo = EXAMPLES / "marimo" / f"{path.stem}.py"
    kinds = [
        "code" if c["cell_type"] == "code" else "markdown"
        for c in json.loads(path.read_text(encoding="utf-8"))["cells"]
    ]
    assert _marimo_cells(marimo) == kinds


# A marimo app's record is one run: where SymPy stops at an error, all of
# it differs.
KNOWN = {}


def _param(path):
    reason = KNOWN.get(path.name)
    marks = [pytest.mark.xfail(strict=True, reason=reason)] if reason else []
    return pytest.param(path, id=ids([path])[0], marks=marks)


def test_known_failures_exist():
    assert set(KNOWN) <= {p.name for p in MARIMO}


@pytest.mark.parametrize("path", [_param(p) for p in MARIMO])
def test_marimo_notebook_matches_sympy(path, sympy_reference, stored_sympy_reference):
    assert_same("marimo", path, sympy_reference, stored=stored_sympy_reference)


# A marimo app's outputs are the cells' values at the end of the run, a
# Jupyter cell's result is its value when the cell ran: they differ for a
# value a later cell changes in place. {notebook: {cell: why}}
MUTATED_LATER = {
    "plot_intro.ipynb": {
        22: "the next two cells extend the plot `p` in place",
        23: "the next cell extends the plot `p` in place",
    },
}


@pytest.mark.parametrize("path", JUPYTER, ids=ids(JUPYTER))
def test_marimo_outputs_are_the_jupyter_results(path):
    """Cell by cell, the marimo output is the Jupyter cell's result."""
    file = EXAMPLES / "marimo" / f"{path.stem}.py"
    (marimo,) = bela_record("marimo", file)
    if marimo["error"]:
        pytest.skip(f"the marimo run stops at {marimo['error']['type']}")
    jupyter = iter(bela_record("jupyter", path))
    kinds = [
        c["cell_type"] for c in json.loads(path.read_text(encoding="utf-8"))["cells"]
    ]
    # After the `import marimo as mo` cell the converter adds for markdown.
    added = "import marimo as mo" in file.read_text(encoding="utf-8")
    outputs = marimo["outputs"][1:] if added else marimo["outputs"]
    assert len(outputs) == len(kinds)
    later = MUTATED_LATER.get(path.name, {})
    for i, (kind, output) in enumerate(zip(kinds, outputs)):
        if kind != "code":
            continue
        result = next(jupyter)["result"]
        if i in later:
            assert output != result, f"cell {i} now matches: drop it from MUTATED_LATER"
        else:
            assert output == result, f"cell {i}"
