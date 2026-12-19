import importlib.metadata

import sympy_bela


def test_version_matches_package_metadata():
    assert sympy_bela.__version__ == importlib.metadata.version("sympy-bela")
