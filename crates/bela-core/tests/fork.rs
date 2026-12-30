//! Dummies in the child of a real fork, made while other threads of the
//! parent make and hash some.
#![cfg(unix)]

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use bela_core::{Context, Expr, Node};

const FORKS: usize = 300;

fn index(e: &Expr) -> i64 {
    match e.node() {
        Node::Symbol(s) => s.dummy_index().unwrap().to_i64().unwrap(),
        _ => panic!("a symbol"),
    }
}

fn dummy(c: &Context) -> Expr {
    c.dummy(Some("t"), &[], None).unwrap()
}

/// In the child: 0 if its dummies are its own and the old one is found again.
fn child(old: i64, old_hash: u64) -> i32 {
    // Its own context: the threads may hold locks of theirs.
    let c = Context::new();
    bela_core::par::after_fork_in_child();
    let new = dummy(&c);
    let again = c.dummy(Some("t"), &[], Some(old as u64)).unwrap();
    let apart = index(&new).abs_diff(old) > u64::from(u32::MAX);
    i32::from(!apart || again.structural_hash() != old_hash)
}

#[test]
fn a_forked_child_never_waits_for_a_thread_of_its_parent() {
    // Everything that is made on first use, before the threads start.
    let first = dummy(&Context::new());
    let (old, old_hash) = (index(&first), first.structural_hash());
    static STOP: AtomicBool = AtomicBool::new(false);
    let threads: Vec<_> = (0..3)
        .map(|_| {
            std::thread::spawn(|| {
                let c = Context::new();
                while !STOP.load(Relaxed) {
                    dummy(&c);
                }
            })
        })
        .collect();
    let mut wrong = Vec::new();
    for _ in 0..FORKS {
        // SAFETY: the child touches nothing that the threads may have
        // locked but what is tested here, and leaves without cleaning up.
        // An alarm ends it if it hangs.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            unsafe { libc::alarm(5) };
            let code = child(old, old_hash);
            unsafe { libc::_exit(code) };
        }
        assert!(pid > 0, "fork failed");
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0) };
        if status != 0 {
            wrong.push(status);
            break;
        }
    }
    STOP.store(true, Relaxed);
    threads.into_iter().for_each(|t| t.join().unwrap());
    assert!(wrong.is_empty(), "the child ended with status {wrong:?}");
}

#[test]
fn many_forks_inside_each_other_keep_every_dummy() {
    let c = Context::new();
    let made: Vec<_> = (0..200)
        .map(|_| {
            bela_core::par::after_fork_in_child();
            dummy(&c)
        })
        .collect();
    for e in &made {
        let again = c.dummy(Some("t"), &[], Some(index(e) as u64)).unwrap();
        assert_eq!(again.id(), e.id());
    }
}
