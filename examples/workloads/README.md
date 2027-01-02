# Real-world workloads

To see where time goes inside a workload (`just sample`, `kill -USR1`, the
Kerr case tool), see [docs/notes/profiling.md](../../docs/notes/profiling.md).

Scripts modelled on how real projects use SymPy for heavy work, where SymPy's
speed is a known bottleneck. Each runs on SymPy or on sympy-Bela (`--backend`),
times its phases, and prints a fingerprint of its results so the two can be
compared: Bela must print exactly SymPy's results.

| Script | Modelled on | Heavy operations | `--size` |
|---|---|---|---|
| `torch_shapes.py` | PyTorch's `ShapeEnv` tracing a ResNet with dynamic batch and image size | a `FloorDiv` `Function` subclass, `expand`, `xreplace`, value-range checks, guards, `solve` | ResNet depth: 18, 34, 50, 101, 152 |
| `torch_export.py` | **real** PyTorch `torch.export`, with SymPy redirected to Bela (needs `uv run --with torch`) | everything PyTorch's shape code does | model: `resnet`, `transformer`, `datadep[:N]` |
| `kane_pendulum.py` | robotics and multibody dynamics (`sympy.physics.mechanics`, PyDy, SymForce) | Kane's method, `cse`, linearization | links |
| `relativity.py` | general relativity (EinsteinPy, OGRePy) | derivatives, per-component `simplify` | metric: `schwarzschild`, `reissner_nordstrom`, `kerr` |
| `stencil.py` | finite-difference code generation (Devito, pystencils/lbmpy) | `finite_diff_weights`, `expand`, `solve`, `collect`, `cse` | spatial order |
| `qiskit_params.py` | parameterized quantum circuits (Qiskit's `ParameterExpression`) | rotation merging with `simplify`, `sympify` round trips, `diff`, repeated `subs` binding | qubits (= layers) |

```sh
just workloads                       # all five on both libraries: times, speed-up, same results
just workloads stencil --size 16     # one workload at another size
uv run python examples/workloads/relativity.py --backend sympy --size kerr
just workloads qiskit_params --qiskit   # also time Qiskit's own Rust engine
```

`qiskit_params.py` also runs on Qiskit's own Rust-backed `ParameterExpression`
(`--backend qiskit`, or `--qiskit` on the runner). Qiskit isn't a project
dependency: the runner overlays it with `uv run --with qiskit`. It supports
only part of the workload (no `simplify`, no text round trip), so compare it
on the phases both do, and by the `values` fingerprint of the bound numbers,
which all three backends must share.

They are synthetic but faithful: the operations and expression shapes follow
the projects named above (see each script's docstring). They are written by
Bela, not taken from those projects, so unlike `examples/upstream/` they are
ours to change. `tests/py/examples/test_workloads.py` runs each at a small
size on both libraries and checks the fingerprints agree.

`torch_export.py` is the exception: it runs PyTorch's own code, not ours.
`tests/py/examples/test_torch_export.py` exports each model on both
libraries and checks the fingerprints agree. PyTorch isn't a project
dependency, so that test is skipped unless torch is importable; run it on
demand with

```sh
uv run --no-sync --with torch python -m pytest tests/py/examples/test_torch_export.py
```

Sources for the use cases: PyTorch devlog "Reducing compile-time overhead in
unbacked-symbol-heavy torch.export traces" (2026-02-27); SymForce (Martiros et
al., RSS 2022); PyDy; Devito (Lange et al., 2016); lbmpy (Bauer et al.); the
EinsteinPy issue on symbolic tensor performance; OGRePy (Shoshany, 2024);
Qiskit's `ParameterExpression`, which moved from SymPy to SymEngine and in
2025 to Qiskit's own Rust symbolic library.
