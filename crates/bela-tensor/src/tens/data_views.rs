//! Identity-preserving runtime views of deprecated tensor components.
//!
//! Mathematical components remain in `valued`. The opaque owner is only a
//! view of that state (Python arrays and native values use the same path).
//! Detach the per-thread list before reading a view: reading may invoke user
//! code and reenter tensor operations. No RefCell borrow crosses a callback.
use super::{
    arrays::Arr,
    valued::{self as vd, Data, Kind},
};
use std::any::Any;
use std::cell::RefCell;
use std::sync::Arc;
use bela_core::{Expr, Result};

pub type Owner = Arc<dyn Any + Send + Sync>;
struct View {
    head: Expr,
    owner: Owner,
    seen: Vec<Expr>,
}
thread_local! {
    static STORED:RefCell<Vec<View>>=const{RefCell::new(Vec::new())};
}
pub fn head_entries(e: &Expr) -> Result<Option<Vec<Expr>>> {
    Ok(match vd::data_of(e)? {
        Some(Data::Array(Kind::Mutable, a)) => Some(a.data),
        _ => None,
    })
}
pub fn sync(mut read: impl FnMut(&Owner) -> Result<Arr>) -> Result<()> {
    let entries = STORED.with_borrow_mut(std::mem::take);
    let mut keep = Vec::with_capacity(entries.len());
    for mut view in entries {
        let now = read(&view.owner)?;
        if now.data != view.seen {
            view.seen = now.data.clone();
            vd::set_data(&view.head, now)?;
            keep.push(view);
        } else if head_entries(&view.head)?.as_ref() == Some(&view.seen) {
            keep.push(view);
        }
    }
    STORED.with_borrow_mut(|s| s.extend(keep));
    Ok(())
}
pub fn store(head: &Expr, owner: Owner, seen: Vec<Expr>) {
    let removed = STORED.with_borrow_mut(|s| {
        let mut removed = Vec::new();
        let mut i = 0;
        while i < s.len() {
            if &s[i].head == head {
                removed.push(s.remove(i));
            } else {
                i += 1;
            }
        }
        s.push(View {
            head: head.clone(),
            owner,
            seen,
        });
        removed
    });
    drop(removed);
}
pub fn get(head: &Expr) -> Option<Owner> {
    STORED.with_borrow(|s| s.iter().find(|v| &v.head == head).map(|v| v.owner.clone()))
}
pub fn forget(head: &Expr) {
    let removed = STORED.with_borrow_mut(|s| {
        let mut removed = Vec::new();
        let mut i = 0;
        while i < s.len() {
            if &s[i].head == head {
                removed.push(s.remove(i));
            } else {
                i += 1;
            }
        }
        removed
    });
    drop(removed);
}
pub(crate) fn at_default() -> bool {
    STORED.with_borrow(|s| s.is_empty())
}
