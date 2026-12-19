"""Cached SymPy outcomes for tests that compare the oracle's exception name.

``ReferenceCache.expected`` never stores an ``ERR <Name>`` outcome, since an
unexpected error must not become a persistent expected answer. A test that
explicitly compares SymPy's exception name with bela's opts in here: an
``ERR`` outcome SymPy itself returned is cached like any other answer. A
raised exception (crash, hang, timeout, broken child) still escapes
uncached. The recursion limit and this module's source join the case.
bela always runs live.
"""

import hashlib
import sys
from pathlib import Path

PREFIX = "known-reference-error:"
SOURCE = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()


def expected_outcome(cache, case, compute):
    def encoded():
        value = compute()
        if isinstance(value, str) and value.startswith("ERR "):
            return PREFIX + value
        return value

    value = cache.expected([SOURCE, case, sys.getrecursionlimit()], encoded)
    return value.removeprefix(PREFIX)
