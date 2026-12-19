"""Actual Control nodes in both adapters, with retained fields and root types."""

from _native_case_types import ST, E


def tf(n, d):
    return ST("control.TransferFunction", E(n), E(d), E("s"))


def ss(a, b, c, d):
    return ST(
        "control.StateSpace", *(E("ImmutableMatrix(" + m + ")") for m in [a, b, c, d])
    )


TF = tf("s+2", "(s+1)*(s+3)")
SS = ss("[[-1,-2],[1,0]]", "[[1],[0]]", "[[0,1]]", "[[0]]")
SINGULAR = ss("[[-1,0],[0,-2]]", "[[1],[0]]", "[[1,0]]", "[[0]]")
CASES = [
    ("TransferFunction.to_expr", [TF], {}),
    ("TransferFunction.to_expr", [tf("1", "s+1")], {}),
    ("TransferFunction.dc_gain", [TF], {}),
    ("TransferFunction.dc_gain", [tf("1", "s")], {}),
    ("TransferFunction.poles", [TF], {}),
    ("TransferFunction.poles", [tf("1", "s**2")], {}),
    ("TransferFunction.zeros", [TF], {}),
    ("TransferFunction.zeros", [tf("1", "s+1")], {}),
    ("TransferFunction.eval_frequency", [TF, E("I")], {}),
    ("TransferFunction.eval_frequency", [TF], {"other": 0}),
    ("TransferFunction.is_stable", [TF], {}),
    ("TransferFunction.is_stable", [tf("1", "s-1")], {}),
    ("TransferFunction.is_stable", [tf("1", "s+a")], {}),
]
for method in [
    "controllability_matrix",
    "controllable_subspace",
    "is_controllable",
    "observability_matrix",
    "observable_subspace",
    "is_observable",
]:
    for receiver in [SS, SINGULAR]:
        CASES.append(("StateSpace." + method, [receiver], {}))
for method in ["elem_poles", "elem_zeros"]:
    CASES.append(
        (
            "TransferFunctionMatrix." + method,
            [ST("control.TransferFunctionMatrix", [[TF, tf("1", "s**2+1")]])],
            {},
        )
    )

for method in ["gain_margin", "nyquist_plot_expr", "nichols_plot_expr"]:
    for receiver in [tf("1", "s**2+2*s+2"), tf("s+2", "s*(s+1)*(s+3)")]:
        CASES.append((method, [receiver], {}))

for receiver in [TF, tf("(s+1)**2", "s*(s+2)")]:
    CASES.append(("TransferFunction.expand", [receiver], {}))
for rows in [[[TF, tf("1", "s")]], [[TF], [tf("1", "s")]]]:
    CASES.append(
        (
            "TransferFunctionMatrix.transpose",
            [ST("control.TransferFunctionMatrix", rows)],
            {},
        )
    )

for receiver in [tf("1", "s+1"), tf("s+2", "s**2+3*s+2")]:
    for method in ("bilinear", "forward_diff", "backward_diff"):
        CASES.append((method, [receiver, E("T")], {}))
    for alpha in (0.3, E("Rational(1,2)")):
        CASES.append(("gbt", [receiver, E("T"), alpha], {}))
CASES.append(("gbt", [TF, 1, E("alpha")], {}))

for rows in [[[TF, tf("(s+1)**2", "s*(s+2)")]], [[TF], [tf("1", "s")]]]:
    receiver = ST("control.TransferFunctionMatrix", rows)
    CASES.append(("TransferFunctionMatrix.expand", [receiver], {}))
    CASES.append(("TransferFunctionMatrix.expand", [receiver], {"mul": False}))
    CASES.append(("TransferFunctionMatrix.eval_frequency", [receiver, E("I")], {}))
