"""SymPy's ``sympy.plotting.series``: data series (computations in Rust).

The classes are shells: each method is a native function taking the series.
"""

from functools import partialmethod as _m

from sympy_bela._sympy_bela.plotting import series as _s
from sympy_bela._sympy_bela.plotting.series import (
    _adaptive_eval,
    _detect_poles_numerical_helper,
    _detect_poles_symbolic_helper,
    _get_wrapper_for_expr,
    _set_discretization_points,
    _uniform_eval,
    centers_of_faces,
    centers_of_segments,
    flat,
)

__all__ = [
    "BaseSeries",
    "ContourSeries",
    "GenericDataSeries",
    "ImplicitSeries",
    "Line2DBaseSeries",
    "Line3DBaseSeries",
    "LineOver1DRangeSeries",
    "List2DSeries",
    "Parametric2DLineSeries",
    "Parametric3DLineSeries",
    "ParametricLineBaseSeries",
    "ParametricSurfaceSeries",
    "SurfaceBaseSeries",
    "SurfaceOver2DRangeSeries",
    "_adaptive_eval",
    "_detect_poles_numerical_helper",
    "_detect_poles_symbolic_helper",
    "_get_wrapper_for_expr",
    "_set_discretization_points",
    "_uniform_eval",
    "centers_of_faces",
    "centers_of_segments",
    "flat",
]


class BaseSeries:
    """Base class for the data objects containing stuff to be plotted."""

    is_2Dline = False
    is_3Dline = False
    is_3Dsurface = False
    is_contour = False
    is_implicit = False
    is_interactive = False
    is_parametric = False
    is_generic = False
    is_vector = False
    is_2Dvector = False
    is_3Dvector = False
    _N = 100

    def __init__(self, *args, **kwargs):
        _s._base_init(self, kwargs)

    _block_lambda_functions = _m(_s._block_lambda_functions)
    _check_fs = _m(_s._check_fs)
    _create_lambda_func = _m(_s._create_lambda_func)
    _update_range_value = _m(_s._update_range_value)
    _create_discretized_domain = _m(_s._create_discretized_domain)
    _create_discretized_domain_helper = _m(_s._create_discretized_domain_helper)
    _evaluate = _m(_s._evaluate)
    _aggregate_args = _m(_s._aggregate_args)
    _line_surface_color = _m(_s._line_surface_color)
    _post_init = _m(_s._post_init)
    _discretize = staticmethod(_s._discretize)
    _correct_shape = staticmethod(_s._correct_shape)
    eval_color_func = _m(_s.eval_color_func)
    get_data = _m(_s._base_get_data)
    get_label = _m(_s.get_label)
    _apply_transform = _m(_s._apply_transform)
    _str_helper = _m(_s._str_helper)

    expr = property(lambda self: self._expr, _s._set_expr)
    is_3D = property(
        lambda self: any([self.is_3Dline, self.is_3Dsurface, self.is_3Dvector])
    )
    is_line = property(lambda self: any([self.is_2Dline, self.is_3Dline]))
    line_color = property(
        lambda self: self._line_color,
        lambda self, v: self._line_surface_color("_line_color", v),
    )
    surface_color = property(
        lambda self: self._surface_color,
        lambda self, v: self._line_surface_color("_surface_color", v),
    )
    n = property(lambda self: self._n, _s._set_n)
    params = property(
        lambda self: self._params, lambda self, p: setattr(self, "_params", p)
    )
    scales = property(lambda self: self._scales, _s._set_scales)
    rendering_kw = property(lambda self: self._rendering_kw, _s._set_rendering_kw)
    label = property(
        lambda self: self.get_label(),
        _s._set_label,
    )
    ranges = property(lambda self: self._ranges, _s._set_ranges)

    def _get_wrapped_label(self, label, wrapper):
        return wrapper % label


