"""Keep native build commands independent of disposable uv script bins."""

import os
from pathlib import Path


def remove_uv_script_path(env, executable):
    """Remove only the leading uv sandbox that owns this interpreter.

    Apply to the real subprocess environment (not just a fingerprint), so a
    tool resolved for the build is always the same tool the key describes.
    """
    bin_dir = Path(executable).parent
    sandbox = bin_dir.parent
    paths = env.get("PATH", "").split(os.pathsep)
    if not (
        env.get("UV_RUN_RECURSION_DEPTH", "").isdigit()
        and bin_dir.name == "bin"
        and sandbox.name.startswith(".tmp")
        and sandbox.parent.name == "builds-v0"
        and paths[0] == str(bin_dir)
        and len(paths) > 1
    ):
        return
    env["PATH"] = os.pathsep.join(path for path in paths[1:] if path != str(bin_dir))
    if env.get("VIRTUAL_ENV") == str(sandbox):
        env.pop("VIRTUAL_ENV")
