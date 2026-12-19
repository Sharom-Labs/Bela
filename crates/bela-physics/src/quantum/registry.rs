//! Which class is which: the quantum classes registered by the Python
//! package, the built-in classes of their MRO, the methods a user class
//! defines, and the host that calls those methods.
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};

use crate::opaque::OpaqueClass;
use crate::{Expr, Node, Result};

macro_rules! roles {
    ($($r:ident),* $(,)?) => {
        /// The built-in classes of `sympy.physics.quantum`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum QRole { $($r),* }

        impl QRole {
            pub fn name(self) -> &'static str {
                match self { $(QRole::$r => stringify!($r)),* }
            }

            pub fn from_name(s: &str) -> Option<QRole> {
                match s { $(stringify!($r) => Some(QRole::$r),)* _ => None }
            }
        }
    };
}

roles!(
    QExpr,
    HilbertSpace,
    ComplexSpace,
    L2,
    FockSpace,
    TensorProductHilbertSpace,
    TensorPowerHilbertSpace,
    DirectSumHilbertSpace,
    Operator,
    HermitianOperator,
    UnitaryOperator,
    IdentityOperator,
    OuterProduct,
    DifferentialOperator,
    StateBase,
    KetBase,
    BraBase,
    State,
    Ket,
    Bra,
    TimeDepState,
    TimeDepKet,
    TimeDepBra,
    OrthogonalState,
    OrthogonalKet,
    OrthogonalBra,
    InnerProduct,
    TensorProduct,
    Commutator,
    AntiCommutator,
    Wavefunction,
    FermionOp,
    FermionFockKet,
    FermionFockBra,
    Wigner3j,
    CG,
    Wigner6j,
    Wigner9j,
    // `sympy.physics.wigner.Wigner3j`, a `Function`.
    Wigner3jFn,
    HBar,
    SpinOpBase,
    JplusOp,
    JminusOp,
    JxOp,
    JyOp,
    JzOp,
    J2Op,
    Rotation,
    WignerD,
    SpinState,
    JxKet,
    JxBra,
    JyKet,
    JyBra,
    JzKet,
    JzBra,
    CoupledSpinState,
    JxKetCoupled,
    JxBraCoupled,
    JyKetCoupled,
    JyBraCoupled,
    JzKetCoupled,
    JzBraCoupled,
    Tr,
    XOp,
    YOp,
    ZOp,
    PxOp,
    XKet,
    XBra,
    PxKet,
    PxBra,
    PositionState3D,
    PositionKet3D,
    PositionBra3D,
    QubitState,
    Qubit,
    QubitBra,
    IntQubitState,
    IntQubit,
    IntQubitBra,
    Gate,
    CGate,
    CGateS,
    UGate,
    OneQubitGate,
    TwoQubitGate,
    IdentityGate,
    HadamardGate,
    XGate,
    YGate,
    ZGate,
    PhaseGate,
    TGate,
    CNotGate,
    SwapGate,
    Density,
    RkGate,
    Fourier,
    QFT,
    IQFT,
    SigmaOpBase,
    SigmaX,
    SigmaY,
    SigmaZ,
    SigmaMinus,
    SigmaPlus,
    SigmaZKet,
    SigmaZBra,
    GateIdentity,
    BosonOp,
    BosonFockKet,
    BosonFockBra,
    BosonCoherentKet,
    BosonCoherentBra,
    PIABHamiltonian,
    PIABKet,
    PIABBra,
    SHOOp,
    RaisingOp,
    LoweringOp,
    NumberOp,
    Hamiltonian,
    SHOState,
    SHOKet,
    SHOBra,
    OracleGateFunction,
    OracleGate,
    WGate,
);

/// A registered class: its built-in quantum classes in MRO order (the
/// first is the class itself when it is built in) and the methods defined
/// by its classes that are not bela's own.
#[derive(Debug)]
pub struct QInfo {
    pub class: OpaqueClass,
    pub roles: Vec<QRole>,
    pub user: HashSet<String>,
}

impl QInfo {
    /// The nearest built-in class.
    pub fn role(&self) -> QRole {
        self.roles[0]
    }

    /// `isinstance(obj, R)` for the built-in class `R`.
    pub fn is(&self, r: QRole) -> bool {
        self.roles.contains(&r)
    }

    /// Whether the class itself is the built-in class (not a subclass).
    pub fn is_builtin(&self) -> bool {
        builtin(self.role()).is_some_and(|c| c == self.class)
    }

    /// Whether a user class defines `name`.
    pub fn defines(&self, name: &str) -> bool {
        self.user.contains(name)
    }

    pub fn name(&self) -> &str {
        self.class.name()
    }
}

#[derive(Default)]
struct Registry {
    by_id: HashMap<u64, Arc<QInfo>>,
    builtin: HashMap<QRole, OpaqueClass>,
}

static REGISTRY: OnceLock<RwLock<Registry>> = OnceLock::new();

fn reg() -> &'static RwLock<Registry> {
    REGISTRY.get_or_init(Default::default)
}

/// Register `class` with the built-in classes of its MRO and its user
/// methods.
pub fn register_class(class: &OpaqueClass, roles: Vec<QRole>, user: Vec<String>) {
    crate::install();
    // With no user methods, every hook is bela's own (native) code.
    if user.is_empty() {
        class.mark_pure();
    }
    let info = Arc::new(QInfo {
        class: class.clone(),
        roles,
        user: user.into_iter().collect(),
    });
    class.set_ext(&super::ext::QUANTUM, super::ext::flags(&info));
    let mut r = reg().write().unwrap_or_else(|e| e.into_inner());
    r.by_id.insert(class.id(), info);
}

