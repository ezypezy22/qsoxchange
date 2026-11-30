//! Locking that survives a panic elsewhere.
//!
//! A `Mutex` stays "poisoned" if a thread panicked while holding it, and every later
//! `lock().unwrap()` then panics too: one bug in one command would leave the log, the
//! settings or the radio unusable until the app is restarted. These locks take the data
//! as it was left and carry on.

use std::sync::{Mutex, MutexGuard};

pub trait LockExt<T> {
    /// Lock, ignoring poisoning.
    fn guard(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn guard(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_panic_while_locked_doesnt_stop_later_locks() {
        let m = Arc::new(Mutex::new(1));
        let m2 = Arc::clone(&m);
        let _ = std::thread::spawn(move || {
            let _held = m2.lock().unwrap();
            panic!("a bug elsewhere");
        })
        .join();
        assert!(m.lock().is_err(), "the mutex is poisoned");
        *m.guard() += 1;
        assert_eq!(*m.guard(), 2);
    }
}
