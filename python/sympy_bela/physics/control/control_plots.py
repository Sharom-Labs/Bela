"""SymPy's ``sympy.physics.control.control_plots``: the numerical data are
computed natively; the ``*_plot`` shells only draw them with matplotlib."""

from sympy_bela import _sympy_bela as _r

__all__ = [
    "bode_magnitude_numerical_data",
    "bode_magnitude_plot",
    "bode_phase_numerical_data",
    "bode_phase_plot",
    "bode_plot",
    "impulse_response_numerical_data",
    "impulse_response_plot",
    "nichols_plot",
    "nichols_plot_expr",
    "nyquist_plot",
    "nyquist_plot_expr",
    "pole_zero_numerical_data",
    "pole_zero_plot",
    "ramp_response_numerical_data",
    "ramp_response_plot",
    "step_response_numerical_data",
    "step_response_plot",
]


def _plt():
    """``matplotlib.pyplot``, imported when first drawn (SymPy's module
    has no ``plt`` without matplotlib)."""
    try:
        import matplotlib.pyplot as plt
    except (ImportError, RuntimeError):
        raise NameError("name 'plt' is not defined") from None
    return plt


def _latex(system):
    from sympy_bela.printing.latex import latex

    return latex(system)


def _check_system(system):
    return _r._native_function("_slim_ph1_control_plot_check", _sys.modules[__name__])(system)


def _poly_roots(poly):
    return _r._native_function("_slim_ph1_control_plot_roots", _sys.modules[__name__])(poly)


def pole_zero_numerical_data(system):
    return _r._native_function("_slim_ph1_control_plot_poles", _sys.modules[__name__])(system)


def _finish(plt, grid, show_axes, show):
    if grid:
        plt.grid()
    if show_axes:
        plt.axhline(0, color="black")
        plt.axvline(0, color="black")
    if show:
        plt.show()
        return None
    return plt


def pole_zero_plot(
    system,
    pole_color="blue",
    pole_markersize=10,
    zero_color="orange",
    zero_markersize=7,
    grid=True,
    show_axes=True,
    show=True,
    **kwargs,
):
    """The pole-zero plot of ``system``."""
    zeros, poles = pole_zero_numerical_data(system)
    plt = _plt()
    plt.plot(
        [i.real for i in poles],
        [i.imag for i in poles],
        "x",
        mfc="none",
        markersize=pole_markersize,
        color=pole_color,
    )
    plt.plot(
        [i.real for i in zeros],
        [i.imag for i in zeros],
        "o",
        markersize=zero_markersize,
        color=zero_color,
    )
    plt.xlabel("Real Axis")
    plt.ylabel("Imaginary Axis")
    plt.title(f"Poles and Zeros of ${_latex(system)}$", pad=20)
    return _finish(plt, grid, show_axes, show)


def step_response_numerical_data(
    system, prec=8, lower_limit=0, upper_limit=10, **kwargs
):
    return _r._native_function("_slim_ph1_control_response_data", _sys.modules[__name__])(
        system, "step", 1, prec, lower_limit, upper_limit, kwargs
    )


def _response_plot(x, y, color, title, grid, show_axes, show):
    plt = _plt()
    plt.plot(x, y, color=color)
    plt.xlabel("Time (s)")
    plt.ylabel("Amplitude")
    plt.title(title, pad=20)
    return _finish(plt, grid, show_axes, show)


def step_response_plot(
    system,
    color="b",
    prec=8,
    lower_limit=0,
    upper_limit=10,
    show_axes=False,
    grid=True,
    show=True,
    **kwargs,
):
    """The unit step response of ``system``."""
    x, y = step_response_numerical_data(
        system, prec=prec, lower_limit=lower_limit, upper_limit=upper_limit, **kwargs
    )
    title = f"Unit Step Response of ${_latex(system)}$"
    return _response_plot(x, y, color, title, grid, show_axes, show)


def impulse_response_numerical_data(
    system, prec=8, lower_limit=0, upper_limit=10, **kwargs
):
    return _r._native_function("_slim_ph1_control_response_data", _sys.modules[__name__])(
        system, "impulse", 1, prec, lower_limit, upper_limit, kwargs
    )


def impulse_response_plot(
    system,
    color="b",
    prec=8,
    lower_limit=0,
    upper_limit=10,
    show_axes=False,
    grid=True,
    show=True,
    **kwargs,
):
    """The unit impulse response of ``system``."""
    x, y = impulse_response_numerical_data(
        system, prec=prec, lower_limit=lower_limit, upper_limit=upper_limit, **kwargs
    )
    title = f"Impulse Response of ${_latex(system)}$"
    return _response_plot(x, y, color, title, grid, show_axes, show)


def ramp_response_numerical_data(
    system, slope=1, prec=8, lower_limit=0, upper_limit=10, **kwargs
):
    return _r._native_function("_slim_ph1_control_response_data", _sys.modules[__name__])(
        system, "ramp", slope, prec, lower_limit, upper_limit, kwargs
    )


def ramp_response_plot(
    system,
    slope=1,
    color="b",
    prec=8,
    lower_limit=0,
    upper_limit=10,
    show_axes=False,
    grid=True,
    show=True,
    **kwargs,
):
    """The ramp response of ``system`` with the given ``slope``."""
    x, y = ramp_response_numerical_data(
        system,
        slope=slope,
        prec=prec,
        lower_limit=lower_limit,
        upper_limit=upper_limit,
        **kwargs,
    )
    title = f"Ramp Response of ${_latex(system)}$ [Slope = {slope}]"
    return _response_plot(x, y, color, title, grid, show_axes, show)


