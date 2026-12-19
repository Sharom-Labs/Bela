//! Series heads retain their legacy family/index hash and ordering.
use crate::ext::{ExtFamily, ExtHead, families::SERIES, flags};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Expr, Node, Result};

use super::SeriesClass;

impl SeriesClass {
    pub const fn head(self) -> Compound {
        // Preserve the old Series classification; do not change sequence
        // arithmetic while moving it. No new head flag bits are allocated.
        let mut bits = 0;
        if matches!(
            self,
            Self::FourierSeries | Self::FiniteFourierSeries | Self::FormalPowerSeries
        ) {
            bits |= flags::SUBS;
        }
        if self as u16 >= Self::FormalPowerSeries as u16 {
            bits |= flags::DERIVATIVE;
        }
        Compound::Ext(ExtHead::new(SERIES, self as u16, bits))
    }

    pub fn of(head: Compound) -> Option<Self> {
        match head {
            Compound::Ext(h) if h.family == SERIES => Self::ALL.get(usize::from(h.index)).copied(),
            _ => None,
        }
    }

    pub fn of_expr(e: &Expr) -> Option<Self> {
        match e.node() {
            Node::Compound(head, _) => Self::of(*head),
            _ => None,
        }
    }
}

fn class(h: ExtHead) -> SeriesClass {
    SeriesClass::ALL[usize::from(h.index)]
}

pub(super) struct SeriesFamily;

impl ExtFamily for SeriesFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }

    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        cx.series_rebuild(class(h), args)
    }

    fn subs(
        &self,
        cx: &Context,
        e: &Expr,
        old: &Expr,
        _new: &Expr,
    ) -> Option<Result<Option<Expr>>> {
        let c = SeriesClass::of_expr(e)?;
        if c.is_fourier() {
            Some(Ok(cx.fourier_eval_subs(e, old)))
        } else if c.is_fps() && !c.is_finite_fps() {
            Some(Ok(cx.fps_eval_subs(e, old)))
        } else {
            None
        }
    }

    fn derivative(&self, cx: &Context, e: &Expr, x: &Expr) -> Option<Result<Expr>> {
        SeriesClass::of_expr(e).filter(|c| c.is_fps())?;
        Some(cx.fps_derivative(e, x))
    }

    fn bound_variables(&self, e: &Expr) -> Option<Vec<Expr>> {
        Some(super::sequences::variables(e))
    }

    fn leading_term(&self, cx: &Context, e: &Expr, _x: &Expr) -> Option<Result<Expr>> {
        let c = SeriesClass::of_expr(e)?;
        if c.is_fourier() {
            Some(cx.fourier_leading_term(e))
        } else if c.is_fps() {
            Some(cx.fps_leading_term(e))
        } else {
            None
        }
    }
}

#[cfg(test)]
#[path = "family/tests.rs"]
mod tests;
