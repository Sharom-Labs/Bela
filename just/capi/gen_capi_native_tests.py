# /// script
# requires-python = ">=3.12"
# ///
"""Generate tests/c/native_ops.c and native_ops/**/*.h: C API tests of the
shared native API's operations (`bela_op_call`), with expectations from
live SymPy 1.14. Generated case headers follow the reviewed catalog's API
hierarchy; native_ops.c retains the common harness and one test executable.

Every case is evaluated three ways before it is written:

- live SymPy (the expected printed result, or exception class and message);
- bela's Python API, which must agree byte for byte (both adapters run
  the same shared descriptor and kernel, so this is the Python-API check);
- the generated C test then runs the case through `bela_op_call` and
  compares with the same expectation (`just test-c`).

A case names the operation as the shared table does (`limit`,
`Expr.series`, `MatrixBase.rref`), its positional arguments and keywords.
An argument is written as SymPy source: `E("...")` passes a parsed
expression (a receiver must be one), `M("((1, 2), (3, 4))")` an explicit
matrix, a plain string is passed as a C string (an expression parameter
parses it as `sympify` does), and Python ints and bools pass as such.

Runs under the project's `.venv` (SymPy and the built bela), re-executing
itself there if needed.

Cases: the seed list in ``just/_capi_native_tests/cases.py``, plus the logical
modules under ``tests/corpora/native_cases/`` (loaded by ``just/native/_native_cases.py``; reviewed
by hand or appended by ``just/native/native_migrate.py --write-cases``).

Usage: uv run just/capi/gen_capi_native_tests.py [--check]
       uv run just/capi/gen_capi_native_tests.py --verify [OP...]

``--verify`` is the bulk verifier: it runs the cases of the named
operations (all without names) through live SymPy and bela's Python API
and lists every disagreement, without writing the C file.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from _capi_native_tests import *
from _capi_native_tests.cli import main

if __name__ == "__main__":
    main()
