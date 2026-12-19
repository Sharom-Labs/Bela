"""The low-level glyph helpers follow stdout's encoding at first import."""

import json
import os
import subprocess
import sys

import pytest


@pytest.mark.parametrize("encoding", ["ascii", "utf-8"])
def test_pretty_glyphs_follow_initial_stdout_encoding(encoding):
    outputs = []
    for library in ("sympy", "sympy_bela"):
        script = f"""import json
from {library}.printing.pretty import pretty_symbology as glyphs
print(json.dumps([
    glyphs.pretty_use_unicode(), glyphs.hobj('-', 4),
    glyphs.pretty_atom('Pi', 'pi'), glyphs.xobj('(', 3),
]))
"""
        result = subprocess.run(
            [sys.executable, "-c", script],
            env=dict(os.environ, PYTHONIOENCODING=encoding),
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )
        outputs.append(json.loads(result.stdout))
    assert outputs[0][0] == (encoding == "utf-8")
    assert outputs[1] == outputs[0]


def test_unicode_query_set_and_try(monkeypatch):
    from sympy_bela.sympy.printing.pretty import pretty_symbology as native

    initial = native.pretty_use_unicode()
    try:
        assert isinstance(initial, bool)
        native.pretty_use_unicode(False)
        assert native.pretty_use_unicode(True) is False
        assert native.pretty_use_unicode() is True
        monkeypatch.setattr(sys, "stdout", type("Output", (), {"encoding": None})())
        assert native.pretty_try_use_unicode() is None
    finally:
        native.pretty_use_unicode(initial)
