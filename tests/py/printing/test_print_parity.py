"""The Python adapter's default path and the C adapter give byte-identical
results (just/coverage/print_parity.py): every printing function over the corpus
of SymPy's docstring example values, and every verifier case of the
shared operations, run both ways. The printing functions print through
the shared native printers by default (crates/bela-py/src/printing/shared.rs),
so for those inputs Python and C run one implementation; the known list
holds what still differs (where Python prints through its printer
classes)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "just"))

from just.coverage import print_parity


def test_no_new_differences():
    now = print_parity.current()
    known = print_parity.known()
    new = sorted(now - known)
    assert not new, "differences between Python and C:\n" + "\n".join(new[:40])
