"""Constructor fields and general integer-index protocols of sparse parents."""

from _native_case_types import RG

CASES = [("PolyRing.__getnewargs__", [RG(spec)], {}) for spec in ("ZZ[x,y]", "QQ[x]")]
