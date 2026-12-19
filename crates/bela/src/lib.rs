// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(
    all(test, target_os = "macos", debug_assertions),
    allow(linker_messages)
)]
#![doc = include_str!("../README.md")]

pub mod typed_core;
mod verified;
mod verified_ops;
pub use bela_result_checkers::{
    CompletenessCertificate, Verdict as CheckerVerdict, admits_total_scalar,
};
pub use verified::{
    Certificate, Detail, Envelope, VerificationError, check_dsolve_with_evidence,
    check_equivalence_with_evidence, check_solve_with_evidence, declared_evidence,
    dsolve_with_evidence, full_simplify_with_evidence, legacy_verified_evidence,
    solve_candidate_with_evidence, solve_with_evidence, verification_limits,
};
pub use verified_ops::*;

pub use bela_core::{Context, Expr};
pub use bela_parsing::sympy::Fail as ParseError;

/// Parse SymPy-style expression syntax into the given context.
pub fn parse(ctx: &Context, source: &str) -> Result<Expr, ParseError> {
    bela_engine::install_table_by_name(bela_native::parser_call);
    bela_engine::install_all();
    bela_parsing::sympy::parse_expr(ctx, source)
}
use bela_native::{Ctx, NativeHost, Value, bind::run_op};
use bela_operation_schema::{Checker, Declaration, Domain, Unknown, declaration};
pub use bela_operation_schema::{Completeness, Evidence, explain_declaration, manifest};

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    ContextMismatch,
    UnsupportedDomain,
    Budget,
    Schema(String),
    Kernel(bela_native::NativeError),
    Verification(Evidence),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ContextMismatch => f.write_str("operands must share a context"),
            Self::UnsupportedDomain => f.write_str("outside the native pilot's polynomial domain"),
            Self::Budget => f.write_str("native pilot polynomial budget exceeded"),
            Self::Schema(message) => f.write_str(message),
            Self::Kernel(error) => write!(f, "native kernel: {error:?}"),
            Self::Verification(state) => write!(f, "verification: {state:?}"),
        }
    }
}

impl std::error::Error for Error {}

macro_rules! facade {
    ($( $name:ident($($arg:ident: $ty:ident),*) -> $out:ident {
        id: $id:literal, legacy: $legacy:literal, domain: $domain:ident, unknown: $unknown:ident,
        side_conditions: $conditions:literal, evidence: $evidence:ident,
        cost: $cost:ident, owner: $owner:literal, checker: $checker:ident,
        summary: $summary:literal, example: $example:literal, python_example: $python:literal
        $(, extension: { admit: $admit:path, produce: $produce:path, check: $check:path,
            condition: $condition:literal, claim: $claim:literal, budget: $budget:literal })?
    })*) => {$(
        #[doc = $summary]
        pub fn $name($($arg: &$ty),*) -> Result<$out, Error> {
            execute($id, &[$($arg),*], false).map(|(value, _)| value)
        }
        pub mod $name {
            use super::*;
            /// Return a verified value and its evidence, or fail closed.
            pub fn with_evidence($($arg: &$ty),*) -> Result<($out, Evidence), Error> {
                execute($id, &[$($arg),*], true)
            }

            /// Produce an evidence envelope or refuse the requested minimum.
            pub fn with_minimum_evidence($($arg: &$ty,)* minimum: Evidence) -> verified::Result<$out> {
                if $id == "calculus.integrate" {
                    verified::declared_evidence($id, &[$($arg),*], None, minimum)
                } else {
                    verified::pilot($id, &[$($arg),*], minimum)
                }
            }
            /// Require a proof; never return an unverified result.
            pub fn verified($($arg: &$ty),*) -> Result<$out, Error> {
                execute($id, &[$($arg),*], true).map(|(value, _)| value)
            }
        }
    )*};
}
bela_operation_schema::operation_declarations!(facade);

// These limits bound admission and checking, not a replacement for engine
// interrupts. Charge each visited occurrence (shared DAGs are not free here).
const NODES: usize = 256;
const DEGREE: u32 = 16;
const BITS: u64 = bela_result_checkers::POLYNOMIAL_ADMISSION_BITS;

fn polynomial(
    e: &Expr,
    symbol: &mut Option<Expr>,
    fuel: &mut usize,
    max_degree: u32,
) -> Result<(u32, u64), Error> {
    use bela_result_checkers::PolynomialAdmission;
    bela_result_checkers::polynomial_bounds(e, symbol, fuel, max_degree).map_err(|e| match e {
        PolynomialAdmission::Budget => Error::Budget,
        PolynomialAdmission::OutsideDomain => Error::UnsupportedDomain,
    })
}

// The agent adapter uses the declaration's narrow domain even when the
// verified envelope producer also supports broader native inputs.
fn admit(d: &Declaration, args: &[&Expr]) -> Result<(Option<Expr>, bool), Error> {
    if args.len() != d.parameters.len() {
        return Err(Error::Schema("wrong argument count".into()));
    }
    let f = args[0];
    if args.iter().any(|e| !f.same_context(e)) {
        return Err(Error::ContextMismatch);
    }
    let mut symbol = if d.domain == Domain::PolynomialInSymbol {
        if !matches!(args[1].node(), bela_core::Node::Symbol(_))
            || !bela_core::assume::commutes(args[1])
        {
            return Err(Error::UnsupportedDomain);
        }
        Some(args[1].clone())
    } else {
        None
    };
    let mut fuel = NODES;
    for arg in args {
        match polynomial(arg, &mut symbol, &mut fuel, DEGREE) {
            Err(Error::UnsupportedDomain) if d.unknown == Unknown::KeepInput => {
                return Ok((symbol, false));
            }
            checked => {
                checked?;
            }
        }
    }
    Ok((symbol, true))
}

