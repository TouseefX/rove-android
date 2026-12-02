//! Ticketed CPU asset work on the shared texture decode pool. Jobs are
//! requested and collected by their owning session; forgotten or superseded
//! results are discarded when they arrive.

use std::sync::mpsc;

/// Runs CPU work on the existing bounded texture/asset decode pool. Sharing
/// it avoids creating another set of workers competing with the frame thread.
pub fn spawn(job: impl FnOnce() + Send + 'static) {
    crate::texture::spawn_decode(job);
}

/// Results of background jobs keyed by what asked for them, each with the
/// ticket it was started under: a result whose key was forgotten (or
/// started again) since is dropped on arrival.
pub struct Jobs<T> {
    running: std::collections::HashMap<String, u64>,
    next: u64,
    done: std::collections::HashMap<String, T>,
    chan: (mpsc::Sender<(String, u64, T)>, mpsc::Receiver<(String, u64, T)>),
}

impl<T> Default for Jobs<T> {
    fn default() -> Self {
        Jobs { running: Default::default(), next: 0, done: Default::default(), chan: mpsc::channel() }
    }
}

impl<T: Send + 'static> Jobs<T> {
    /// Starts `work` for `key` unless it is running or finished already.
    pub fn start(&mut self, key: &str, work: impl FnOnce() -> T + Send + 'static) {
        if self.running.contains_key(key) || self.done.contains_key(key) {
            return;
        }
        self.next += 1;
        let ticket = self.next;
        self.running.insert(key.to_string(), ticket);
        let tx = self.chan.0.clone();
        let key = key.to_string();
        spawn(move || {
            let _ = tx.send((key, ticket, work()));
        });
    }

    /// Collects finished jobs; true when any arrived.
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        while let Ok((key, ticket, r)) = self.chan.1.try_recv() {
            if self.running.get(&key) == Some(&ticket) {
                self.running.remove(&key);
                self.done.insert(key, r);
                any = true;
            }
        }
        any
    }

    pub fn running(&self, key: &str) -> bool {
        self.running.contains_key(key)
    }

    /// A finished result, taken.
    pub fn take(&mut self, key: &str) -> Option<T> {
        self.done.remove(key)
    }

    /// Puts a taken result back (its upload waits for the next frame).
    pub fn put_back(&mut self, key: String, r: T) {
        self.done.insert(key, r);
    }

    /// Drops `key`'s job and result: a running one's result is ignored.
    pub fn forget(&mut self, key: &str) {
        self.running.remove(key);
        self.done.remove(key);
    }

    /// Keys running or finished and not taken.
    pub fn len(&self) -> usize {
        self.running.len() + self.done.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait<T: Send + 'static>(jobs: &mut Jobs<T>) {
        let t0 = std::time::Instant::now();
        while !jobs.running.is_empty() && t0.elapsed().as_secs() < 10 {
            jobs.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn a_forgotten_job_result_is_dropped() {
        let mut jobs: Jobs<u32> = Jobs::default();
        let (go, gate) = mpsc::channel::<()>();
        jobs.start("a", move || {
            let _ = gate.recv();
            1
        });
        jobs.forget("a");
        jobs.start("a", || 2);
        let _ = go.send(());
        wait(&mut jobs);
        // (the first job's 1 arrives under an old ticket)
        assert_eq!(jobs.take("a"), Some(2));
        assert!(jobs.is_empty());
    }
}
