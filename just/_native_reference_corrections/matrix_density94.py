"""Trace-one Hermitian projectors require unit spectral eigenvectors."""

CORRECTIONS = {
    (
        "matrix_to_density",
        "['[[1/4,-1/12,-1/12,-1/12],[-1/12,1/4,-1/12,-1/12],[-1/12,-1/12,1/4,-1/12],[-1/12,-1/12,-1/12,1/4]]']",
        "{}",
    ): (
        "Density((-|00> + |01>, 1/3),(-|00> + |10>, 1/3),(-|00> + |11>, 1/3))",
        "Density((-sqrt(2)*|00>/2 + sqrt(2)*|01>/2, 1/3),(-sqrt(6)*|00>/6 - sqrt(6)*|01>/6 + sqrt(6)*|10>/3, 1/3),(-sqrt(3)*|00>/6 - sqrt(3)*|01>/6 - sqrt(3)*|10>/6 + sqrt(3)*|11>/2, 1/3))",
        "docs/known-differences/matrix-to-density-unit-eigenvectors.md",
    ),
    ("matrix_to_density", "['[[1/2,1/2],[1/2,1/2]]']", "{}"): (
        "(|0> + |1>, 1)",
        "(sqrt(2)*|0>/2 + sqrt(2)*|1>/2, 1)",
        "docs/known-differences/matrix-to-density-unit-eigenvectors.md",
    ),
    ("matrix_to_density", "['[[1/2,-1/2],[-1/2,1/2]]']", "{}"): (
        "(-|0> + |1>, 1)",
        "(-sqrt(2)*|0>/2 + sqrt(2)*|1>/2, 1)",
        "docs/known-differences/matrix-to-density-unit-eigenvectors.md",
    ),
}
