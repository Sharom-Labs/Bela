"""Diagnose an insufficient exponential bound; never accept it as a jet."""


def growing_remainder(m, case, result):
    if case["model"] != "exp" or case["op"] not in ("series", "nseries"):
        return False
    # Inspect the returned Order's actual center, variable, and expression.
    # In the positive distance h=|x|, this shape is h**n exp(a/h**p).
    x = m.Symbol("x")
    pole = x if case["side"] == "+" or case["power"] % 2 == 0 else -x
    want = x ** case["order"] * m.exp(case["a"] / pole ** case["power"])
    o = result.getO()
    return (
        o is not None
        and result == o
        and o.variables == (x,)
        and o.point == (m.S.Zero,)
        and o.expr == want
    )
