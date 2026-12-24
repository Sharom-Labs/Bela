//! The main pthread's advertised stack can be larger than the mapped stack.
//! The soft resource limit also bounds that stack; the rest is a guard region.

pub(super) struct MainStack {
    high: usize,
    advertised_low: usize,
    usable_low: usize,
}

impl MainStack {
    pub(super) fn current() -> Option<Self> {
        // SAFETY: these queries only inspect the current thread and process.
        // getrlimit initializes `limit` on success.
        unsafe {
            if libc::pthread_main_np() == 0 {
                return None;
            }
            let thread = libc::pthread_self();
            let high = libc::pthread_get_stackaddr_np(thread) as usize;
            let advertised = libc::pthread_get_stacksize_np(thread);
            let mut limit = std::mem::MaybeUninit::<libc::rlimit>::uninit();
            if libc::getrlimit(libc::RLIMIT_STACK, limit.as_mut_ptr()) != 0 {
                return None;
            }
            let usable = usize::try_from(limit.assume_init().rlim_cur).ok()?;
            if usable >= advertised {
                return None;
            }
            Some(Self {
                high,
                advertised_low: high.checked_sub(advertised)?,
                usable_low: high.checked_sub(usable)?,
            })
        }
    }

    pub(super) fn should_grow(&self) -> bool {
        self.has_less_than(super::RED_ZONE)
    }

    pub(super) fn has_less_than(&self, size: usize) -> bool {
        // This address is on the current stack. Don't apply the main stack's
        // limit while already on a heap-backed stack segment.
        let local = 0_u8;
        let address = std::ptr::addr_of!(local) as usize;
        (self.advertised_low..self.high).contains(&address)
            && address.saturating_sub(self.usable_low) < size
    }
}
