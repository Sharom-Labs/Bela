from .audit16 import adapt as adapt16


def adapt(backend):
    return adapt16(backend, diagnose_essential=True)
