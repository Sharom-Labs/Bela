//! Neutral data shared by the ODE implementation and legacy callers.

use bela_core::Expr;

/// The options of `dsolve` and `classify_ode`.
#[derive(Clone, Debug, Default)]
pub struct OdeOpts {
    /// `hint` (`"default"` when empty).
    pub hint: String,
    pub ics: Vec<(Expr, Expr)>,
    pub xi: Option<Expr>,
    pub eta: Option<Expr>,
    /// `x0` (0 when `None`).
    pub x0: Option<Expr>,
    /// `n` (the number of series terms).
    pub n: Option<usize>,
}

impl OdeOpts {
    pub fn hint(&self) -> &str {
        if self.hint.is_empty() {
            "default"
        } else {
            &self.hint
        }
    }
}

/// What `checkodesol` returns for one solution: a pair, or a list of
/// pairs when solving for `func` gave several.
#[derive(Clone, Debug)]
pub enum CheckOut {
    One(bool, Expr),
    /// `(True, 0)` with Python's int `0`.
    IntZero,
    Many(Vec<CheckOut>),
}

use std::sync::OnceLock;

use bela_core::{Context, Error, Result};

type Classify = fn(&Context, &Expr, Option<&Expr>, bool, &OdeOpts) -> Result<Vec<String>>;
type CheckOne = fn(&Context, &Expr, &Expr, &Expr, Option<usize>, bool) -> Result<CheckOut>;
type CheckSystem =
    fn(&Context, &[Expr], &[Expr], Option<&[Expr]>) -> Result<(bool, Vec<Option<Expr>>)>;

pub struct LegacyOde {
    pub order: fn(&Expr, &Expr) -> usize,
    pub homogeneous_order: fn(&Context, &Expr, &[Expr]) -> Result<Option<Expr>>,
    pub classify: Classify,
    pub infer_function: fn(&Context, &Expr, &[Expr]) -> Result<Expr>,
    pub check_one: CheckOne,
    pub check_system: CheckSystem,
}

static SERVICE: OnceLock<LegacyOde> = OnceLock::new();

/// Called by the engine when installing the legacy API's implementation.
pub fn install_legacy(service: LegacyOde) {
    let _ = SERVICE.set(service);
}

pub fn service() -> Result<&'static LegacyOde> {
    SERVICE.get().ok_or_else(|| {
        Error::Unsupported(
            "legacy ODE service is not installed; call bela_engine::install_all()".into(),
        )
    })
}
