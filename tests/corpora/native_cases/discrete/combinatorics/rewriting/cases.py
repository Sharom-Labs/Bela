"""Shared confluence state, with confluent and nonconfluent presentations."""

from _native_case_types import RWS

S3 = (((0, 2),), ((1, 3),), ((0, 1), (1, 1), (0, 1), (1, 1)))
CASES = [
    ("RewritingSystem.make_confluent", [RWS()], {}),
    ("RewritingSystem.make_confluent", [RWS()], {"check": True}),
    ("RewritingSystem.make_confluent", [RWS(2, S3)], {"check": True}),
    ("RewritingSystem.make_confluent", [RWS(2, S3)], {}),
    ("RewritingSystem.make_confluent", [RWS(0, ())], {}),
    ("RewritingSystem._check_confluence", [RWS()], {}),
    ("RewritingSystem._check_confluence", [RWS(2, S3)], {}),
]
