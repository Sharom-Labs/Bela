//! Second quantization (`sympy.physics.secondquant`): bosonic and
//! fermionic creation and annihilation operators, Fock states, normal
//! ordering, Wick's theorem and the dummy-index canonicalization used with
//! it. Ported from SymPy 1.14 (BSD-3-Clause), `physics/secondquant.py`.
//!
//! - [`operators`]: the operators, `Dagger` and the anticommuting sort.
//! - [`states`]: Fock states and operators applied to them.
//! - [`ordering`]: `Commutator`, `NO`, contractions and `wicks`.
//! - [`dummies`]: `evaluate_deltas` and `substitute_dummies`.
//! - [`tensors`]: `AntiSymmetricTensor` and index permutations.
//! - [`text`]: the classes' own `str`, `repr` and LaTeX forms.
#[allow(unused_imports)]
use crate::prelude::*;
pub mod head;

pub mod dummies;
pub mod operators;
pub mod ordering;
pub mod states;
pub mod tensors;
pub mod text;

use std::sync::atomic::{AtomicI64, Ordering};

use crate::build::kronecker::custom_fact;
use crate::error::foreign::{ExceptionKind, ForeignError, ForeignException};
use crate::{Error, Expr, Node, Result};

pub use dummies::PrettyIndices;
pub use operators::{
    SortKey, fermion_properties, index_key, is_only_q_annihilator, is_only_q_creator,
    is_q_annihilator, is_q_creator, operator_key, sort_anticommuting,
};
pub use ordering::WicksOpts;

/// The classes of `sympy.physics.secondquant` represented natively.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SqClass {
    Dagger,
    AntiSymmetricTensor,
    SqOperator,
    BosonicOperator,
    Annihilator,
    Creator,
    FermionicOperator,
    AnnihilateBoson,
    CreateBoson,
    AnnihilateFermion,
    CreateFermion,
    FockState,
    BosonState,
    FermionState,
    FockStateKet,
    FockStateBra,
    FockStateBosonKet,
    FockStateBosonBra,
    FockStateFermionKet,
    FockStateFermionBra,
    Commutator,
    NO,
    PermutationOperator,
}

const ALL: [SqClass; 23] = [
    SqClass::Dagger,
    SqClass::AntiSymmetricTensor,
    SqClass::SqOperator,
    SqClass::BosonicOperator,
    SqClass::Annihilator,
    SqClass::Creator,
    SqClass::FermionicOperator,
    SqClass::AnnihilateBoson,
    SqClass::CreateBoson,
    SqClass::AnnihilateFermion,
    SqClass::CreateFermion,
    SqClass::FockState,
    SqClass::BosonState,
    SqClass::FermionState,
    SqClass::FockStateKet,
    SqClass::FockStateBra,
    SqClass::FockStateBosonKet,
    SqClass::FockStateBosonBra,
    SqClass::FockStateFermionKet,
    SqClass::FockStateFermionBra,
    SqClass::Commutator,
    SqClass::NO,
    SqClass::PermutationOperator,
];

