use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Shared cancellation and progress state for an O(N^2) similarity scan
/// (RFC 047 S3.3; review 161 #2 and #3 of the first delivery).
///
/// Review 161 #2: `Task::abortable()` around a `tokio::task::spawn_blocking`
/// call has no effect on the blocking closure itself -
/// `tokio-1.54.1/src/task/blocking.rs:106-110` documents this explicitly.
/// So the only way to actually stop the O(N^2) work once it has started is
/// a flag the work itself checks, the same principle `run_thumbnail_phase`
/// already applies for the reason spawned work keeps running regardless of
/// whether the `Task` around it is still polled.
///
/// Review 161 #3: RFC 047 S6 ("reports progress") asks for more than S3.3's
/// own, weaker "reports that it is running" - a determinate count, not a
/// static label. `compared`/`total` are the same mechanism as the flag,
/// not a separate one: one instance per scan, checked and advanced from
/// inside the scoring loop that is being cancelled.
///
/// One instance covers a whole scan even when it spans more than one
/// call (images, then videos): `total` is set once, before scoring
/// starts; `compared` advances by one per outer row actually scored,
/// across however many calls contribute to it.
#[derive(Debug)]
pub struct ScanControl {
    cancelled: AtomicBool,
    compared: AtomicUsize,
    total: AtomicUsize,
    /// T090: a deterministic, test-only self-cancel trigger - `usize::MAX`
    /// (the default, via `new()`) means "never". Checked and acted on from
    /// inside `advance()` itself, on whichever row's call makes `compared`
    /// reach it, so a test needs no second thread racing the scan to
    /// observe progress before cancelling (review 161 #5's original fix for
    /// *that* race; this field removes the need for the race at all). Built
    /// only under `#[cfg(test)]`, so production's `ScanControl` carries no
    /// field or branch this doesn't already have.
    #[cfg(test)]
    cancel_after: AtomicUsize,
}

impl Default for ScanControl {
    fn default() -> Self {
        Self::new()
    }
}

impl ScanControl {
    pub fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            compared: AtomicUsize::new(0),
            total: AtomicUsize::new(0),
            #[cfg(test)]
            cancel_after: AtomicUsize::new(usize::MAX),
        }
    }

    /// Test-only: self-cancels on the call to `advance()` that makes
    /// `compared` reach `at`, deterministically - no second thread, no
    /// timing. `at` must be at least 1: `advance()` is only ever called
    /// after a row's own comparisons already ran, so cancelling "after 0"
    /// has no row to attach to.
    #[cfg(test)]
    pub fn new_cancelling_after(at: usize) -> Self {
        assert!(at >= 1, "cancel_after must be at least 1");
        let control = Self::new();
        control.cancel_after.store(at, Ordering::Relaxed);
        control
    }

    /// Set once, before scoring starts: the number of outer rows the
    /// whole scan will visit across every media type together.
    pub fn set_total(&self, total: usize) {
        self.total.store(total, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Call once per outer row actually scored - not once per row
    /// skipped after cancellation, so `compared` never overstates how
    /// much real comparison work happened.
    #[cfg(not(test))]
    pub fn advance(&self) {
        self.compared.fetch_add(1, Ordering::Relaxed);
    }

    /// Test build: the same increment, plus the deterministic self-cancel
    /// check above.
    #[cfg(test)]
    pub fn advance(&self) {
        let now_compared = self.compared.fetch_add(1, Ordering::Relaxed) + 1;
        if now_compared >= self.cancel_after.load(Ordering::Relaxed) {
            self.cancel();
        }
    }

    /// `(compared, total)` as of now. A snapshot, not a stream - read it
    /// as often as is useful (a subscription tick, a test), never
    /// pushed.
    pub fn snapshot(&self) -> (usize, usize) {
        (
            self.compared.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests;
