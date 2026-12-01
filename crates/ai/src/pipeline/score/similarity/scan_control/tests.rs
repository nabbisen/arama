use super::*;

#[test]
fn starts_at_zero_and_zero_and_not_cancelled() {
    let control = ScanControl::new();
    assert_eq!(control.snapshot(), (0, 0));
    assert!(!control.is_cancelled());
}

#[test]
fn advance_and_set_total_are_independent_and_observable() {
    let control = ScanControl::new();
    control.set_total(42);
    control.advance();
    control.advance();
    assert_eq!(control.snapshot(), (2, 42));
}

#[test]
fn cancel_is_observable_and_does_not_touch_progress() {
    let control = ScanControl::new();
    control.set_total(10);
    control.advance();
    control.cancel();
    assert!(control.is_cancelled());
    assert_eq!(control.snapshot(), (1, 10));
}

/// T090's own hook, tested in isolation from `find_similar_pairs`' real
/// parallel scan: `advance()` must not cancel before `cancel_after` is
/// reached, and must cancel exactly on the call that reaches it - not one
/// call late or early.
#[test]
fn new_cancelling_after_fires_on_the_exact_call_that_reaches_it() {
    let control = ScanControl::new_cancelling_after(2);

    control.advance();
    assert!(
        !control.is_cancelled(),
        "must not cancel before the 2nd call"
    );

    control.advance();
    assert!(
        control.is_cancelled(),
        "must cancel on the call that makes compared reach 2"
    );
    assert_eq!(control.snapshot().0, 2);
}

#[test]
fn a_plain_new_control_never_self_cancels() {
    let control = ScanControl::new();
    for _ in 0..50 {
        control.advance();
    }
    assert!(
        !control.is_cancelled(),
        "ScanControl::new() must disable the test-only self-cancel hook (usize::MAX)"
    );
}
