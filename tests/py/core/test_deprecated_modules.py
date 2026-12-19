"""The deprecation warning of ``import sympy.core.compatibility`` points at
the importing line, as SymPy's does."""

import subprocess
import sys

from reference_outcome import expected_outcome

IMPORT_WARNING = """
import warnings
warnings.simplefilter("always")
with warnings.catch_warnings(record=True) as w:
    import {M}.core.compatibility
print([(x.category.__name__, x.filename, x.lineno) for x in w])
"""


def import_warning(M):
    out = subprocess.run(
        [sys.executable, "-c", IMPORT_WARNING.format(M=M)],
        capture_output=True,
        text=True,
        check=True,
    )
    return out.stdout.strip()


def test_compatibility_import_warns_at_importer(sympy_reference):
    expected = expected_outcome(
        sympy_reference, "import-compatibility-warning", lambda: import_warning("sympy")
    )
    assert import_warning("sympy_bela") == expected
