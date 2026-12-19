from ._legacy import load


def adapt(_backend):
    module = load("solve", "replay")
    controls = {c.id: c for c in module.targets()}

    def run(case):
        if "control" in case:
            c = controls[case["control"]]
            if (c.eq, c.fn) != (case["eq"], case["fn"]):
                raise ValueError("focused solve descriptor changed")
        else:
            c = module.Case(**case)
        return module.replay(c)["sympy_bela"]

    return run, lambda: None