class Line2DBaseSeries(BaseSeries):
    """A base class for 2D lines."""

    is_2Dline = True
    _dim = 2
    _N = 1000

    def __init__(self, **kwargs):
        super().__init__(**kwargs)
        _s._line2d_init(self, kwargs)

    get_data = _m(_s._line2d_get_data)
    get_segments = _m(_s._line_get_segments)
    get_color_array = _m(_s._line_color_array)
    _insert_exclusions = _m(_s._insert_exclusions)
    var = property(lambda self: self.ranges[0][0] if self.ranges else None)
    start = property(lambda self: _s._range_end(self, 1))
    end = property(lambda self: _s._range_end(self, 2))
    xscale = property(
        lambda self: self._scales[0], lambda self, v: setattr(self, "scales", v)
    )


class List2DSeries(Line2DBaseSeries):
    """Representation for a line consisting of list of points."""

    def __init__(self, list_x, list_y, label="", **kwargs):
        super().__init__(**kwargs)
        _s._list2d_init(self, list_x, list_y, label, kwargs)

    def __str__(self):
        return "2D list plot"

    _get_data_helper = _m(_s._list2d_data)
    _eval_color_func_and_return = _m(_s._eval_color_func_and_return)


class LineOver1DRangeSeries(Line2DBaseSeries):
    """Representation for a line consisting of a SymPy expression over a range."""

    def __init__(self, expr, var_start_end, label="", **kwargs):
        super().__init__(**kwargs)
        _s._line1d_init(self, expr, var_start_end, label, kwargs)

    nb_of_points = property(
        lambda self: self.n[0], lambda self, v: setattr(self, "n", v)
    )
    __str__ = _m(_s._line1d_str)
    get_points = _m(_s._line1d_data)
    _adaptive_sampling = _m(_s._line1d_adaptive)
    _adaptive_sampling_helper = _m(_s._line1d_adaptive_helper)
    _uniform_sampling = _m(_s._line1d_uniform)
    _get_data_helper = _m(_s._line1d_data)


class ParametricLineBaseSeries(Line2DBaseSeries):
    is_parametric = True

    _set_parametric_line_label = _m(_s._set_parametric_line_label)
    get_label = _m(_s._parametric_get_label)
    _get_data_helper = _m(_s._parametric_data)
    _uniform_sampling = _m(_s._parametric_uniform)
    get_parameter_points = _m(_s._parameter_points)
    get_points = _m(_s._parametric_points)
    nb_of_points = property(
        lambda self: self.n[0], lambda self, v: setattr(self, "n", v)
    )


class Parametric2DLineSeries(ParametricLineBaseSeries):
    """Representation for a line consisting of two parametric SymPy expressions
    over a range."""

    is_2Dline = True

    def __init__(self, expr_x, expr_y, var_start_end, label="", **kwargs):
        super().__init__(**kwargs)
        _s._parametric_init(self, (expr_x, expr_y), var_start_end, label, kwargs)

    __str__ = _m(_s._parametric_str)
    _adaptive_sampling = _m(_s._parametric_adaptive)
    _adaptive_sampling_helper = _m(_s._parametric_adaptive_helper)


class Line3DBaseSeries(Line2DBaseSeries):
    """A base class for 3D lines."""

    is_2Dline = False
    is_3Dline = True
    _dim = 3

    def __init__(self):
        super().__init__()


class Parametric3DLineSeries(ParametricLineBaseSeries):
    """Representation for a 3D line consisting of three parametric SymPy
    expressions and a range."""

    is_2Dline = False
    is_3Dline = True

    def __init__(self, expr_x, expr_y, expr_z, var_start_end, label="", **kwargs):
        super().__init__(**kwargs)
        _s._parametric_init(
            self, (expr_x, expr_y, expr_z), var_start_end, label, kwargs
        )

    __str__ = _m(_s._parametric_str)
    get_data = _m(_s._parametric3d_data)


class SurfaceBaseSeries(BaseSeries):
    """A base class for 3D surfaces."""

    is_3Dsurface = True

    def __init__(self, *args, **kwargs):
        super().__init__(**kwargs)
        _s._surface_init(self, kwargs)

    _set_surface_label = _m(_s._set_surface_label)
    get_color_array = _m(_s._surface_color_array)


