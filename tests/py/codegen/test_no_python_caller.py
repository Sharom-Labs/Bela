"""Functions that look at the calling frame, called with no Python frame
above them, as from a program that embeds Python."""

import _thread
import queue
import sys

import pytest

from sympy_bela.sympy import Q, ask, lambdify, var
from sympy_bela.sympy.abc import x, y


def _raised(monkeypatch, function, *args):
    """The exception of ``function(*args)`` run as the first frame of a thread."""
    done = queue.Queue()
    monkeypatch.setattr(sys, "unraisablehook", lambda u: done.put(u.exc_value))
    _thread.start_new_thread(function, args)
    try:
        return done.get(timeout=0.05)
    except queue.Empty:
        return None


@pytest.mark.parametrize(
    ("function", "args"),
    [(lambdify, ((x,), x + 1)), (var, ("no_caller",)), (ask, (Q.positive(x),))],
)
def test_no_python_caller(monkeypatch, function, args):
    assert _raised(monkeypatch, function, *args) is None


def test_undecided_truth_without_a_caller(monkeypatch):
    assert isinstance(_raised(monkeypatch, (x < y).__bool__), TypeError)
