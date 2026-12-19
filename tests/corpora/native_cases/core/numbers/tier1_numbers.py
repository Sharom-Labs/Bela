"""Unchecked construction on its documented domain; division-policy toggles."""

CASES = []
# Do not leave process-wide policy enabled for subsequent generated cases.
CASES.extend([("seterr", [], {}), ("seterr", [], {"divide": True}), ("seterr", [], {})])
