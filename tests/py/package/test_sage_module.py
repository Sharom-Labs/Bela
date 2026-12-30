"""The module for SageMath stays out of the way without SageMath."""

import importlib.util
import subprocess
import sys

import pytest


def test_the_package_does_not_import_the_module():
    code = (
        "import sys, sympy_bela, sympy_bela.sympy\n"
        "print([name for name in sys.modules if name.startswith('sympy_bela.sage')])"
    )
    done = subprocess.run(
        [sys.executable, "-c", code], capture_output=True, text=True, check=True
    )
    assert done.stdout.strip() == "[]"


@pytest.mark.skipif(
    importlib.util.find_spec("sage") is not None, reason="SageMath is installed"
)
def test_without_sagemath_the_import_says_what_is_missing():
    with pytest.raises(ImportError, match="only inside SageMath"):
        import sympy_bela.sage  # noqa: F401