class SurfaceOver2DRangeSeries(SurfaceBaseSeries):
    """Representation for a 3D surface consisting of a SymPy expression and 2D
    range."""

    def __init__(self, expr, var_start_end_x, var_start_end_y, label="", **kwargs):
        super().__init__(**kwargs)
        _s._surface2d_init(self, expr, var_start_end_x, var_start_end_y, label)

    var_x = property(lambda self: self.ranges[0][0])
    var_y = property(lambda self: self.ranges[1][0])
    start_x = property(lambda self: _s._range_float(self, 0, 1))
    end_x = property(lambda self: _s._range_float(self, 0, 2))
    start_y = property(lambda self: _s._range_float(self, 1, 1))
    end_y = property(lambda self: _s._range_float(self, 1, 2))
    nb_of_points_x = property(lambda self: self.n[0], _s._set_n_first)
    nb_of_points_y = property(lambda self: self.n[1], _s._set_n_second)
    __str__ = _m(_s._surface2d_str)
    get_data = _m(_s._surface2d_data)

    def get_meshes(self):
        return self.get_data()


class ParametricSurfaceSeries(SurfaceBaseSeries):
    """Representation for a 3D surface consisting of three parametric SymPy
    expressions and a range."""

    is_parametric = True

    def __init__(
        self,
        expr_x,
        expr_y,
        expr_z,
        var_start_end_u,
        var_start_end_v,
        label="",
        **kwargs,
    ):
        super().__init__(**kwargs)
        _s._psurface_init(
            self,
            (expr_x, expr_y, expr_z),
            var_start_end_u,
            var_start_end_v,
            label,
            kwargs,
        )

    var_u = property(lambda self: self.ranges[0][0])
    var_v = property(lambda self: self.ranges[1][0])
    start_u = property(lambda self: _s._range_float(self, 0, 1))
    end_u = property(lambda self: _s._range_float(self, 0, 2))
    start_v = property(lambda self: _s._range_float(self, 1, 1))
    end_v = property(lambda self: _s._range_float(self, 1, 2))
    nb_of_points_u = property(lambda self: self.n[0], _s._set_n_first)
    nb_of_points_v = property(lambda self: self.n[1], _s._set_n_second)
    __str__ = _m(_s._psurface_str)
    get_data = _m(_s._psurface_data)

    def get_parameter_meshes(self):
        return self.get_data()[3:]

    def get_meshes(self):
        return self.get_data()[:3]


class ContourSeries(SurfaceOver2DRangeSeries):
    """Representation for a contour plot."""

    is_3Dsurface = False
    is_contour = True

    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        _s._contour_init(self, kwargs)


class GenericDataSeries(BaseSeries):
    """Represents generic numerical data."""

    is_generic = True

    def __init__(self, tp, *args, **kwargs):
        self.type = tp
        self.args = args
        self.rendering_kw = kwargs

    def get_data(self):
        return self.args


class ImplicitSeries(BaseSeries):
    """Representation for 2D Implicit plot."""

    is_implicit = True
    use_cm = False
    _N = 100

    def __init__(self, expr, var_start_end_x, var_start_end_y, label="", **kwargs):
        super().__init__(**kwargs)
        _s._implicit_init(self, expr, var_start_end_x, var_start_end_y, label, kwargs)

    expr = property(
        lambda self: self._adaptive_expr if self.adaptive else self._non_adaptive_expr,
        _s._implicit_set_expr,
    )
    line_color = color = property(
        lambda self: self._color, lambda self, v: setattr(self, "_color", v)
    )
    _has_equality = _m(_s._has_equality)
    __str__ = _m(_s._implicit_str)
    get_data = _m(_s._implicit_data)
    _adaptive_eval = _m(_s._implicit_adaptive_eval)
    _get_meshes_grid = _m(_s._get_meshes_grid)
    _preprocess_meshgrid_expression = staticmethod(_s._preprocess_meshgrid_expression)
    get_label = _m(_s._implicit_get_label)
