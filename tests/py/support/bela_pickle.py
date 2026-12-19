"""Load a pickle while rejecting globals from the reference engine."""

import io
import pickle


class BelaUnpickler(pickle.Unpickler):
    """Round-trip with no globals from the other symbolic engine."""

    def find_class(self, module, name):
        assert module.split(".", 1)[0] != "sympy", (module, name)
        return super().find_class(module, name)


def load_bela(data):
    return BelaUnpickler(io.BytesIO(data)).load()
