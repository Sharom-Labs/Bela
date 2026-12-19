"""Exact #514 display adoptions; keep upstream references and srepr intact."""

import json
from pathlib import Path

_EDITS = json.loads(Path(__file__).with_suffix(".json").read_text(encoding="utf-8"))


def display_expected(module, reference):
    """Replace reviewed reference strings, not values from the implementation."""
    edits = _EDITS[module.rsplit(".", 1)[-1]]

    def adapt(value):
        if isinstance(value, str):
            if value in edits:
                return edits[value]
            # The parity helpers may include the structural serialization before
            # the display. It must still match upstream byte for byte.
            structural, separator, text = value.partition(" | ")
            if separator and text in edits:
                return structural + separator + edits[text]
        elif isinstance(value, tuple):
            return tuple(map(adapt, value))
        elif isinstance(value, list):
            return list(map(adapt, value))
        return value

    return adapt(reference)