def bode_magnitude_numerical_data(
    system, initial_exp=-5, final_exp=5, freq_unit="rad/sec", **kwargs
):
    return _r._native_function("_slim_ph1_control_bode_data", _sys.modules[__name__])(
        system, False, initial_exp, final_exp, freq_unit, "rad", True, kwargs
    )


def bode_phase_numerical_data(
    system,
    initial_exp=-5,
    final_exp=5,
    freq_unit="rad/sec",
    phase_unit="rad",
    phase_unwrap=True,
    **kwargs,
):
    return _r._native_function("_slim_ph1_control_bode_data", _sys.modules[__name__])(
        system,
        True,
        initial_exp,
        final_exp,
        freq_unit,
        phase_unit,
        phase_unwrap,
        kwargs,
    )


def _bode_plot(x, y, color, kwargs, freq_unit, ylabel, title, grid, show_axes, show):
    plt = _plt()
    plt.plot(x, y, color=color, **kwargs)
    plt.xscale("log")
    plt.xlabel(f"Frequency ({freq_unit}) [Log Scale]")
    plt.ylabel(ylabel)
    plt.title(title, pad=20)
    if grid:
        plt.grid(True)
    return _finish(plt, False, show_axes, show)


def bode_magnitude_plot(
    system,
    initial_exp=-5,
    final_exp=5,
    color="b",
    show_axes=False,
    grid=True,
    show=True,
    freq_unit="rad/sec",
    **kwargs,
):
    """The Bode magnitude plot of ``system``."""
    x, y = bode_magnitude_numerical_data(
        system, initial_exp=initial_exp, final_exp=final_exp, freq_unit=freq_unit
    )
    title = f"Bode Plot (Magnitude) of ${_latex(system)}$"
    return _bode_plot(
        x, y, color, kwargs, freq_unit, "Magnitude (dB)", title, grid, show_axes, show
    )


def bode_phase_plot(
    system,
    initial_exp=-5,
    final_exp=5,
    color="b",
    show_axes=False,
    grid=True,
    show=True,
    freq_unit="rad/sec",
    phase_unit="rad",
    phase_unwrap=True,
    **kwargs,
):
    """The Bode phase plot of ``system``."""
    x, y = bode_phase_numerical_data(
        system,
        initial_exp=initial_exp,
        final_exp=final_exp,
        freq_unit=freq_unit,
        phase_unit=phase_unit,
        phase_unwrap=phase_unwrap,
    )
    ylabel = f"Phase ({phase_unit})"
    title = f"Bode Plot (Phase) of ${_latex(system)}$"
    return _bode_plot(
        x, y, color, kwargs, freq_unit, ylabel, title, grid, show_axes, show
    )


def bode_plot(
    system,
    initial_exp=-5,
    final_exp=5,
    grid=True,
    show_axes=False,
    show=True,
    freq_unit="rad/sec",
    phase_unit="rad",
    phase_unwrap=True,
    **kwargs,
):
    """The Bode magnitude and phase plots of ``system``, stacked."""
    plt = _plt()
    plt.subplot(211)
    mag = bode_magnitude_plot(
        system,
        initial_exp=initial_exp,
        final_exp=final_exp,
        show=False,
        grid=grid,
        show_axes=show_axes,
        freq_unit=freq_unit,
        **kwargs,
    )
    mag.title(f"Bode Plot of ${_latex(system)}$", pad=20)
    mag.xlabel(None)
    plt.subplot(212)
    bode_phase_plot(
        system,
        initial_exp=initial_exp,
        final_exp=final_exp,
        show=False,
        grid=grid,
        show_axes=show_axes,
        freq_unit=freq_unit,
        phase_unit=phase_unit,
        phase_unwrap=phase_unwrap,
        **kwargs,
    ).title(None)
    if show:
        plt.show()
        return None
    return plt


import sys as _sys

nyquist_plot_expr = _r._native_function("nyquist_plot_expr", _sys.modules[__name__])
nichols_plot_expr = _r._native_function("nichols_plot_expr", _sys.modules[__name__])


def _parametric(curves, w, initial_omega, final_omega, show, title, labels, kw):
    from sympy_bela.plotting.plot import plot_parametric

    p = plot_parametric(
        *curves,
        (w, initial_omega, final_omega),
        show=False,
        title=title,
        xlabel=labels[0],
        ylabel=labels[1],
        size=(6, 5),
        **kw,
    )
    if show:
        p.show()
        return None
    return p


def nyquist_plot(
    system, initial_omega=0.01, final_omega=100, show=True, color="b", **kwargs
):
    """The Nyquist plot of ``system``: its frequency response and mirror."""
    _check_system(system)
    re, im, w = nyquist_plot_expr(system)
    title = f"Nyquist Plot of ${_latex(system)}$"
    kw = {"line_color": color, "adaptive": True, "kwargs": kwargs}
    labels = ("Real Axis", "Imaginary Axis")
    curves = ((re, im), (re, -im))
    return _parametric(curves, w, initial_omega, final_omega, show, title, labels, kw)


def nichols_plot(
    system, initial_omega=0.01, final_omega=100, show=True, color="b", **kwargs
):
    """The Nichols plot of ``system``: magnitude (dB) against phase (deg)."""
    _check_system(system)
    mag, phase, w = nichols_plot_expr(system)
    title = f"Nichols Plot of ${_latex(system)}$"
    kw = {"line_color": color, "kwargs": kwargs}
    labels = ("Phase [deg]", "Magnitude [dB]")
    curves = ((phase, mag),)
    return _parametric(curves, w, initial_omega, final_omega, show, title, labels, kw)
