//! Iterative node destruction and thread-exit cache release.

use super::*;

thread_local! {
    static PENDING_DROPS: RefCell<Vec<Expr>> = const { RefCell::new(Vec::new()) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
}

/// Drop expressions held by a thread-local cache as its thread exits:
/// iteratively while this thread's drop queue still exists, and otherwise
/// leak them, since a recursive drop of a deep expression could overflow
/// the stack.
pub(crate) fn drop_at_thread_exit(exprs: Vec<Expr>) {
    if PENDING_DROPS.try_with(|_| ()).is_ok() {
        drop(exprs);
    } else {
        std::mem::forget(exprs);
    }
}

impl Drop for NodeInner {
    fn drop(&mut self) {
        let me = self as *const NodeInner;
        {
            let thash = self.table_hash();
            let mut table = self.ctx.shard(thash);
            if let Ok(entry) = table.find_entry(thash, |w| std::ptr::eq(w.as_ptr(), me)) {
                entry.remove();
            }
        }
        // Only now that no thread can reach the node through the table (the
        // interner reads entries' fields, `anchor` among them, under the
        // shard lock while their last reference may be going) may a field
        // change. The anchor is released below, outside the lock: dropping
        // its last reference takes a shard lock.
        let anchor = self.anchor.take();
        if anchor.is_some() {
            VARIANTS.fetch_sub(1, Relaxed);
        }
        // Release children iteratively, so dropping a deep expression can't
        // overflow the stack. If thread-locals are gone (thread exit), drop
        // them recursively, with more stack when little is left.
        let mut children = self.node.take_children();
        if let Some(a) = anchor {
            children.push(a);
        }
        let Ok(()) = PENDING_DROPS.try_with(|_| ()) else {
            crate::recursion::with_stack_at_exit(|| drop(children));
            return;
        };
        if children.is_empty() {
            return;
        }
        PENDING_DROPS.with_borrow_mut(|p| p.extend(children));
        if DRAINING.get() {
            return;
        }
        DRAINING.set(true);
        while let Some(e) = PENDING_DROPS.with_borrow_mut(Vec::pop) {
            drop(e);
        }
        DRAINING.set(false);
    }
}
