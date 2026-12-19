"""Linear time-invariant class shells over native control nodes."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.evalf import EvalfMixin
from sympy_bela.core.symbol import Symbol as _Symbol
from sympy_bela.solvers.ode.systems import linodesolve  # noqa: F401 - live source binding
from sympy_bela.sympy import (  # noqa: F401 - live source constructor bindings
    Add,
    Dummy,
    MatAdd,
    MatMul,
    Matrix,
    Mul,
    eye,
    linear_eq_to_matrix,
    linsolve,
    zeros,
)

# Source definition-time default retained by the shared descriptor.
t = _Symbol("t")

__all__ = [
    "Feedback",
    "MIMOFeedback",
    "MIMOParallel",
    "MIMOSeries",
    "PIDController",
    "Parallel",
    "Series",
    "StateSpace",
    "TransferFunction",
    "TransferFunctionMatrix",
    "backward_diff",
    "bilinear",
    "forward_diff",
    "gain_margin",
    "gbt",
    "phase_margin",
]


class LinearTimeInvariant(Basic, EvalfMixin):
    def __new__(cls, *system, **kwargs):
        return _r._native_function("_slim_ph1_control_lti_new", _sys.modules[__name__])(
            cls, system
        )

    def __add__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "add"
        )

    def __sub__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "sub"
        )

    def __mul__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "mul"
        )

    def __truediv__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "div"
        )

    def __radd__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "radd"
        )

    def __rsub__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "rsub"
        )

    def __rmul__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "rmul"
        )

    def __rtruediv__(self, other):
        return _r._native_function("_slim_ph1_control_binary", _sys.modules[__name__])(
            self, other, "rdiv"
        )

    @classmethod
    def _check_args(cls, args):
        _r._native_function("_slim_ph1_control_check", _sys.modules[__name__])(
            cls, args
        )

    @property
    def is_SISO(self):
        return self._is_SISO


class SISOLinearTimeInvariant(LinearTimeInvariant):
    _is_SISO = True

    @property
    def num_inputs(self):
        return 1

    @property
    def num_outputs(self):
        return 1


class MIMOLinearTimeInvariant(LinearTimeInvariant):
    _is_SISO = False

    def __add__(self, other):
        return _r._native_function(
            "_slim_ph1_control_mimo_binary", _sys.modules[__name__]
        )(self, other, "add")

    def __sub__(self, other):
        return _r._native_function(
            "_slim_ph1_control_mimo_binary", _sys.modules[__name__]
        )(self, other, "sub")

    def __mul__(self, other):
        return _r._native_function(
            "_slim_ph1_control_mimo_binary", _sys.modules[__name__]
        )(self, other, "mul")

    def __radd__(self, other):
        return _r._native_function(
            "_slim_ph1_control_mimo_binary", _sys.modules[__name__]
        )(self, other, "radd")

    def __rsub__(self, other):
        return _r._native_function(
            "_slim_ph1_control_mimo_binary", _sys.modules[__name__]
        )(self, other, "rsub")


SISOLinearTimeInvariant._clstype = SISOLinearTimeInvariant
MIMOLinearTimeInvariant._clstype = MIMOLinearTimeInvariant


class TransferFunction(SISOLinearTimeInvariant):
    def __new__(cls, num, den, var):
        return _r._native_function("_slim_ph1_control_tf_new", _sys.modules[__name__])(
            cls, num, den, var
        )

    num = property(lambda self: self.args[0])
    den = property(lambda self: self.args[1])
    var = property(lambda self: self.args[2])

    __radd__ = LinearTimeInvariant.__add__
    __rmul__ = LinearTimeInvariant.__mul__
    __rtruediv__ = LinearTimeInvariant.__truediv__

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "neg", (), {})

    def __pow__(self, p):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "pow", (p,), {})

    def _eval_evalf(self, prec):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "evalf", (prec,), {})

    def _eval_simplify(self, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "simplify", (), kwargs)

    def _eval_rewrite_as_StateSpace(self, *args):
        return _r._native_function(
            "_slim_ph1_control_tf_to_ss", _sys.modules[__name__]
        )(self)

    @property
    def is_proper(self):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "is_proper", (), {})

    @property
    def is_strictly_proper(self):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "is_strictly_proper", (), {})

    @property
    def is_biproper(self):
        return _r._native_function(
            "_slim_ph1_control_tf_method", _sys.modules[__name__]
        )(self, "is_biproper", (), {})


def _roots(poly, var):
    return _r._native_function("_slim_ph1_control_roots", _sys.modules[__name__])(
        poly, var
    )


_r._register_more(
    {
        "TransferFunction": TransferFunction,
        "SISOLinearTimeInvariant": SISOLinearTimeInvariant,
        "MIMOLinearTimeInvariant": MIMOLinearTimeInvariant,
    }
)


class Series(SISOLinearTimeInvariant):
    def __new__(cls, *args, evaluate=False):
        return _r._native_function(
            "_slim_ph1_control_connection_new", _sys.modules[__name__]
        )(cls, "Series", args, evaluate)

    def __repr__(self):
        return _r._native_function(
            "_slim_ph1_control_connection_repr", _sys.modules[__name__]
        )(self, "Series")

    __str__ = __repr__

    var = property(lambda self: self.args[0].var)
    is_StateSpace_object = property(lambda self: self._is_series_StateSpace)
    __radd__ = LinearTimeInvariant.__add__

    def _eval_rewrite_as_TransferFunction(self, *args, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Series", "rewrite", {})

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Series", "neg", {})

    @property
    def is_proper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Series", "is_proper", {})

    @property
    def is_strictly_proper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Series", "is_strictly_proper", {})

    @property
    def is_biproper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Series", "is_biproper", {})


class Parallel(SISOLinearTimeInvariant):
    def __new__(cls, *args, evaluate=False):
        return _r._native_function(
            "_slim_ph1_control_connection_new", _sys.modules[__name__]
        )(cls, "Parallel", args, evaluate)

    def __repr__(self):
        return _r._native_function(
            "_slim_ph1_control_connection_repr", _sys.modules[__name__]
        )(self, "Parallel")

    __str__ = __repr__

    var = property(lambda self: self.args[0].var)
    is_StateSpace_object = property(lambda self: self._is_parallel_StateSpace)
    __radd__ = LinearTimeInvariant.__add__

    def _eval_rewrite_as_TransferFunction(self, *args, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Parallel", "rewrite", {})

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Parallel", "neg", {})

    @property
    def is_proper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Parallel", "is_proper", {})

    @property
    def is_strictly_proper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Parallel", "is_strictly_proper", {})

    @property
    def is_biproper(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Parallel", "is_biproper", {})


class Feedback(SISOLinearTimeInvariant):
    def _latex(self, printer):
        return _r._native_function(
            "_slim_ph1_control_feedback_print", _sys.modules[__name__]
        )(self, printer)

    def _pretty(self, printer):
        return _r._native_function(
            "_slim_ph1_control_feedback_print", _sys.modules[__name__]
        )(self, printer)

    def __new__(cls, sys1, sys2=None, sign=-1):
        return _r._native_function(
            "_slim_ph1_control_feedback_new", _sys.modules[__name__]
        )(cls, sys1, sys2, sign)

    sys1 = property(lambda self: self.args[0])
    sys2 = property(lambda self: self.args[1])
    var = property(lambda self: self.sys1.var)
    sign = property(lambda self: self.args[2])
    num = property(lambda self: self.sys1)

    @property
    def den(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Feedback", "den", {})

    @property
    def sensitivity(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Feedback", "sensitivity", {})

    def _eval_rewrite_as_TransferFunction(self, num, den, sign, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Feedback", "rewrite", {})

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_connection", _sys.modules[__name__]
        )(self, "Feedback", "neg", {})


_r._register_more({"Series": Series, "Parallel": Parallel, "Feedback": Feedback})


class PIDController(TransferFunction):
    def __new__(
        cls,
        kp=_Symbol("kp"),  # noqa: B008 - SymPy symbolic signature default.
        ki=_Symbol("ki"),  # noqa: B008 - SymPy symbolic signature default.
        kd=_Symbol("kd"),  # noqa: B008 - SymPy symbolic signature default.
        tf=0,
        var=_Symbol("s"),  # noqa: B008 - SymPy symbolic signature default.
    ):
        return _r._control_pid_new(cls, kp, ki, kd, tf, var)

    def __repr__(self):
        return _r._native_function(
            "_slim_ph1_control_pid_repr", _sys.modules[__name__]
        )(self)

    __str__ = __repr__

    def _sympystr(self, printer):
        return _r._native_function(
            "_slim_ph1_control_pid_repr", _sys.modules[__name__]
        )(self)

    kp = property(lambda self: self._kp)
    ki = property(lambda self: self._ki)
    kd = property(lambda self: self._kd)
    tf = property(lambda self: self._tf)


_r._register_more({"PIDController": PIDController})


def _control_model_field(kind, name):
    def state(self):
        record = self.__dict__.get("_shared_state")
        if record is None:
            record = _r._SharedRecord(kind, [("_node", self)])
            self._shared_state = record
        return record

    def get(self):
        try:
            return state(self).get(name)
        except AttributeError as error:
            if str(error) != name:
                raise
            raise AttributeError(
                f"'{type(self).__name__}' object has no attribute '{name}'"
            ) from None

    return property(get, lambda self, value: state(self).set(name, value))


class TransferFunctionMatrix(MIMOLinearTimeInvariant):
    _expr_mat = _control_model_field("TransferFunctionMatrix", "_expr_mat")
    is_StateSpace_object = _control_model_field(
        "TransferFunctionMatrix", "is_StateSpace_object"
    )

    def __new__(cls, arg):
        return _r._control_tfm_new(cls, arg)

    var = property(lambda self: self.args[0][0][0].var)
    num_inputs = property(lambda self: self._expr_mat.shape[1])
    num_outputs = property(lambda self: self._expr_mat.shape[0])
    shape = property(lambda self: self._expr_mat.shape)

    def _latex(self, printer):
        return _r._native_function(
            "_slim_ph1_control_tfm_print", _sys.modules[__name__]
        )(self, printer, False)

    def _pretty(self, printer):
        return _r._native_function(
            "_slim_ph1_control_tfm_print", _sys.modules[__name__]
        )(self, printer, True)

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_tfm_method", _sys.modules[__name__]
        )(self, "neg", (), {})

    def __getitem__(self, key):
        return _r._native_function(
            "_slim_ph1_control_tfm_method", _sys.modules[__name__]
        )(self, "getitem", (key,), {})

    def _flat(self):
        return _r._native_function(
            "_slim_ph1_control_tfm_method", _sys.modules[__name__]
        )(self, "flat", (), {})

    def _eval_evalf(self, prec):
        return _r._native_function(
            "_slim_ph1_control_tfm_method", _sys.modules[__name__]
        )(self, "evalf", (prec,), {})

    def _eval_simplify(self, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_tfm_method", _sys.modules[__name__]
        )(self, "simplify", (), kwargs)


_to_TFM = _r._native_function("_to_TFM", _sys.modules[__name__])


_r._register_more({"TransferFunctionMatrix": TransferFunctionMatrix})


class MIMOSeries(MIMOLinearTimeInvariant):
    def __new__(cls, *args, evaluate=False):
        return _r._native_function(
            "_slim_ph1_control_mimo_new", _sys.modules[__name__]
        )(cls, "MIMOSeries", args, evaluate)

    var = property(lambda self: self.args[0].var)
    num_inputs = property(lambda self: self.args[0].num_inputs)
    num_outputs = property(lambda self: self.args[-1].num_outputs)
    shape = property(lambda self: (self.num_outputs, self.num_inputs))
    is_StateSpace_object = property(lambda self: self._is_series_StateSpace)

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_mimo_method", _sys.modules[__name__]
        )(self, "MIMOSeries", "neg", False)

    def _eval_rewrite_as_TransferFunctionMatrix(self, *args, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_mimo_method", _sys.modules[__name__]
        )(self, "MIMOSeries", "rewrite", False)


class MIMOParallel(MIMOLinearTimeInvariant):
    def __new__(cls, *args, evaluate=False):
        return _r._native_function(
            "_slim_ph1_control_mimo_new", _sys.modules[__name__]
        )(cls, "MIMOParallel", args, evaluate)

    var = property(lambda self: self.args[0].var)
    num_inputs = property(lambda self: self.args[0].num_inputs)
    num_outputs = property(lambda self: self.args[0].num_outputs)
    shape = property(lambda self: (self.num_outputs, self.num_inputs))
    is_StateSpace_object = property(lambda self: self._is_parallel_StateSpace)

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_mimo_method", _sys.modules[__name__]
        )(self, "MIMOParallel", "neg", False)

    def _eval_rewrite_as_TransferFunctionMatrix(self, *args, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_mimo_method", _sys.modules[__name__]
        )(self, "MIMOParallel", "rewrite", False)


_r._register_more({"MIMOSeries": MIMOSeries, "MIMOParallel": MIMOParallel})


class MIMOFeedback(MIMOLinearTimeInvariant):
    def __new__(cls, sys1, sys2, sign=-1):
        return _r._native_function(
            "_slim_ph1_control_mimo_feedback_new", _sys.modules[__name__]
        )(cls, sys1, sys2, sign)

    sys1 = property(lambda self: self.args[0])
    sys2 = property(lambda self: self.args[1])
    sign = property(lambda self: self.args[2])
    var = property(lambda self: self.sys1.var)
    num_inputs = property(lambda self: self.sys1.num_inputs)
    num_outputs = property(lambda self: self.sys1.num_outputs)

    @property
    def sensitivity(self):
        return _r._native_function(
            "_slim_ph1_control_mimo_feedback", _sys.modules[__name__]
        )(self, "sensitivity", True, False)

    def _eval_rewrite_as_TransferFunctionMatrix(self, sys1, sys2, sign, **kwargs):
        return _r._native_function(
            "_slim_ph1_control_mimo_feedback", _sys.modules[__name__]
        )(self, "rewrite", True, False)

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_mimo_feedback", _sys.modules[__name__]
        )(self, "neg", True, False)


def _is_invertible(a, b, sign):
    return _r._native_function(
        "_slim_ph1_control_mimo_invertible", _sys.modules[__name__]
    )(a, b, sign)


_r._register_more({"MIMOFeedback": MIMOFeedback})


def _flatten_args(args, klass):
    return _r._native_function("_slim_ph1_control_flatten", _sys.modules[__name__])(
        args, klass
    )


def _mat_mul_compatible(*args):
    return _r._native_function(
        "_slim_ph1_control_mat_compatible", _sys.modules[__name__]
    )(args)


# PRIVATE_FUNCTIONS: source dummification is a shared descriptor, not PyO3 math.
_dummify_args = _r._native_function("_dummify_args", _sys.modules[__name__])


def _state_space_field(name):
    return _control_model_field("StateSpace", name)


class StateSpace(LinearTimeInvariant):
    _A = _state_space_field("_A")
    _B = _state_space_field("_B")
    _C = _state_space_field("_C")
    _D = _state_space_field("_D")
    _is_SISO = _state_space_field("_is_SISO")
    _clstype = _state_space_field("_clstype")
    is_StateSpace_object = _state_space_field("is_StateSpace_object")

    def __new__(cls, A=None, B=None, C=None, D=None):
        return _r._control_ss_new(cls, A, B, C, D)

    state_matrix = property(lambda self: self._A)
    input_matrix = property(lambda self: self._B)
    output_matrix = property(lambda self: self._C)
    feedforward_matrix = property(lambda self: self._D)
    A = state_matrix
    B = input_matrix
    C = output_matrix
    D = feedforward_matrix
    num_states = property(lambda self: self._A.rows)
    num_inputs = property(lambda self: self._D.cols)
    num_outputs = property(lambda self: self._D.rows)
    shape = property(lambda self: (self.num_outputs, self.num_inputs))

    def __repr__(self):
        return _r._native_function("_slim_ph1_control_ss_repr", _sys.modules[__name__])(
            self
        )

    def __add__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "add")

    def __radd__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "radd")

    def __sub__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "sub")

    def __rsub__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "rsub")

    def __mul__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "mul")

    def __rmul__(self, other):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, other, "rmul")

    def __neg__(self):
        return _r._native_function(
            "_slim_ph1_control_ss_binary", _sys.modules[__name__]
        )(self, None, "neg")

    def _eval_evalf(self, prec):
        return _r._native_function(
            "_slim_ph1_control_ss_evalf", _sys.modules[__name__]
        )(self, prec)

    def _eval_rewrite_as_TransferFunction(self, *args):
        return _r._native_function(
            "_slim_ph1_control_ss_to_tf", _sys.modules[__name__]
        )(self)

    def _pretty(self, printer):
        return _r._native_function(
            "_slim_ph1_control_ss_pretty", _sys.modules[__name__]
        )(self, printer)


# Metadata identity only: C cannot transport caller descriptor implementations.
_state_space_native_fields = {
    name: getattr(StateSpace, name)
    for name in (
        "_A",
        "_B",
        "_C",
        "_D",
        "_is_SISO",
        "_clstype",
        "is_StateSpace_object",
        "state_matrix",
        "input_matrix",
        "output_matrix",
        "feedforward_matrix",
        "A",
        "B",
        "C",
        "D",
        "num_states",
        "num_inputs",
        "num_outputs",
        "shape",
        "__getattribute__",
    )
}

_state_space_native_constructor = (StateSpace, StateSpace.__new__, StateSpace.__init__)

_r._register_more({"StateSpace": StateSpace})


import sys as _sys

gain_margin = _r._native_function("gain_margin", _sys.modules[__name__])


_transfer_matrix_native_fields = {
    name: getattr(TransferFunctionMatrix, name)
    for name in (
        "_expr_mat",
        "is_StateSpace_object",
        "var",
        "num_inputs",
        "num_outputs",
        "shape",
        "__getattribute__",
    )
}

_control_native_constructors = {
    cls.__name__: (cls, cls.__new__, cls.__init__)
    for cls in (TransferFunction, TransferFunctionMatrix)
}

for _cls in (
    TransferFunction,
    TransferFunctionMatrix,
    StateSpace,
    Series,
    Parallel,
    Feedback,
    MIMOParallel,
    MIMOFeedback,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

gbt = _r._native_function("gbt", _sys.modules[__name__])
bilinear = _r._native_function("bilinear", _sys.modules[__name__])
forward_diff = _r._native_function("forward_diff", _sys.modules[__name__])
backward_diff = _r._native_function("backward_diff", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
phase_margin = _r._native_function("phase_margin", _sys.modules[__name__])
_r._native_install(PIDController, "PIDController")


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(MIMOSeries, "MIMOSeries")
