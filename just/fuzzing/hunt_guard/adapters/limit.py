from dataclasses import replace

from ._legacy import load


def adapt(_backend):
    module = load("limit", "replay")

    def run(case):
        c = module.Case(**case)
        if c.source == "focused" and c.id.startswith("identity-"):
            # Pre-descriptor control logs omit this proven shape selector.
            c = replace(c, proof="unit-circle")
        return module.replay(c)["sympy_bela"]

    return run, lambda: None
