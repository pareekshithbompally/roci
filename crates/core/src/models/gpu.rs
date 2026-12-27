//! One GPU turn at a time across the app's in-process engines: Metal has no priority between engines.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::{Condvar, Mutex, MutexGuard};

/// Who goes first: lower runs before higher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Live and file speech-to-text: it must keep up with the meeting.
    Realtime = 0,
    /// A chat reply, read-aloud or search query someone is waiting for.
    Interactive = 1,
    /// Indexing embeddings.
    Background = 2,
}

/// Where a model is loaded and runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Gpu,
    Cpu,
}

/// The app is quitting, or in the background on an iPhone, where iOS ends GPU work.
static IS_OFF_LIMITS: AtomicBool = AtomicBool::new(false);

/// Where a model loaded now belongs.
pub fn get_place() -> Place {
    if IS_OFF_LIMITS.load(Ordering::SeqCst) {
        Place::Cpu
    } else {
        Place::Gpu
    }
}

/// Whether a model loaded in `place` may still run there.
pub fn may_run_in(place: Place) -> bool {
    place == Place::Cpu || get_place() == Place::Gpu
}

/// Keeps new work off the GPU, and returns once the work already on it has ended.
pub fn leave_gpu() {
    IS_OFF_LIMITS.store(true, Ordering::SeqCst);
    run_in_turn(Priority::Realtime, || ());
}

/// The app is in front again: models load on the GPU from now on.
pub fn return_to_gpu() {
    IS_OFF_LIMITS.store(false, Ordering::SeqCst);
}

#[derive(Default)]
struct State {
    /// A turn is running.
    busy: bool,
    /// A turn that stepped aside for more urgent work: only work more urgent than it may run until it resumes.
    parked: Option<Priority>,
    /// Per priority, tickets handed out and tickets served: work of one priority runs first come, first served.
    issued: [u64; 3],
    served: [u64; 3],
}

impl State {
    fn is_waiting(&self, priority: usize) -> bool {
        self.issued[priority] > self.served[priority]
    }

    fn is_more_urgent_waiting(&self, priority: Priority) -> bool {
        (0..priority as usize).any(|p| self.is_waiting(p))
    }

    fn may_run(&self, priority: Priority, ticket: u64) -> bool {
        !self.busy
            && ticket == self.served[priority as usize]
            && !self.is_more_urgent_waiting(priority)
            && self.parked.is_none_or(|parked| priority < parked)
    }
}

#[derive(Default)]
struct Queue {
    state: Mutex<State>,
    handed_over: Condvar,
}

static QUEUE: LazyLock<Queue> = LazyLock::new(Queue::default);

impl Queue {
    /// Waits until `priority` may run and it's this caller's turn among its priority, then takes the turn.
    fn take_turn(&self, state: &mut MutexGuard<'_, State>, priority: Priority) {
        let ticket = state.issued[priority as usize];
        state.issued[priority as usize] += 1;
        while !state.may_run(priority, ticket) {
            self.handed_over.wait(state);
        }
        state.served[priority as usize] += 1;
        state.busy = true;
    }

    fn release_turn(&self, mut state: MutexGuard<'_, State>) {
        state.busy = false;
        drop(state);
        self.handed_over.notify_all();
    }
}

/// The running turn; ending it (also by a panic) hands the GPU on.
struct Turn;

impl Drop for Turn {
    fn drop(&mut self) {
        QUEUE.release_turn(QUEUE.state.lock());
    }
}

/// Runs `work` in its turn on the GPU.
pub fn run_in_turn<T>(priority: Priority, work: impl FnOnce() -> T) -> T {
    QUEUE.take_turn(&mut QUEUE.state.lock(), priority);
    let _turn = Turn;
    work()
}

/// Runs `work` in its turn; None when its model's `place` may no longer be used, checked once the turn has come.
pub fn run_in_place<T>(place: Place, priority: Priority, work: impl FnOnce() -> T) -> Option<T> {
    run_in_turn(priority, || may_run_in(place).then(work))
}

