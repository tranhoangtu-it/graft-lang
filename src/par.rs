//! Tiny deterministic parallel map on std threads (no dependencies).
//! Results come back in input order, so diagnostics stay reproducible.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

const WORKER_STACK_BYTES: usize = 64 << 20;

/// Maps `f` over `items` on up to one thread per core. Workers pull the next
/// index from a shared counter, so uneven items balance themselves.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let workers = thread::available_parallelism()
        .map_or(1, |p| p.get())
        .min(n);
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, R)> = thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .filter_map(|_| {
                thread::Builder::new()
                    .stack_size(WORKER_STACK_BYTES)
                    .spawn_scoped(s, || {
                        let mut local = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            if i >= n {
                                break local;
                            }
                            local.push((i, f(&items[i])));
                        }
                    })
                    .ok()
            })
            .collect();
        if handles.is_empty() {
            // Could not start any worker: do the work here rather than drop it.
            return items.iter().enumerate().map(|(i, x)| (i, f(x))).collect();
        }
        handles
            .into_iter()
            .flat_map(|h| {
                h.join()
                    .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
            })
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// What is still to be done by [`par_spread`], and what is done.
struct Work<R> {
    pending: Vec<u32>,
    seen: HashSet<u32>,
    /// How many are being worked on.
    busy: usize,
    done: Vec<(u32, R)>,
}

/// Runs `f` for each number in `first` and for those it answers with, each only once. The
/// results come back in the order of the numbers.
pub fn par_spread<R: Send>(first: &[u32], f: impl Fn(u32) -> (R, Vec<u32>) + Sync) -> Vec<R> {
    let mut seen = HashSet::new();
    let work = Mutex::new(Work {
        pending: first.iter().copied().filter(|n| seen.insert(*n)).collect(),
        seen,
        busy: 0,
        done: Vec::new(),
    });
    let changed = Condvar::new();
    fn lock<R>(work: &Mutex<Work<R>>) -> MutexGuard<'_, Work<R>> {
        work.lock().unwrap_or_else(PoisonError::into_inner)
    }
    let run = || {
        let mut w = lock(&work);
        loop {
            if let Some(n) = w.pending.pop() {
                w.busy += 1;
                drop(w);
                let (made, more) = f(n);
                w = lock(&work);
                w.busy -= 1;
                w.done.push((n, made));
                for n in more {
                    if w.seen.insert(n) {
                        w.pending.push(n);
                    }
                }
                if w.busy == 0 || w.pending.len() > 1 {
                    changed.notify_all();
                }
            } else if w.busy == 0 {
                return;
            } else {
                w = changed.wait(w).unwrap_or_else(PoisonError::into_inner);
            }
        }
    };
    let workers = thread::available_parallelism().map_or(1, |p| p.get());
    thread::scope(|s| {
        for _ in 1..workers {
            // This thread does the work alone if no other one can be started.
            let _ = thread::Builder::new()
                .stack_size(WORKER_STACK_BYTES)
                .spawn_scoped(s, run);
        }
        run();
    });
    let mut done = work
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .done;
    done.sort_unstable_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, r)| r).collect()
}
