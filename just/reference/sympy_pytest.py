# /// script
# requires-python = ">=3.12"
# ///
"""Run upstream pytest classes too (the function-suite scanner omits them).

Run through `just sympy-pytest physics/mechanics/tests/test_pathway.py`.
This is a throwaway process: the existing suite import redirect remains active
until exit. Source tests/assertions are unchanged; SymPy's infrastructure stays
real, exactly as in bench/sympy_suite.py. No source/project conftests are loaded.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import importlib.util


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+")
    parser.add_argument("--reference", action="store_true")
    parser.add_argument("--pytest-args", nargs=argparse.REMAINDER, default=[])
    args = parser.parse_args()
    import pytest

    spec = importlib.util.find_spec("sympy")
    if spec is None or spec.origin is None:
        parser.error("the SymPy oracle is not installed")
    base = Path(spec.origin).parent.resolve()
    files = []
    sources = []
    for selection in args.files:
        file, *selectors = selection.split("::")
        path = (base / file).resolve()
        if not path.is_relative_to(base) or not path.is_file():
            parser.error(f"not an installed SymPy test file: {file}")
        files.append("::".join([str(path), *selectors]))
        sources.append(path)
    if not args.reference:
        sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "bench"))
        from _sympy_redirect import install_redirect, native_external_test_source

        oracle_testing = __import__("sympy.testing.pytest", fromlist=["raises"])
        from sympy_suite import (
            accept_raises_arguments,
            accept_bela_deprecation_class,
            accept_bela_deprecations,
        )

        install_redirect([False])
        accept_raises_arguments(oracle_testing)
        accept_bela_deprecations(oracle_testing)
        # The redirect shims modules named sympy.*, including test packages.
        # Load the unchanged tests explicitly under their real names so pytest
        # sees their actual source file, fixtures, classes and parametrization.
        for path in dict.fromkeys(sources):
            relative = path.relative_to(base)
            name = "sympy." + ".".join(relative.with_suffix("").parts)
            module_spec = importlib.util.spec_from_file_location(name, path)
            module = importlib.util.module_from_spec(module_spec)
            # pytest probes package-level optional hooks. The suite's shims
            # deliberately return Missing for absent math names; those are not
            # pytest plugin/xunit hooks, so mark them absent on parent packages.
            parts = name.split(".")
            for i in range(1, len(parts)):
                parent = __import__(".".join(parts[:i]), fromlist=["__name__"])
                for hook in (
                    "pytest_plugins",
                    "setUpModule",
                    "tearDownModule",
                    "setup_module",
                    "teardown_module",
                ):
                    setattr(parent, hook, None)
            sys.modules[name] = module
            native_external = native_external_test_source(
                relative.as_posix(), path.read_text(encoding="utf-8")
            )
            if native_external is None:
                module_spec.loader.exec_module(module)
            else:
                exec(compile(native_external, str(path), "exec"), module.__dict__)  # noqa: S102 - import-only AST transport
            accept_bela_deprecation_class(module, relative.as_posix(), oracle_testing)
    raise SystemExit(
        pytest.main(["--noconftest", "-o", "addopts=", "-q", *files, *args.pytest_args])
    )


if __name__ == "__main__":
    main()
