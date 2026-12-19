"""Concrete matrix products, singleton ownership, and real invalid inputs."""

from _native_case_types import MM, ST, E, M

CASES = [
    # Exact corrected-reference entries cover these empty-axis witnesses.
    ("matrix_tensor_product", [ST("zeros", 0, 0), ST("eye", 2)], {}),
    ("matrix_tensor_product", [ST("zeros", 0, 2), ST("eye", 2)], {}),
    ("matrix_tensor_product", [ST("zeros", 2, 0), ST("eye", 2)], {}),
    ("matrix_tensor_product", [M("[[1, 2], [3, 4]]"), M("[[0, 1], [1, 0]]")], {}),
    ("matrix_tensor_product", [MM("[[1, 2]]"), MM("[[3], [4]]")], {}),
    ("matrix_tensor_product", [M("[[x, I]]"), M("[[y], [2]]")], {}),
    ("matrix_tensor_product", [MM("[[1, 2], [3, 4]]")], {}),
    ("matrix_tensor_product", [M("[[1]]"), M("[[2]]"), M("[[3]]")], {}),
    ("matrix_tensor_product", [M("[[1]]"), E("x")], {}),
    ("matrix_tensor_product", [E("x"), M("[[1]]")], {}),
    ("matrix_tensor_product", [None], {}),
    ("matrix_tensor_product", [], {}),
    ("matrix_tensor_product", [M("[[1]]")], {"bad": True}),
]
