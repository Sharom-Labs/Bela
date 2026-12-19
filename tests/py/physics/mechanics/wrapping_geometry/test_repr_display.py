"""Installed Rust-display codecs collect fields first and report unraisables."""

import sys

import pytest
from sympy_bela.sympy.physics.mechanics import ForceActuator, WrappingSphere


@pytest.mark.parametrize("cls", [WrappingSphere, ForceActuator])
def test_repr_reports_original_display_exception_as_unraisable(cls, monkeypatch):
    marker = ValueError("display marker")
    captured = []

    class Bad:
        def __str__(self):
            raise marker

    value = Bad()

    class Receiver:
        radius = point = force = pathway = value

    monkeypatch.setattr(sys, "unraisablehook", captured.append)
    text = cls.__repr__(Receiver())
    assert text.count("<unprintable Bad object>") == 2
    assert len(captured) == 2
    assert all(item.exc_value is marker and item.object is value for item in captured)
