//! Deterministic work counting for scaling tests (FR-018b, Principle VI). Hot loops whose cost
//! must stay linear in the corpus call [`step`] once per item they touch (a section visited, a
//! candidate examined, an entry probed; [`lookup`] for an ordered lookup); unit tests read the
//! thread-local total with [`take`] and compare sizes. Only the calling thread is counted, which
//! covers graph construction and validation (parsing alone runs in parallel). Outside tests
//! [`step`] compiles to nothing.

#[cfg(test)]
thread_local! {
    static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Record `n` units of work.
#[inline(always)]
pub(crate) fn step(n: usize) {
    #[cfg(test)]
    STEPS.with(|s| s.set(s.get() + n as u64));
    #[cfg(not(test))]
    let _ = n;
}

/// Record one ordered lookup in a collection of `len` items: about log₂(len) comparisons.
#[inline(always)]
pub(crate) fn lookup(len: usize) {
    step((usize::BITS - len.leading_zeros()) as usize);
}

/// The work recorded on this thread since the last call, and reset.
#[cfg(test)]
pub(crate) fn take() -> u64 {
    STEPS.with(|s| s.replace(0))
}
