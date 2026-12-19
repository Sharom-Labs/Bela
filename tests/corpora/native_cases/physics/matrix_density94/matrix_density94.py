"""Actual density matrices, zero spectra and invalid matrix inputs."""

from _native_case_types import E, M

CASES = [
    (
        "matrix_to_density",
        [
            M(
                "[[1/4,-1/12,-1/12,-1/12],[-1/12,1/4,-1/12,-1/12],[-1/12,-1/12,1/4,-1/12],[-1/12,-1/12,-1/12,1/4]]"
            )
        ],
        {},
    ),
    # Exact reviewed corrections: the reference omits unit eigenvector scaling.
    ("matrix_to_density", [M("[[1/2,1/2],[1/2,1/2]]")], {}),
    ("matrix_to_density", [M("[[1/2,-1/2],[-1/2,1/2]]")], {}),
    ("matrix_to_density", [M("[[1,0],[0,0]]")], {}),
    ("matrix_to_density", [M("[[1/3,0],[0,2/3]]")], {}),
    ("matrix_to_density", [M("[[0,0],[0,0]]")], {}),
    ("matrix_to_density", [M("[[0,0,0,0],[0,1,0,0],[0,0,0,0],[0,0,0,0]]")], {}),
    ("matrix_to_density", [M("[[1,0]]")], {}),
    ("matrix_to_density", [None], {}),
    ("matrix_to_density", [E("x")], {}),
    ("matrix_to_density", [], {}),
    ("matrix_to_density", [M("[[1,0],[0,0]]")], {"bad": True}),
]