fn execute(id: &str, args: &[&Expr], verified: bool) -> Result<(Expr, Evidence), Error> {
    let d = declaration(id).expect("generated operation ID");
    if let Some(extension) = d.extension {
        // Even ordinary extension calls must pass the exact checker.
        return verified::extension(d, extension, args, None, Evidence::Proved)
            .map(|r| (r.result, r.evidence))
            .map_err(|e| Error::Verification(e.achieved));
    }
    let (mut symbol, admitted) = admit(d, args)?;
    if verified && !matches!(d.evidence, Evidence::Proved | Evidence::Checked) {
        return Err(Error::Verification(d.evidence));
    }
    let f = args[0];
    if !admitted {
        return Ok((f.clone(), Evidence::Proved));
    }
    bela_engine::install_all();
    let ctx = f.context();
    let op = legacy(d)?;
    let values = args.iter().map(|e| Value::Expr((*e).clone())).collect();
    let value =
        match run_op(&Ctx::new(&ctx, &NativeHost), op, values, vec![]).map_err(Error::Kernel)? {
            Value::Expr(e) => e,
            _ => {
                return Err(Error::Schema(format!(
                    "{}: legacy kernel did not return an expression",
                    d.id
                )));
            }
        };
    if d.domain == Domain::PolynomialInSymbol {
        let mut output_fuel = NODES;
        // A derivative alone doesn't certify branch- or domain-sensitive
        // primitives. Require the result to stay in the polynomial domain.
        if polynomial(&value, &mut symbol, &mut output_fuel, DEGREE + 1).is_err() {
            return Err(if verified {
                Error::Verification(Evidence::Inconclusive)
            } else {
                Error::UnsupportedDomain
            });
        }
    }
    if verified && d.checker == Checker::Greatestness {
        return match bela_result_checkers::check_gcd(args[0], args[1], &value) {
            bela_result_checkers::Verdict::ProvenByExactCheck { .. } => {
                Ok((value, Evidence::Proved))
            }
            _ => Err(Error::Verification(Evidence::Inconclusive)),
        };
    }
    if d.unknown == Unknown::KeepInput || verified {
        let candidate = if verified && d.checker == Checker::Differentiate {
            // The antiderivative may exceed the input's degree by one. Apply
            // the bounds to its derivative before expanding/normalizing it.
            bela_core::diff::diff(&value, args[1])
                .map_err(|_| Error::Verification(Evidence::Inconclusive))?
        } else {
            value.clone()
        };
        let mut check_fuel = NODES;
        let safe = polynomial(&candidate, &mut symbol, &mut check_fuel, DEGREE).is_ok();
        let equality =
            safe && matches!((ctx.expand(f), ctx.expand(&candidate)), (Ok(a), Ok(b)) if a == b);
        if !equality {
            return if d.unknown == Unknown::KeepInput {
                Ok((f.clone(), Evidence::Proved))
            } else {
                Err(Error::Verification(Evidence::Inconclusive))
            };
        }
        return Ok((value, Evidence::Proved));
    }
    Ok((value, Evidence::Unsupported))
}

fn legacy(d: &Declaration) -> Result<&'static bela_native::Op, Error> {
    bela_native::find(d.legacy)
        .filter(|op| op.name == d.name && op.sympy == d.legacy && op.receiver.is_none())
        .ok_or_else(|| Error::Schema(format!("{}: missing compatible legacy registration", d.id)))
}

/// Check that the typed pilot projection remains compatible with the legacy
/// registration without treating the legacy binder as the new public signature.
pub fn shadow_check() -> Result<(), Error> {
    bela_operation_schema::validate(bela_operation_schema::OPERATIONS).map_err(Error::Schema)?;
    use bela_native::op::{Kind, Ty};
    for d in bela_operation_schema::OPERATIONS {
        if d.extension.is_some() {
            continue;
        }
        let op = legacy(d)?;
        let prefix = op
            .params
            .iter()
            .take(d.parameters.len())
            .collect::<Vec<_>>();
        let compatible = if d.domain == Domain::PolynomialInSymbol {
            matches!(op.params.first(), Some(p) if p.kind == Kind::VarArgs && p.ty == Ty::Any)
        } else {
            prefix.len() == d.parameters.len()
                && prefix.iter().zip(d.parameters).all(|(old, (new, _))| {
                    old.name == *new && old.kind == Kind::Positional && old.ty == Ty::Expr
                })
        };
        if !compatible || !matches!(op.result, Ty::Expr | Ty::Any) {
            return Err(Error::Schema(format!(
                "{}: legacy signature changed: {}",
                d.id,
                op.text_signature()
            )));
        }
    }
    Ok(())
}

pub use bela_physics::units::exact as exact_units;
