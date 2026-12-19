//! E1 class-specific numeric adapters, above the generic evaluator.
#[allow(unused_imports)]
use crate::prelude::*;
pub(crate) mod gamma_numeric;
pub(crate) mod numbers;
pub mod special_numeric;

use crate::assume::{facts, is_number};
use crate::expr::{Expr, Func, Node, Special};
use bela_mp::context::MpNum;
use bela_mp::mpf::{self as mp, Mpf, Rnd};
const RND: Rnd = Rnd::Nearest;
