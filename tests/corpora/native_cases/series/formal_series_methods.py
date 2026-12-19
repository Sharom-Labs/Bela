"""Real FPS receivers are constructed by the public shared fps operation."""

from _native_case_types import ST, E

EXP = ST("series.formal.fps", E("exp(x)"), E("x"))
SIN = ST("series.formal.fps", E("sin(x)"), E("x"))
POLY = ST("series.formal.fps", E("1+2*x+x**2"), E("x"))
PRODUCT = ST("series.formal.FormalPowerSeries.product", EXP, SIN)
CASES = [
    (f"FormalPowerSeries.{method}", [receiver], kwargs)
    for method in ["truncate", "polynomial"]
    for receiver in [EXP, SIN, POLY]
    for kwargs in [{}, {"n": 4}]
] + [
    ("FiniteFormalPowerSeries.truncate", [PRODUCT], {}),
    ("FiniteFormalPowerSeries.polynomial", [PRODUCT, 4], {}),
    ("FormalPowerSeries.zero_coeff", [EXP], {}),
    ("FormalPowerSeries.zero_coeff", [SIN], {}),
    ("FormalPowerSeries.coeff_bell", [EXP, 4], {}),
    ("FormalPowerSeries.product", [EXP, SIN], {}),
    ("FormalPowerSeries.compose", [EXP, SIN], {}),
    ("FormalPowerSeries.inverse", [EXP], {}),
    ("FormalPowerSeries.integrate", [EXP], {}),
    ("FormalPowerSeries.integrate", [SIN, E("x")], {}),
    ("FormalPowerSeries.integrate", [POLY, (E("x"), 0, 1)], {}),
]
