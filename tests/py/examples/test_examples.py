"""SymPy's example notebooks (examples/jupyter/) give SymPy's answers.

Each notebook runs cell by cell in an IPython shell (as a Jupyter kernel
runs it) with bela and with SymPy, and every code cell must show the same
thing: printed text and displays in order (text/plain and text/latex of each
mimebundle; only the presence of images), warnings, the error's type and
message, and the result's repr and str. Object addresses and the order of a
set's elements (which follows hashes) are normalised.

Every example is generated from SymPy's upstream examples, vendored in
examples/upstream/, with the fixes recorded in examples/patches.toml
(``just examples-sync``): the committed files must be what the generator
makes, and every recorded fix must still apply.

The marimo notebooks are checked in test_examples_marimo.py, the demo
scripts in test_examples_scripts.py.
"""

import pytest
from example_compare import EXAMPLES, JUPYTER, assert_same, generated, ids


def test_every_fix_applies_and_every_upstream_file_is_classified():
    _, problems = generated()
    assert not problems, "\n".join(problems)


def test_examples_are_generated_from_upstream():
    files, _ = generated()
    on_disk = {
        p.relative_to(EXAMPLES).as_posix()
        for d in ("jupyter", "marimo", "scripts")
        for p in (EXAMPLES / d).rglob("*")
        if p.is_file() and "__pycache__" not in p.parts
    }
    assert on_disk == set(files), "regenerate with `just examples-sync --regenerate`"
    stale = [
        rel
        for rel, text in sorted(files.items())
        if (EXAMPLES / rel).read_text(encoding="utf-8") != text
    ]
    assert not stale, f"{stale}: regenerate with `just examples-sync --regenerate`"


@pytest.mark.parametrize("path", JUPYTER, ids=ids(JUPYTER))
def test_jupyter_notebook_matches_sympy(path, sympy_reference, stored_sympy_reference):
    assert_same("jupyter", path, sympy_reference, stored=stored_sympy_reference)
