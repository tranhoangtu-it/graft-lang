//! Tiny deterministic parallel map on std threads (no dependencies).
//! Results come back in input order, so diagnostics stay reproducible.

use std::sync::atomic::{AtomicUsize, Ordering};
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
