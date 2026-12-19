# /// script
# requires-python = ">=3.12"
# dependencies = ["pytest"]
# ///
"""One-worker pytest srepr census. Set FU_TRACE; load with -p.

Keep raw strings, with an additional view calibrated for process-local automatic
Dummy bases. The fu-serial verification matched every raw string without needing
that normalization. Run each build in a separate process with the same seed.
"""

import functools
import json
import os
import random
import re
from pathlib import Path

import pytest

CURRENT = None
ROWS = []
BASE = 0
ORIGINAL = None


def pytest_sessionstart(session):
    global BASE, ORIGINAL
    import sympy_bela as _native_root
    import sympy_bela.sympy as s

    random.seed(0)
    n = s.Dummy._count
    probe = s.Dummy("_fu_serial_calibration")
    BASE = int(probe.dummy_index) - n
    s.Dummy._count = n
    ORIGINAL = s.srepr

    @functools.wraps(ORIGINAL)
    def traced(value, *args, **kwargs):
        result = ORIGINAL(value, *args, **kwargs)
        if CURRENT:
            count = s.Dummy._count
            normalized = re.sub(
                r"dummy_index=(\d+)",
                lambda m: (
                    "dummy_index=AUTO+" + str(int(m[1]) - BASE)
                    if BASE <= int(m[1]) < BASE + count
                    else m[0]
                ),
                result,
            )
            ROWS.append({"raw": result, "canonical": normalized})
        return result

    s.srepr = traced
    output = Path(os.environ["FU_TRACE"])
    output.parent.mkdir(parents=True, exist_ok=True)
    native = __import__("sympy_bela._sympy_bela", fromlist=[""])
    output.write_text(
        json.dumps(
            {
                "meta": True,
                "package": _native_root.__file__,
                "native": native.__file__,
                "dummy_base": BASE,
            }
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item, nextitem):
    global CURRENT, ROWS
    CURRENT = item.nodeid
    ROWS = []
    yield
    with Path(os.environ["FU_TRACE"]).open("a") as f:
        f.write(json.dumps({"test": CURRENT, "outputs": ROWS}) + "\n")
    CURRENT = None
    ROWS = []
