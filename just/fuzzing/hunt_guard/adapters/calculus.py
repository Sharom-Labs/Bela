from ._legacy import cases


def adapt(_backend):
    return cases("calculus", installed=True, unwrap=True)
