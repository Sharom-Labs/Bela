//! Native Basic nodes for linear time-invariant control systems.
//! SymPy Development Team, BSD-3-Clause; physics/control/lti.py.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
pub mod connections;
pub mod discretize;
pub mod evaluate;
pub mod head;
pub mod kernel_hooks;
pub mod margins;
pub mod matrix;
pub mod mimo;
pub mod mimo_feedback;
pub mod pid;
pub mod plot_data;
pub mod state_analysis;
pub mod state_connections;
pub mod state_convert;
pub mod state_ops;
pub mod state_space;
pub mod tfm_ops;
pub mod transfer;
use crate::{Compound, Error, Expr, Node, Result};
pub use plot_data::{Response, control_unwrap_phase};
pub use state_connections::has_state;
pub use state_ops::StateScalarOp;
pub use tfm_ops::TfmOp;
pub use transfer::{Properness, Root};
use bela_core::ext::physics_heads as native_heads;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControlClass {
    Siso,
    Mimo,
    TransferFunction = native_heads::TRANSFER_FUNCTION_INDEX as isize,
    TransferFunctionMatrix = native_heads::TRANSFER_FUNCTION_MATRIX_INDEX as isize,
    MIMOSeries,
    MIMOParallel,
    MIMOFeedback,
    PIDController = native_heads::PID_CONTROLLER_INDEX as isize,
    Series,
    Parallel,
    Feedback,
    StateSpace = native_heads::STATE_SPACE_INDEX as isize,
}
impl ControlClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Siso => "SISOLinearTimeInvariant",
            Self::Mimo => "MIMOLinearTimeInvariant",
            Self::TransferFunction => "TransferFunction",
            Self::TransferFunctionMatrix => "TransferFunctionMatrix",
            Self::StateSpace => "StateSpace",
            Self::MIMOSeries => "MIMOSeries",
            Self::MIMOParallel => "MIMOParallel",
            Self::MIMOFeedback => "MIMOFeedback",
            Self::PIDController => "PIDController",
            Self::Series => "Series",
            Self::Parallel => "Parallel",
            Self::Feedback => "Feedback",
        }
    }
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "SISOLinearTimeInvariant" => Some(Self::Siso),
            "MIMOLinearTimeInvariant" => Some(Self::Mimo),
            "TransferFunction" => Some(Self::TransferFunction),
            "TransferFunctionMatrix" => Some(Self::TransferFunctionMatrix),
            "StateSpace" => Some(Self::StateSpace),
            "MIMOSeries" => Some(Self::MIMOSeries),
            "MIMOParallel" => Some(Self::MIMOParallel),
            "MIMOFeedback" => Some(Self::MIMOFeedback),
            "PIDController" => Some(Self::PIDController),
            "Series" => Some(Self::Series),
            "Parallel" => Some(Self::Parallel),
            "Feedback" => Some(Self::Feedback),
            _ => None,
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlContext {
    fn control_var<'a>(&self, e: &'a Expr) -> Result<&'a Expr>;
    /// The binding has validated the original Python sign before strict
    /// sympification (Python True is accepted, symbolic true is not).
    fn control_feedback_from_validated_args(&self, args: Vec<Expr>) -> Result<Expr>;
    /// Python has applied the source's state-space branch validation.
    fn control_state_connection_from_validated_args(
        &self,
        kind: ControlClass,
        args: Vec<Expr>,
    ) -> Result<Expr>;
    fn control_new(&self, kind: ControlClass, args: Vec<Expr>) -> Result<Expr>;
}

