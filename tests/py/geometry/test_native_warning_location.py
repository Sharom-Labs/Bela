"""Native geometry warnings identify the user call, not its caller's frame."""

import inspect
import warnings

from sympy_bela.sympy import Polygon


def test_polygon_distance_warning_points_to_user_call():
    p = Polygon((0, 0), (1, 0), (1, 1))
    q = Polygon((0, 0), (0, 1), (1, 1))
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        line = inspect.currentframe().f_lineno + 1
        p.distance(q)
    assert len(caught) == 1
    assert caught[0].category is UserWarning
    assert "Polygons may intersect producing erroneous output" in str(caught[0].message)
    assert caught[0].filename == __file__
    assert caught[0].lineno == line
