use std::sync::{Condvar, Mutex, MutexGuard};

struct Inner<T> {
    waiting: Vec<(f64, T)>,
    running: usize,
    limit: usize,
    closed: bool,
}

pub struct Queue<T> {
    inner: Mutex<Inner<T>>,
    changed: Condvar,
}

impl<T> Queue<T> {
    pub fn new(limit: usize) -> Queue<T> {
        Queue {
            inner: Mutex::new(Inner {
                waiting: Vec::new(),
                running: 0,
                limit: limit.max(1),
                closed: false,
            }),
            changed: Condvar::new(),
        }
    }

    fn locked(&self) -> MutexGuard<'_, Inner<T>> {
        self.inner.lock().expect("aucun fil n'a paniqué")
    }

    pub fn push(&self, priority: f64, item: T) {
        self.locked().waiting.push((priority, item));
        self.changed.notify_all();
    }

    fn take(&self) -> Option<T> {
        let mut inner = self
            .changed
            .wait_while(self.locked(), |inner| {
                if inner.waiting.is_empty() {
                    !inner.closed
                } else {
                    inner.running >= inner.limit
                }
            })
            .expect("aucun fil n'a paniqué");
        let longest = inner
            .waiting
            .iter()
            .enumerate()
            .rev()
            .max_by(|first, second| first.1.0.total_cmp(&second.1.0))
            .map(|(place, _)| place)?;
        inner.running += 1;
        Some(inner.waiting.remove(longest).1)
    }

    pub fn work(&self, mut run: impl FnMut(T)) {
        while let Some(item) = self.take() {
            run(item);
            self.locked().running -= 1;
            self.changed.notify_all();
        }
    }

    pub fn widen(&self, limit: usize) {
        self.locked().limit = limit.max(1);
        self.changed.notify_all();
    }

    pub fn drop_waiting(&self) -> usize {
        let dropped = self.locked().waiting.drain(..).count();
        self.changed.notify_all();
        dropped
    }

    pub fn drain(&self) {
        drop(
            self.changed
                .wait_while(self.locked(), |inner| {
                    !inner.waiting.is_empty() || inner.running > 0
                })
                .expect("aucun fil n'a paniqué"),
        );
    }

    pub fn close(&self) {
        self.locked().closed = true;
        self.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_longest_task_goes_first_and_equals_keep_their_order() {
        let queue = Queue::new(1);
        for (priority, name) in [(1.0, "a"), (3.0, "b"), (2.0, "c"), (3.0, "d")] {
            queue.push(priority, name);
        }
        queue.close();
        let mut done = Vec::new();
        queue.work(|name| done.push(name));
        assert_eq!(done, ["b", "d", "c", "a"]);
    }

    #[test]
    fn no_more_than_the_limit_run_at_once_until_it_is_widened() {
        let queue = Queue::new(2);
        let running = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        let task = |_| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(20));
            running.fetch_sub(1, Ordering::SeqCst);
        };
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| queue.work(task));
            }
            for number in 0..8 {
                queue.push(1.0, number);
            }
            queue.drain();
            assert_eq!(most.load(Ordering::SeqCst), 2);
            queue.widen(4);
            for number in 0..8 {
                queue.push(1.0, number);
            }
            queue.drain();
            assert_eq!(most.load(Ordering::SeqCst), 4);
            queue.close();
        });
    }

    #[test]
    fn dropped_tasks_never_run() {
        let queue = Queue::new(1);
        queue.push(1.0, 1);
        queue.drop_waiting();
        queue.close();
        queue.work(|_| panic!("rien ne devait rester"));
        queue.drain();
    }
}