impl ControlContext for crate::Context {
    fn control_var<'a>(&self, e: &'a Expr) -> Result<&'a Expr> {
        match e.node() {
            Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, a) => {
                self.control_var(&a[0].args()[0].args()[0])
            }
            Node::Compound(
                crate::control::head::TRANSFER_FUNCTION | crate::control::head::PID_CONTROLLER,
                a,
            ) => Ok(&a[2]),
            Node::Compound(
                crate::control::head::SERIES
                | crate::control::head::PARALLEL
                | crate::control::head::FEEDBACK
                | crate::control::head::MIMO_SERIES
                | crate::control::head::MIMO_PARALLEL
                | crate::control::head::MIMO_FEEDBACK,
                a,
            ) => self.control_var(&a[0]),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'var'",
                crate::order::class_name(e)
            ))),
        }
    }
    fn control_feedback_from_validated_args(&self, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if args.len() != 3 {
            return Err(Error::Type("Feedback requires sys1, sys2, sign".into()));
        }
        Ok(self.intern_physics(Node::Compound(crate::control::head::FEEDBACK, args.into())))
    }
    fn control_state_connection_from_validated_args(
        &self,
        kind: ControlClass,
        args: Vec<Expr>,
    ) -> Result<Expr> {
        self.check_all(&args)?;
        if !matches!(
            kind,
            ControlClass::Series
                | ControlClass::Parallel
                | ControlClass::MIMOSeries
                | ControlClass::MIMOParallel
        ) {
            return Err(Error::Type("Expected a connection class".into()));
        }
        Ok(self.intern_physics(Node::Compound(kind.head(), args.into())))
    }
    fn control_new(&self, kind: ControlClass, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        if matches!(
            kind,
            ControlClass::Series
                | ControlClass::Parallel
                | ControlClass::MIMOSeries
                | ControlClass::MIMOParallel
                | ControlClass::Feedback
                | ControlClass::MIMOFeedback
        ) && args.iter().any(state_connections::has_state)
        {
            return self.control_state_connection_new(kind, args);
        }
        if kind == ControlClass::StateSpace {
            return self.control_state_space_new(args);
        }
        if kind == ControlClass::MIMOFeedback {
            return self.control_mimo_feedback_new(args);
        }
        if matches!(kind, ControlClass::MIMOSeries | ControlClass::MIMOParallel) {
            return self.control_mimo_new(kind, args);
        }
        if kind == ControlClass::TransferFunctionMatrix {
            return self.control_tfm_new(args);
        }
        if kind == ControlClass::PIDController {
            return self.control_pid_new(args);
        }
        if kind == ControlClass::TransferFunction {
            if args.len() != 3 {
                return Err(Error::Type(
                    "TransferFunction requires num, den, var".into(),
                ));
            }
            if !matches!(args[2].node(), Node::Symbol(_)) {
                return Err(Error::Type("Variable input must be a Symbol.".into()));
            }
            if args[1] == self.zero() {
                return Err(Error::InvalidArgument(
                    "TransferFunction cannot have a zero denominator.".into(),
                ));
            }
            for e in &args[..2] {
                let has_symbol = crate::traverse::post_order(std::slice::from_ref(e))
                    .iter()
                    .any(|n| matches!(n.node(), Node::Symbol(_)));
                if !((crate::build::matching::is_expr(e)
                    || matches!(
                        e.node(),
                        Node::Compound(
                            crate::control::head::TRANSFER_FUNCTION
                                | crate::control::head::PID_CONTROLLER
                                | crate::control::head::SERIES
                                | crate::control::head::PARALLEL,
                            _
                        )
                    ))
                    && has_symbol
                    || crate::assume::is_number(e))
                {
                    return Err(Error::Type(
                        "Unsupported type for numerator or denominator of TransferFunction.".into(),
                    ));
                }
            }
        }
        let mut args = args;
        if kind == ControlClass::Feedback {
            if args.len() != 3 {
                return Err(Error::Type("Feedback requires sys1, sys2, sign".into()));
            }
            if args[1] == self.zero()
                || matches!(args[1].node(), Node::Special(crate::expr::Special::False))
            {
                let var = self.control_var(&args[0])?.clone();
                args[1] = self.control_new(
                    ControlClass::TransferFunction,
                    vec![self.one(), self.one(), var],
                )?;
            }
            for (i, name) in [(0, "sys1"), (1, "sys2")] {
                if !matches!(
                    args[i].node(),
                    Node::Compound(
                        crate::control::head::TRANSFER_FUNCTION
                            | crate::control::head::PID_CONTROLLER
                            | crate::control::head::SERIES
                            | crate::control::head::FEEDBACK,
                        _
                    )
                ) {
                    return Err(Error::Type(format!(
                        "Unsupported type for `{name}` in Feedback."
                    )));
                }
            }
            if args[2] != self.one() && args[2] != self.int(-1) {
                return Err(Error::InvalidArgument("Unsupported type for feedback. `sign` arg should either be 1\n(positive feedback loop) or -1 (negative feedback loop).".into()));
            }
            let product = self.mul_(vec![
                self.control_to_expr(&args[0])?,
                self.control_to_expr(&args[1])?,
            ]);
            if self.simplify(
                &product,
                crate::build::simplify_settings::SimplifyOpts::default(),
            )? == args[2]
            {
                return Err(Error::InvalidArgument(
                    "The equivalent system will have zero denominator.".into(),
                ));
            }
            if self.control_var(&args[0])? != self.control_var(&args[1])? {
                return Err(Error::InvalidArgument(
                    "Both `sys1` and `sys2` should be using the\nsame complex variable.".into(),
                ));
            }
        }
        let args = if matches!(kind, ControlClass::Series | ControlClass::Parallel) {
            let mut flat = Vec::new();
            for arg in args {
                if ControlClass::of_expr(&arg) == Some(kind) {
                    flat.extend_from_slice(arg.args());
                } else {
                    flat.push(arg);
                }
            }
            if flat.is_empty() {
                return Err(Error::InvalidArgument(
                    "At least 1 argument must be passed.".into(),
                ));
            }
            let mut vars = crate::hash::ExprSet::default();
            for arg in &flat {
                if !matches!(
                    ControlClass::of_expr(arg),
                    Some(
                        ControlClass::Siso
                            | ControlClass::TransferFunction
                            | ControlClass::PIDController
                            | ControlClass::Series
                            | ControlClass::Parallel
                            | ControlClass::Feedback
                    )
                ) {
                    return Err(Error::Type("All arguments must be of type <class 'sympy.physics.control.lti.SISOLinearTimeInvariant'>.".into()));
                }
                vars.insert(self.control_var(arg)?.clone());
            }
            if vars.len() != 1 {
                return Err(Error::InvalidArgument(format!(
                    "All transfer functions should use the same complex variable of the\nLaplace transform. {} different values found.",
                    vars.len()
                )));
            }
            flat
        } else {
            args
        };
        Ok(self.intern_physics(Node::Compound(kind.head(), args.into())))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlContextInternal {
    fn control_tf_simplify(&self, a: &[Expr]) -> Result<Expr>;
    /// Printed feedback denominator, whose ordering differs from .den.
    fn control_feedback_print_parts(&self, a: &[Expr], latex: bool) -> (Expr, Expr);
}

impl ControlContextInternal for crate::Context {
    fn control_tf_simplify(&self, a: &[Expr]) -> Result<Expr> {
        let inverse = self.pow_(&a[1], &self.int(-1));
        let product = self.mul_unevaluated(vec![a[0].clone(), inverse])?;
        let opts = bela_polytools::options::PolyOpts {
            expand: false,
            ..Default::default()
        };
        let canceled = self.cancel_opts(&product, &opts)?;
        let (n, d) = self.as_numer_denom(&canceled);
        self.control_new(ControlClass::TransferFunction, vec![n, d, a[2].clone()])
    }
    fn control_feedback_print_parts(&self, a: &[Expr], latex: bool) -> (Expr, Expr) {
        let one = self.one();
        let var = self.control_var(&a[0]).unwrap().clone();
        let unit = self
            .control_new(ControlClass::TransferFunction, vec![one.clone(), one, var])
            .unwrap();
        let is_series =
            |e: &Expr| matches!(e.node(), Node::Compound(crate::control::head::SERIES, _));
        let is_tf = |e: &Expr| {
            matches!(
                e.node(),
                Node::Compound(
                    crate::control::head::TRANSFER_FUNCTION | crate::control::head::PID_CONTROLLER,
                    _
                )
            )
        };
        let na = if is_series(&a[0]) {
            a[0].args().to_vec()
        } else {
            vec![a[0].clone()]
        };
        let da = if is_series(&a[1]) {
            a[1].args().to_vec()
        } else {
            vec![a[1].clone()]
        };
        let tuple_bug = latex && is_series(&a[0]) && is_tf(&a[1]) && a[1] != unit;
        let list = if is_series(&a[0]) && is_series(&a[1]) {
            [na, da].concat()
        } else if is_series(&a[0]) && is_tf(&a[1]) {
            if a[1] == unit {
                na
            } else {
                [na, vec![a[1].clone()]].concat()
            }
        } else if is_tf(&a[0]) && is_series(&a[1]) {
            if a[0] == unit {
                da
            } else {
                [vec![a[0].clone()], da].concat()
            }
        } else if a[0] == unit {
            da
        } else if a[1] == unit {
            na
        } else {
            [na, da].concat()
        };
        let series = self.control_new(ControlClass::Series, list).unwrap();
        let term = if tuple_bug {
            self.intern_physics(Node::Compound(
                Compound::Tuple,
                vec![unit.clone(), series].into(),
            ))
        } else {
            series
        };
        (unit, term)
    }
}

/// Nominal control-class inheritance for the canonical immutable engine views.
/// StateSpace derives from LinearTimeInvariant directly, not its SISO/MIMO
/// abstract subclasses, even when its signal counts happen to be one.
pub fn class_derives(class: ControlClass, base: ControlClass) -> bool {
    if class == base {
        return true;
    }
    use ControlClass as C;
    let parent = match class {
        C::PIDController => Some(C::TransferFunction),
        C::TransferFunction | C::Series | C::Parallel | C::Feedback => Some(C::Siso),
        C::TransferFunctionMatrix | C::MIMOSeries | C::MIMOParallel | C::MIMOFeedback => {
            Some(C::Mimo)
        }
        C::Siso | C::Mimo | C::StateSpace => None,
    };
    parent.is_some_and(|parent| class_derives(parent, base))
}
