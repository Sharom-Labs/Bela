//! Optics (`sympy.physics.optics`): Gaussian and geometric ray optics,
//! media, polarization, refraction utilities and transverse waves.
//! Ported from SymPy 1.14 (BSD-3-Clause).
//!
//! The classes (`RayTransferMatrix`, `BeamParameter`, `Medium`, `TWave`)
//! are Python shells over plain nodes; their constructors and properties
//! are computed here.
#[allow(unused_imports)]
use crate::prelude::*;
pub mod gaussopt;
pub mod medium;
pub mod polarization;
pub mod utils;
pub mod waves;

pub use gaussopt::{BeamArgs, RayTransferKind};
pub use medium::Vacuum;
pub use utils::{Incident, PyScalar, Refracted, is_number};
pub use waves::TWaveArgs;
