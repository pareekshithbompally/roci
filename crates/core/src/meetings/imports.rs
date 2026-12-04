//! The import queue (Settings › General › Imports): imported meetings run their pipeline at most `jobProcessing`'s
//! imports at once; the rest wait their turn in the order they came. The limit follows the setting as it changes.

use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::oneshot;

use crate::events::Event;
use crate::settings::general::read_general;
use crate::settings::{SettingKey, read_settings};
use crate::store::Store;

#[derive(Debug)]
struct QueueState {
    limit: u32,
    running: u32,
    waiting: VecDeque<oneshot::Sender<()>>,
}

impl QueueState {
    /// Lets waiting imports start while there is room.
    fn start_waiting(&mut self) {
        while self.running < self.limit {
            let Some(next) = self.waiting.pop_front() else { return };
            // A waiter that gave up has dropped its receiver: its turn goes to the next.
            if next.send(()).is_ok() {
                self.running += 1;
            }
        }
    }
}

/// Imports running and waiting. Cheap to clone; every clone is the same queue.
#[derive(Debug, Clone)]
pub struct ImportQueue {
    state: Arc<Mutex<QueueState>>,
}

/// An import's turn: while held, it counts against the limit; dropping it lets the next one start.
#[derive(Debug)]
pub struct ImportSlot {
    queue: ImportQueue,
}

impl Drop for ImportSlot {
    fn drop(&mut self) {
        let mut state = self.queue.state.lock();
        state.running = state.running.saturating_sub(1);
        state.start_waiting();
    }
}

impl ImportQueue {
    /// A queue running `limit` imports at once (at least one).
    pub fn new(limit: u32) -> ImportQueue {
        ImportQueue {
            state: Arc::new(Mutex::new(QueueState {
                limit: limit.max(1),
                running: 0,
                waiting: VecDeque::new(),
            })),
        }
    }

    /// Waits for the import's turn.
    pub async fn acquire_slot(&self) -> ImportSlot {
        let turn = {
            let mut state = self.state.lock();
            if state.running < state.limit && state.waiting.is_empty() {
                state.running += 1;
                None
            } else {
                let (sender, receiver) = oneshot::channel();
                state.waiting.push_back(sender);
                Some(receiver)
            }
        };
        if let Some(turn) = turn {
            // The sender is only dropped unsent when the queue is: then the import runs anyway.
            let _ = turn.await;
        }
        ImportSlot { queue: self.clone() }
    }

    /// Imports at once from now on; a raised limit starts waiting ones now, a lowered one lets running ones finish.
    pub fn set_limit(&self, limit: u32) {
        let mut state = self.state.lock();
        state.limit = limit.max(1);
        state.start_waiting();
    }

    pub fn get_limit(&self) -> u32 {
        self.state.lock().limit
    }

    /// Imports running now.
    pub fn count_running(&self) -> u32 {
        self.state.lock().running
    }

    /// Applies Settings › General's imports at once now, and after each change to it (or missed events).
    pub fn follow_settings(&self, store: &Store) {
        let mut events = store.events().subscribe_events();
        let store = store.clone();
        let queue = self.clone();
        tokio::spawn(async move {
            queue.apply_settings(&store).await;
            loop {
                let reapply = match events.recv().await {
                    Ok(Event::SettingChanged {
                        key: SettingKey::JobProcessing,
                    }) => true,
                    Ok(_) => false,
                    Err(RecvError::Lagged(_)) => true,
                    Err(RecvError::Closed) => return,
                };
                if reapply {
                    queue.apply_settings(&store).await;
                }
            }
        });
    }

    async fn apply_settings(&self, store: &Store) {
        match read_settings(store).await {
            Ok(settings) => self.set_limit(read_general(&settings).imports_at_once()),
            Err(error) => tracing::warn!("imports at once not read: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    async fn settle() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    #[tokio::test]
    async fn runs_at_most_the_limit_and_starts_the_next_as_one_finishes() {
        let queue = ImportQueue::new(2);
        let first = queue.acquire_slot().await;
        let _second = queue.acquire_slot().await;
        let waiting = tokio::spawn({
            let queue = queue.clone();
            async move { queue.acquire_slot().await }
        });
        settle().await;
        assert!(!waiting.is_finished());
        assert_eq!(queue.count_running(), 2);
        drop(first);
        let _third = waiting.await.unwrap();
        assert_eq!(queue.count_running(), 2);
    }

    #[tokio::test]
    async fn a_raised_limit_starts_waiting_imports() {
        let queue = ImportQueue::new(1);
        let _first = queue.acquire_slot().await;
        let waiting = tokio::spawn({
            let queue = queue.clone();
            async move { queue.acquire_slot().await }
        });
        settle().await;
        assert!(!waiting.is_finished());
        queue.set_limit(3);
        let _second = waiting.await.unwrap();
        assert_eq!(queue.count_running(), 2);
    }
}
