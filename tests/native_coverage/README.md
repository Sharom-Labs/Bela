# Append-only coverage guards

`just native-coverage --update` adds newly covered canonical operation paths to
`<sympy-area>.txt` here (`physics_quantum.txt` belongs to B). Files are collected
automatically. Never remove a guard or derive it from a test result.

`../native_coverage.txt` remains the unchanged historical append-only baseline;
new work does not append to that shared file. Both locations are enforced by
coverage and operation-claim checks, including the versions on `gated`.
