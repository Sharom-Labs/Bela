"""Shared bridge for historical producers that use script-local imports."""

import importlib
import sys
from pathlib import Path

FUZZING = Path(__file__).resolve().parents[2]


def load(family, module="run"):
    sys.path.insert(0, str(FUZZING / f"{family}_hunt"))
    return importlib.import_module(module)


def cases(family, *, installed=False, unwrap=False):
    module = load(family)
    engine = module.installed() if installed else module.backend("sympy_bela")

    def run(case):
        result = module.replay(module.Case(**case), engine)
        return result["sympy_bela"] if unwrap else result

    return run, lambda: None
