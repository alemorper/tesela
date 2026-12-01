// SPDX-License-Identifier: GPL-3.0-only
//! Move verification with bounded retries (W-05, ADR-0002).

use std::time::Duration;

use crate::engine::Notice;
use crate::model::{Rect, WindowId};
use crate::window_system::{FailReason, MoveFailure, WindowSystem};

/// Result of a verified move: windows that never reached their target are `rebellious`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MoveReport {
    pub failures: Vec<MoveFailure>,
    pub rebellious: Vec<WindowId>,
}

impl MoveReport {
    /// Elevated clients (UIPI) refuse moves with access denied: tell the user.
    pub fn notices(&self) -> Vec<Notice> {
        self.failures
            .iter()
            .filter(|f| f.reason == FailReason::AccessDenied)
            .map(|f| Notice::ElevatedClient(f.id))
            .collect()
    }
}

fn close_enough(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() <= 1
        && (a.y - b.y).abs() <= 1
        && (a.w - b.w).abs() <= 1
        && (a.h - b.h).abs() <= 1
}

/// Move, wait `delay`, re-read each rect and retry misses, up to `max_retries` extra attempts.
/// Windows whose move errored (e.g. elevated clients) are reported once and not retried.
pub fn move_and_verify(
    sys: &dyn WindowSystem,
    moves: &[(WindowId, Rect)],
    max_retries: u32,
    delay: Duration,
) -> MoveReport {
    let mut report = MoveReport {
        failures: sys.move_windows(moves),
        rebellious: Vec::new(),
    };
    let mut pending: Vec<(WindowId, Rect)> = moves
        .iter()
        .filter(|(id, _)| !report.failures.iter().any(|f| f.id == *id))
        .copied()
        .collect();
    for attempt in 0..=max_retries {
        std::thread::sleep(delay);
        pending.retain(|(id, want)| {
            sys.window_rect(*id)
                .is_some_and(|got| !close_enough(got, *want))
        });
        if pending.is_empty() || attempt == max_retries {
            break;
        }
        sys.move_windows(&pending);
    }
    report.rebellious = pending.iter().map(|(id, _)| *id).collect();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_system::{MonitorInfo, WindowInfo};
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    /// Fake whose windows honour a move only from the `obey_from`-th attempt on.
    struct Fake {
        rects: RefCell<BTreeMap<WindowId, Rect>>,
        attempts: Cell<u32>,
        obey_from: u32,
        deny: Option<WindowId>,
    }

    impl WindowSystem for Fake {
        fn list_windows(&self) -> Vec<WindowInfo> {
            vec![]
        }
        fn list_monitors(&self) -> Vec<MonitorInfo> {
            vec![]
        }
        fn window_rect(&self, id: WindowId) -> Option<Rect> {
            self.rects.borrow().get(&id).copied()
        }
        fn move_windows(&self, moves: &[(WindowId, Rect)]) -> Vec<MoveFailure> {
            self.attempts.set(self.attempts.get() + 1);
            let mut fails = vec![];
            for (id, r) in moves {
                if Some(*id) == self.deny {
                    fails.push(MoveFailure {
                        id: *id,
                        reason: FailReason::AccessDenied,
                    });
                } else if self.attempts.get() >= self.obey_from {
                    self.rects.borrow_mut().insert(*id, *r);
                }
            }
            fails
        }
    }

    fn fake(obey_from: u32, deny: Option<WindowId>) -> Fake {
        let rects = (1..=2)
            .map(|i| (WindowId(i), Rect::new(0, 0, 10, 10)))
            .collect();
        Fake {
            rects: RefCell::new(rects),
            attempts: Cell::new(0),
            obey_from,
            deny,
        }
    }

    const M: [(WindowId, Rect); 2] = [
        (WindowId(1), Rect::new(5, 5, 100, 100)),
        (WindowId(2), Rect::new(200, 5, 100, 100)),
    ];

    #[test]
    fn obedient_windows_need_no_retry() {
        let f = fake(1, None);
        let r = move_and_verify(&f, &M, 3, Duration::ZERO);
        assert_eq!(r, MoveReport::default());
        assert_eq!(f.attempts.get(), 1);
    }

    #[test]
    fn retries_until_window_obeys() {
        let f = fake(3, None);
        let r = move_and_verify(&f, &M, 3, Duration::ZERO);
        assert!(r.rebellious.is_empty());
        assert_eq!(f.attempts.get(), 3);
    }

    #[test]
    fn gives_up_after_max_retries_and_marks_rebellious() {
        let f = fake(99, None);
        let r = move_and_verify(&f, &M, 3, Duration::ZERO);
        assert_eq!(r.rebellious, [WindowId(1), WindowId(2)]);
        assert_eq!(f.attempts.get(), 4);
    }

    #[test]
    fn denied_window_is_reported_and_not_retried() {
        let f = fake(1, Some(WindowId(2)));
        let r = move_and_verify(&f, &M, 3, Duration::ZERO);
        assert_eq!(r.failures.len(), 1);
        assert_eq!(r.failures[0].reason, FailReason::AccessDenied);
        assert!(r.rebellious.is_empty());
        assert_eq!(r.notices(), [Notice::ElevatedClient(WindowId(2))]);
        assert_eq!(f.attempts.get(), 1);
    }
}
