"""Owner case namespace; retain N3's unmoved ``discrete.py`` catalog."""

# prep-N6: do not move or edit another lane's transform/recurrence cases.
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path

_spec = spec_from_file_location(__name__ + "._legacy", Path(__file__).parent / "transforms/discrete.py")
assert _spec is not None and _spec.loader is not None
_legacy = module_from_spec(_spec)
_spec.loader.exec_module(_legacy)
CASES = _legacy.CASES
