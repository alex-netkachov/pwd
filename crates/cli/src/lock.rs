//! Locking the app after a period without input.

use std::time::{Duration, Instant};

pub struct IdleLock {
    timeout: Duration,
    locked: bool,
    last_input: Instant,
}

impl IdleLock {
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            locked: false,
            last_input: Instant::now(),
        }
    }

    pub fn touch(&mut self) {
        self.last_input = Instant::now();
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn lock(&mut self) {
        self.locked = true;
    }

    pub fn unlock(&mut self) {
        self.locked = false;
        self.touch();
    }

    /// Locks when idle for too long; returns true when this call locked.
    pub fn poll(&mut self) -> bool {
        if self.locked || self.last_input.elapsed() < self.timeout {
            return false;
        }
        self.locked = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn locks_when_idle() {
        let mut lock = IdleLock::new(Duration::from_millis(20));
        assert!(!lock.poll());
        thread::sleep(Duration::from_millis(30));
        assert!(lock.poll());
        assert!(!lock.poll(), "already locked");
        lock.unlock();
        assert!(!lock.is_locked());
        assert!(!lock.poll(), "unlocking counts as input");
    }
}