impl SqClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dagger => "Dagger",
            Self::AntiSymmetricTensor => "AntiSymmetricTensor",
            Self::SqOperator => "SqOperator",
            Self::BosonicOperator => "BosonicOperator",
            Self::Annihilator => "Annihilator",
            Self::Creator => "Creator",
            Self::FermionicOperator => "FermionicOperator",
            Self::AnnihilateBoson => "AnnihilateBoson",
            Self::CreateBoson => "CreateBoson",
            Self::AnnihilateFermion => "AnnihilateFermion",
            Self::CreateFermion => "CreateFermion",
            Self::FockState => "FockState",
            Self::BosonState => "BosonState",
            Self::FermionState => "FermionState",
            Self::FockStateKet => "FockStateKet",
            Self::FockStateBra => "FockStateBra",
            Self::FockStateBosonKet => "FockStateBosonKet",
            Self::FockStateBosonBra => "FockStateBosonBra",
            Self::FockStateFermionKet => "FockStateFermionKet",
            Self::FockStateFermionBra => "FockStateFermionBra",
            Self::Commutator => "Commutator",
            Self::NO => "NO",
            Self::PermutationOperator => "PermutationOperator",
        }
    }

    /// The key the Python class registers under: `sympy.physics.quantum`
    /// has classes of the same names (`Dagger`, `Commutator`).
    pub fn registry_key(self) -> &'static str {
        match self {
            Self::Dagger => "secondquant.Dagger",
            Self::AntiSymmetricTensor => "secondquant.AntiSymmetricTensor",
            Self::SqOperator => "secondquant.SqOperator",
            Self::BosonicOperator => "secondquant.BosonicOperator",
            Self::Annihilator => "secondquant.Annihilator",
            Self::Creator => "secondquant.Creator",
            Self::FermionicOperator => "secondquant.FermionicOperator",
            Self::AnnihilateBoson => "secondquant.AnnihilateBoson",
            Self::CreateBoson => "secondquant.CreateBoson",
            Self::AnnihilateFermion => "secondquant.AnnihilateFermion",
            Self::CreateFermion => "secondquant.CreateFermion",
            Self::FockState => "secondquant.FockState",
            Self::BosonState => "secondquant.BosonState",
            Self::FermionState => "secondquant.FermionState",
            Self::FockStateKet => "secondquant.FockStateKet",
            Self::FockStateBra => "secondquant.FockStateBra",
            Self::FockStateBosonKet => "secondquant.FockStateBosonKet",
            Self::FockStateBosonBra => "secondquant.FockStateBosonBra",
            Self::FockStateFermionKet => "secondquant.FockStateFermionKet",
            Self::FockStateFermionBra => "secondquant.FockStateFermionBra",
            Self::Commutator => "secondquant.Commutator",
            Self::NO => "secondquant.NO",
            Self::PermutationOperator => "secondquant.PermutationOperator",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        ALL.iter().copied().find(|c| c.name() == s)
    }

    /// An `SqOperator`.
    pub fn is_operator(self) -> bool {
        self >= Self::SqOperator && self <= Self::CreateFermion
    }
    pub fn is_fermionic(self) -> bool {
        matches!(
            self,
            Self::FermionicOperator | Self::AnnihilateFermion | Self::CreateFermion
        )
    }
    pub fn is_bosonic(self) -> bool {
        matches!(
            self,
            Self::BosonicOperator | Self::AnnihilateBoson | Self::CreateBoson
        )
    }
    pub fn is_annihilator(self) -> bool {
        matches!(
            self,
            Self::Annihilator | Self::AnnihilateBoson | Self::AnnihilateFermion
        )
    }
    pub fn is_creator(self) -> bool {
        matches!(
            self,
            Self::Creator | Self::CreateBoson | Self::CreateFermion
        )
    }
    /// A `FockState`.
    pub fn is_state(self) -> bool {
        self >= Self::FockState && self <= Self::FockStateFermionBra
    }
    pub fn is_ket(self) -> bool {
        matches!(
            self,
            Self::FockStateKet | Self::FockStateBosonKet | Self::FockStateFermionKet
        )
    }
    pub fn is_bra(self) -> bool {
        matches!(
            self,
            Self::FockStateBra | Self::FockStateBosonBra | Self::FockStateFermionBra
        )
    }
    pub fn is_fermion_state(self) -> bool {
        matches!(
            self,
            Self::FermionState | Self::FockStateFermionKet | Self::FockStateFermionBra
        )
    }
    pub fn is_boson_state(self) -> bool {
        matches!(
            self,
            Self::BosonState | Self::FockStateBosonKet | Self::FockStateBosonBra
        )
    }
    /// `is_commutative`: `Some(false)` for the operators, states, `NO` and
    /// `Commutator`, `Some(true)` for the tensors, `None` for `Dagger`.
    pub fn commutative(self) -> Option<bool> {
        match self {
            Self::Dagger => None,
            Self::AntiSymmetricTensor | Self::PermutationOperator => Some(true),
            _ => Some(false),
        }
    }
}

/// The class of a second-quantization node.
pub(crate) fn sq_class(e: &Expr) -> Option<SqClass> {
    SqClass::of_expr(e)
}

/// `e.assumptions0.get(key)` is truthy.
pub(crate) fn fact(e: &Expr, key: &str) -> bool {
    custom_fact(e, key) == Some(true)
}

/// The exceptions of `secondquant` (`SecondQuantizationError` and its
/// subclasses), raised by the bindings as the Python classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqErrorKind {
    AppliesOnlyToSymbolicIndex,
    ContractionAppliesOnlyToFermions,
    ViolationOfPauliPrinciple,
    SubstitutionOfAmbigousOperatorFailed,
    WicksTheoremDoesNotApply,
}

/// A `SecondQuantizationError` with its arguments.
#[derive(Debug)]
pub struct SqException {
    pub kind: SqErrorKind,
    pub args: Vec<SqErrorArg>,
}

/// An argument of a [`SqException`].
#[derive(Debug, Clone)]
pub enum SqErrorArg {
    Expr(Expr),
    Bool(bool),
}