/// Runs more urgent `priority` work waiting between pieces of a reply, which then resumes; cheap when nothing waits.
pub fn step_aside(priority: Priority) {
    let mut state = QUEUE.state.lock();
    if !state.is_more_urgent_waiting(priority) {
        return;
    }
    state.parked = Some(priority);
    state.busy = false;
    QUEUE.handed_over.notify_all();
    while state.busy || state.is_more_urgent_waiting(priority) {
        QUEUE.handed_over.wait(&mut state);
    }
    state.parked = None;
    state.busy = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    /// The tests share the one queue, so they run one after another.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn settle() {
        thread::sleep(Duration::from_millis(30));
    }

    #[test]
    fn waiting_work_runs_most_urgent_first() {
        let _serial = SERIAL.lock();
        let order = Arc::new(Mutex::new(Vec::new()));
        let (started, hold) = mpsc::channel::<()>();
        let (release, held) = mpsc::channel::<()>();
        let first = thread::spawn(move || {
            run_in_turn(Priority::Background, || {
                started.send(()).unwrap();
                held.recv().unwrap();
            })
        });
        hold.recv().unwrap();
        let spawn = |priority, label: &'static str| {
            let order = Arc::clone(&order);
            thread::spawn(move || run_in_turn(priority, || order.lock().push(label)))
        };
        let background = spawn(Priority::Background, "background");
        settle();
        let interactive = spawn(Priority::Interactive, "interactive");
        settle();
        let realtime = spawn(Priority::Realtime, "realtime");
        settle();
        release.send(()).unwrap();
        for handle in [first, background, interactive, realtime] {
            handle.join().unwrap();
        }
        assert_eq!(*order.lock(), ["realtime", "interactive", "background"]);
    }

    #[test]
    fn a_long_reply_steps_aside_for_speech_to_text_and_nothing_else() {
        let _serial = SERIAL.lock();
        let order = Arc::new(Mutex::new(Vec::new()));
        let (paused, wait_paused) = mpsc::channel::<()>();
        let (go_on, resume) = mpsc::channel::<()>();
        let reply = {
            let order = Arc::clone(&order);
            thread::spawn(move || {
                run_in_turn(Priority::Interactive, || {
                    order.lock().push("reply starts");
                    paused.send(()).unwrap();
                    resume.recv().unwrap();
                    step_aside(Priority::Interactive);
                    order.lock().push("reply ends");
                })
            })
        };
        wait_paused.recv().unwrap();
        let embed = {
            let order = Arc::clone(&order);
            thread::spawn(move || run_in_turn(Priority::Background, || order.lock().push("embedding")))
        };
        let speech = {
            let order = Arc::clone(&order);
            thread::spawn(move || run_in_turn(Priority::Realtime, || order.lock().push("speech")))
        };
        settle();
        go_on.send(()).unwrap();
        for handle in [reply, embed, speech] {
            handle.join().unwrap();
        }
        assert_eq!(*order.lock(), ["reply starts", "speech", "reply ends", "embedding"]);
    }

    #[test]
    fn leaving_the_gpu_waits_for_its_work_and_keeps_new_work_off_it() {
        let _serial = SERIAL.lock();
        let (started, hold) = mpsc::channel::<()>();
        let (release, held) = mpsc::channel::<()>();
        let running = thread::spawn(move || {
            run_in_place(Place::Gpu, Priority::Background, || {
                started.send(()).unwrap();
                held.recv().unwrap();
            })
        });
        hold.recv().unwrap();
        let leaving = thread::spawn(leave_gpu);
        settle();
        assert!(!leaving.is_finished(), "work is still on the GPU");
        release.send(()).unwrap();
        assert!(running.join().unwrap().is_some());
        leaving.join().unwrap();
        assert_eq!(run_in_place(Place::Gpu, Priority::Realtime, || ()), None);
        assert_eq!(run_in_place(Place::Cpu, Priority::Realtime, || ()), Some(()));
        return_to_gpu();
        assert_eq!(run_in_place(Place::Gpu, Priority::Realtime, || ()), Some(()));
    }

    #[test]
    fn work_of_one_priority_runs_in_the_order_it_asked() {
        let _serial = SERIAL.lock();
        let order = Arc::new(Mutex::new(Vec::new()));
        let (started, hold) = mpsc::channel::<()>();
        let (release, held) = mpsc::channel::<()>();
        let first = thread::spawn(move || {
            run_in_turn(Priority::Realtime, || {
                started.send(()).unwrap();
                held.recv().unwrap();
            })
        });
        hold.recv().unwrap();
        let waiters: Vec<_> = (1..=3)
            .map(|n| {
                let order = Arc::clone(&order);
                let handle = thread::spawn(move || run_in_turn(Priority::Realtime, || order.lock().push(n)));
                settle();
                handle
            })
            .collect();
        release.send(()).unwrap();
        first.join().unwrap();
        for handle in waiters {
            handle.join().unwrap();
        }
        assert_eq!(*order.lock(), [1, 2, 3]);
    }

    #[test]
    fn a_checkpoint_on_the_engines_own_thread_lets_speech_run_and_takes_the_turn_back() {
        let _serial = SERIAL.lock();
        let order = Arc::new(Mutex::new(Vec::new()));
        let (paused, wait_paused) = mpsc::channel::<()>();
        let (go_on, resume) = mpsc::channel::<()>();
        let reply = {
            let order = Arc::clone(&order);
            // The turn is held here while the engine generates on a thread of its own.
            thread::spawn(move || {
                run_in_turn(Priority::Interactive, || {
                    let engine = thread::spawn(move || {
                        order.lock().push("token");
                        paused.send(()).unwrap();
                        resume.recv().unwrap();
                        step_aside(Priority::Interactive);
                        order.lock().push("next token");
                    });
                    engine.join().unwrap();
                })
            })
        };
        wait_paused.recv().unwrap();
        let speech = {
            let order = Arc::clone(&order);
            thread::spawn(move || run_in_turn(Priority::Realtime, || order.lock().push("speech")))
        };
        settle();
        go_on.send(()).unwrap();
        reply.join().unwrap();
        speech.join().unwrap();
        assert_eq!(*order.lock(), ["token", "speech", "next token"]);
        assert!(!QUEUE.state.lock().busy);
    }

    #[test]
    fn stepping_aside_with_nothing_waiting_keeps_the_turn() {
        let _serial = SERIAL.lock();
        let ran = run_in_turn(Priority::Interactive, || {
            step_aside(Priority::Interactive);
            true
        });
        assert!(ran);
        assert!(!QUEUE.state.lock().busy);
    }
}
