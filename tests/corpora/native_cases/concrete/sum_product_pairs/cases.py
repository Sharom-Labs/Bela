"""Direct sum/product combination helpers, including method selection."""

from _native_case_types import E, T

CASES = (
    [
        (name, [E(f"{kind}(x,(x,1,3))"), E(f"{kind}(x**2,(x,1,3))")], {})
        for name, kind in [("sum_add", "Sum"), ("product_mul", "Product")]
    ]
    + [
        (name, [E(f"{kind}(x,(x,1,3))"), E(f"{kind}(x,(x,4,6))")], {"method": method})
        for name, kind in [("sum_add", "Sum"), ("product_mul", "Product")]
        for method in [0, 1, 2, -1, True, E("1"), T("1")]
    ]
    + [
        ("sum_add", [E("2*Sum(x,(x,1,3))"), E("3*Sum(x,(x,1,3))")], {}),
        ("sum_add", [E("2*x"), E("x")], {}),
        ("sum_add", [E("x"), E("y")], {}),
        ("product_mul", [1, 2], {}),
        ("product_mul", [E("x"), E("y")], {}),
    ]
)