impl SqException {
    pub fn class_name(&self) -> &'static str {
        match self.kind {
            SqErrorKind::AppliesOnlyToSymbolicIndex => "AppliesOnlyToSymbolicIndex",
            SqErrorKind::ContractionAppliesOnlyToFermions => "ContractionAppliesOnlyToFermions",
            SqErrorKind::ViolationOfPauliPrinciple => "ViolationOfPauliPrinciple",
            SqErrorKind::SubstitutionOfAmbigousOperatorFailed => {
                "SubstitutionOfAmbigousOperatorFailed"
            }
            SqErrorKind::WicksTheoremDoesNotApply => "WicksTheoremDoesNotApply",
        }
    }

    /// Python Exception's str(args), preserving the classes' own reprs.
    pub fn message(&self) -> String {
        let text = |arg: &SqErrorArg, repr| match arg {
            SqErrorArg::Bool(b) => if *b { "True" } else { "False" }.into(),
            SqErrorArg::Expr(e) => e
                .context()
                .sq_text(e, repr)
                .ok()
                .flatten()
                .unwrap_or_else(|| crate::display::to_str(e)),
        };
        match &self.args[..] {
            [] => String::new(),
            [arg] => text(arg, false),
            args => format!(
                "({})",
                args.iter()
                    .map(|a| text(a, true))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

impl std::fmt::Display for SqException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.kind)
    }
}

impl ForeignException for SqException {
    fn kind(&self) -> ExceptionKind {
        ExceptionKind::Other
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

pub(crate) fn sq_error(kind: SqErrorKind, args: Vec<SqErrorArg>) -> Error {
    Error::Foreign(ForeignError::new(SqException { kind, args }))
}

/// The second-quantization exception of an error, if it is one.
pub fn sq_exception(e: &Error) -> Option<&SqException> {
    match e {
        Error::Foreign(f) => f.payload().downcast_ref::<SqException>(),
        _ => None,
    }
}

pub(crate) fn is_sq_error(e: &Error, kind: SqErrorKind) -> bool {
    sq_exception(e).is_some_and(|x| x.kind == kind)
}

/// `cls.fermi_level`: `FermionState.__new__` sets it on the class it
/// builds, so it is shared by every state of that class (the subclasses
/// see `FermionState`'s until they get their own).
static FERMI_LEVELS: [AtomicI64; 3] = [
    AtomicI64::new(0),
    AtomicI64::new(UNSET),
    AtomicI64::new(UNSET),
];
const UNSET: i64 = i64::MIN;

fn fermi_slot(k: SqClass) -> usize {
    match k {
        SqClass::FockStateFermionKet => 1,
        SqClass::FockStateFermionBra => 2,
        _ => 0,
    }
}

/// The class's `fermi_level`.
pub fn fermi_level(k: SqClass) -> i64 {
    let v = FERMI_LEVELS[fermi_slot(k)].load(Ordering::Relaxed);
    if v == UNSET {
        FERMI_LEVELS[0].load(Ordering::Relaxed)
    } else {
        v
    }
}

pub(crate) fn set_fermi_level(k: SqClass, level: i64) {
    FERMI_LEVELS[fermi_slot(k)].store(level, Ordering::Relaxed);
}

/// A Fermi level given as an expression.
pub(crate) fn level_of(e: &Expr) -> Result<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::InvalidArgument("fermi_level out of range".into())),
        _ => Err(Error::InvalidArgument(
            "fermi_level must be an integer".into(),
        )),
    }
}

/// Whether the scoped second-quantization state is at its default (see
/// `crate::par`).
pub(crate) fn at_default() -> bool {
    ordering::at_default() && dummies::at_default()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SecondquantContext {
    /// `cls(*args)` of a second-quantization class, as SymPy evaluates it
    /// (what rebuilding a node with new arguments does).
    fn sq_new(&self, k: SqClass, args: Vec<Expr>) -> Result<Expr>;
}

impl SecondquantContext for crate::Context {
    fn sq_new(&self, k: SqClass, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        match k {
            SqClass::Dagger => self.sq_dagger(&args[0]),
            SqClass::AntiSymmetricTensor => {
                let upper = args[1].args().to_vec();
                let lower = args[2].args().to_vec();
                self.sq_antisymmetric_tensor(&args[0], upper, lower)
            }
            SqClass::Commutator => self.sq_commutator(&args[0], &args[1]),
            SqClass::NO => self.sq_no(&args[0]),
            SqClass::PermutationOperator => self.sq_permutation_operator(&args[0], &args[1]),
            k if k.is_fermion_state() => {
                let occupations = args[0].args().to_vec();
                let level = args.get(1).map_or(Ok(0), level_of)?;
                self.sq_fermion_state(k, occupations, level)
            }
            k if k.is_state() => {
                let tuple = self.tuple_(args[0].args().to_vec());
                Ok(self.sq_raw(k, vec![tuple]))
            }
            _ => Ok(self.sq_raw(k, args)),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SecondquantContextInternal {
    /// The node itself, its arguments as given.
    fn sq_raw(&self, k: SqClass, args: Vec<Expr>) -> Expr;
    /// Whether `e` contains `x` (`e.has(x)`).
    fn sq_has(&self, e: &Expr, x: &Expr) -> bool;
}

impl SecondquantContextInternal for crate::Context {
    fn sq_raw(&self, k: SqClass, args: Vec<Expr>) -> Expr {
        self.intern_physics(Node::Compound(k.head(), args.into()))
    }
    fn sq_has(&self, e: &Expr, x: &Expr) -> bool {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| n == x)
    }
}
