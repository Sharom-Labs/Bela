"""Native Fourier nodes constructed by the shared series entry operation."""

from _native_case_types import ST, E

L = (E("x"), E("-pi"), E("pi"))
F = ST("series.fourier.fourier_series", E("x"), L)
FF = ST("series.fourier.fourier_series", E("sin(x) + cos(2*x)"), L)
CASES = [
    ("fourier_series", [E("x"), L], {}),
    ("fourier_series", [E("x**2"), L, False], {}),
    ("fourier_series", [E("sin(x) + cos(2*x)"), L], {}),
    ("fourier_series", [1, L], {}),
    ("fourier_series", [E("x")], {"limits": L, "finite": False}),
    ("fourier_series", [E("x"), (E("x"), E("0"), E("oo"))], {}),
    ("FourierSeries.truncate", [F], {}),
    ("FourierSeries.truncate", [F, 4], {}),
    ("FourierSeries.truncate", [FF, E("oo")], {}),
    ("FourierSeries.truncate", [F], {"n": 2}),
    ("FourierSeries.sigma_approximation", [F], {}),
    ("FourierSeries.sigma_approximation", [F, 4], {}),
    ("FourierSeries.sigma_approximation", [FF, 3], {}),
    ("finite_check", [E("sin(x) + cos(2*x)"), E("x"), E("pi")], {}),
    ("finite_check", [E("x"), E("x"), E("pi")], {}),
    ("fourier_cos_seq", [E("x**2"), L, E("n")], {}),
    ("fourier_sin_seq", [E("x"), L, E("n")], {}),
]
for cls, series, names in [
    ("FourierSeries", F, ("shift", "shiftx", "scale", "scalex")),
    ("FiniteFourierSeries", FF, ("shiftx", "scale", "scalex")),
]:
    for name in names:
        CASES.append((f"{cls}.{name}", [series, 2], {}))
        CASES.append((f"{cls}.{name}", [series, E("x")], {}))
        CASES.append((f"{cls}.{name}", [series], {"s": E("pi")}))
