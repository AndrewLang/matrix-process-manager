//! Glue between ViewModels and the UI thread: pointer-compared snapshots and
//! background work.

use gaf::UiTasks;
use std::{
    future::{self, Future},
    ops::Deref,
    rc::Rc,
    sync::{Arc, Mutex},
    task::{Poll, Waker},
    thread,
};

/// A value held in a signal that counts as changed whenever it is replaced, so
/// models need no deep comparison.
#[derive(Debug, Default)]
pub struct Shared<T>(pub Rc<T>);

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Shared(Rc::new(value))
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// Queues `future` on the UI thread.
pub fn spawn(future: impl Future<Output = ()> + 'static) {
    UiTasks::current()
        .expect("the UI task queue exists once view models are created")
        .spawn(future);
}

struct Slot<T> {
    result: Option<T>,
    waker: Option<Waker>,
}

/// Runs blocking `work` on a worker thread.
pub fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = T> {
    let slot = Arc::new(Mutex::new(Slot {
        result: None,
        waker: None,
    }));
    let worker = slot.clone();
    let mut work = Some(work);
    future::poll_fn(move |context| {
        let mut state = slot.lock().expect("worker slot");
        if let Some(result) = state.result.take() {
            return Poll::Ready(result);
        }
        state.waker = Some(context.waker().clone());
        drop(state);
        if let Some(work) = work.take() {
            let worker = worker.clone();
            thread::spawn(move || {
                let result = work();
                let waker = {
                    let mut state = worker.lock().expect("worker slot");
                    state.result = Some(result);
                    state.waker.take()
                };
                if let Some(waker) = waker {
                    waker.wake();
                }
            });
        }
        Poll::Pending
    })
}