/// Register the built-in class of `role`.
pub fn register_builtin(role: QRole, class: &OpaqueClass) {
    let mut r = reg().write().unwrap_or_else(|e| e.into_inner());
    r.builtin.insert(role, class.clone());
}

/// The built-in class of `role`, if the package is loaded.
pub fn builtin(role: QRole) -> Option<OpaqueClass> {
    let registered = {
        let r = reg().read().unwrap_or_else(|e| e.into_inner());
        r.builtin.get(&role).cloned()
    };
    registered.or_else(|| super::native::builtin(role))
}

/// The registration of a class.
pub fn class_info(class: &OpaqueClass) -> Option<Arc<QInfo>> {
    let r = reg().read().unwrap_or_else(|e| e.into_inner());
    r.by_id.get(&class.id()).cloned()
}

/// The registration of the class of `e`, if it is a quantum class.
pub fn info(e: &Expr) -> Option<Arc<QInfo>> {
    match e.node() {
        Node::Opaque(c, _) => class_info(c),
        _ => None,
    }
}

/// `isinstance(e, R)` for the built-in class `R`.
pub fn is(e: &Expr, r: QRole) -> bool {
    info(e).is_some_and(|i| i.is(r))
}

/// The nearest built-in class of `e`'s class.
pub fn role(e: &Expr) -> Option<QRole> {
    info(e).map(|i| i.role())
}

/// Host-owned argument data forwarded unchanged to a user hook. The engine
/// neither interprets this payload nor executes default mathematics with it.
#[derive(Clone)]
pub struct QForeign(pub Arc<dyn std::any::Any + Send + Sync>);

impl std::fmt::Debug for QForeign {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<quantum host argument>")
    }
}

/// A value passed to or returned by a Python method.
#[derive(Clone, Debug)]
pub enum QArg {
    None,
    Expr(Expr),
    Class(OpaqueClass),
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    List(Vec<QArg>),
    /// A Python `set` or `frozenset`, in its iteration order.
    Set(Vec<QArg>),
    /// A Python object the core doesn't look into (a numpy matrix, ...).
    Object(u64),
    /// An uninterpreted, owned argument to a genuine host-defined hook.
    Foreign(QForeign),
}

impl QArg {
    pub fn expr(&self) -> Option<&Expr> {
        match self {
            QArg::Expr(e) => Some(e),
            _ => None,
        }
    }

    /// Python truthiness of a flag value.
    pub fn truthy(&self) -> bool {
        match self {
            QArg::None => false,
            QArg::Bool(b) => *b,
            QArg::Int(i) => *i != 0,
            QArg::Float(x) => *x != 0.0,
            QArg::Str(s) => !s.is_empty(),
            QArg::List(v) | QArg::Set(v) => !v.is_empty(),
            QArg::Expr(e) => !e.is_zero(),
            _ => true,
        }
    }

    /// The value sympified, for an expression or a Python number.
    pub fn sympified(&self) -> Option<Expr> {
        match self {
            QArg::Expr(e) => Some(e.clone()),
            QArg::Int(i) => Some(crate::Context::global().integer(*i)),
            QArg::Float(x) => Some(crate::Context::global().float(*x)),
            _ => None,
        }
    }
}

/// Keyword options (`**options`), in order.
pub type Opts = Vec<(String, QArg)>;

/// `options.get(key)`.
pub fn opt<'a>(opts: &'a Opts, key: &str) -> Option<&'a QArg> {
    opts.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `options[key] = value`.
pub fn set_opt(opts: &mut Opts, key: &str, value: QArg) {
    match opts.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = value,
        None => opts.push((key.to_string(), value)),
    }
}

/// `options.pop(key)`.
pub fn pop_opt(opts: &mut Opts, key: &str) -> Option<QArg> {
    let i = opts.iter().position(|(k, _)| k == key)?;
    Some(opts.remove(i).1)
}

/// Calls into the Python classes.
pub trait QuantumHost: Send + Sync {
    /// `recv.name(*args, **opts)`: a method of an instance (or of a class
    /// when `recv` is one). `Error::NotImplemented` for Python's
    /// `NotImplementedError`.
    fn call(&self, recv: &QArg, name: &str, args: &[QArg], opts: &Opts) -> Result<QArg>;

    /// `cls(*args)`: an instance of the class, through its constructor.
    fn construct(&self, class: &OpaqueClass, args: &[Expr]) -> Result<Expr>;

    /// `getattr(recv, name)`: an attribute (a class attribute or a
    /// property) defined by a user class.
    fn getattr(&self, recv: &QArg, name: &str) -> Result<QArg>;
}

static HOST: OnceLock<Box<dyn QuantumHost>> = OnceLock::new();

pub fn install_host(h: Box<dyn QuantumHost>) {
    let _ = HOST.set(h);
}

pub(crate) fn host() -> Option<&'static dyn QuantumHost> {
    HOST.get().map(|h| &**h)
}

/// `getattr(recv, name)` of an attribute a user class defines, or `None`
/// when no user class defines it.
pub(crate) fn user_attr(info: &QInfo, recv: &QArg, name: &str) -> Option<Result<QArg>> {
    if !info.defines(name) {
        return None;
    }
    let h = host()?;
    Some(h.getattr(recv, name))
}

/// `recv.name(*args, **opts)` of a user method of `info`'s class, or
/// `None` when no user class defines it.
pub(crate) fn user_call(
    info: &QInfo,
    recv: &QArg,
    name: &str,
    args: &[QArg],
    opts: &Opts,
) -> Option<Result<QArg>> {
    if !info.defines(name) {
        return None;
    }
    let h = host()?;
    Some(h.call(recv, name, args, opts))
}
