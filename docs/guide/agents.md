# Run sympy-Bela in an agent's Python environment

Agents use the Python API directly. Install Bela in the environment the
agent uses, then let it write Python against the same API as other users.
The agent can chain calculations in one script without sending intermediate
expressions back to the model.

Run a calculation with that environment's interpreter:

```sh
python -I - <<'PY'
from sympy_bela.sympy import Matrix

print(Matrix([[2, 1], [1, 2]]).det())
PY
```

```text
3
```

Bela itself needs no network connection at runtime. The agent's runner
controls its own execution budget and any network access. See the
[agent quickstart](../user/agents.md) for more examples.
