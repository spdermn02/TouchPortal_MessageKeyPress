//! The serial typing loop: owns the keyboard, queues jobs, and reacts to Stop and Close.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::Instant;

use crate::chunk::{Mods, Piece};
use crate::job::Job;
use crate::log::log;
use crate::timing::next_delay;

/// The keyboard. Errors are human-readable strings for the log.
pub trait Keys {
    fn text(&mut self, s: &str) -> Result<(), String>;
    fn enter(&mut self, mods: Mods) -> Result<(), String>;
}

/// Creates keyboards; called again after a keyboard error so a bad handle is replaced.
pub trait KeysFactory {
    type Keys: Keys;
    fn create(&mut self) -> Result<Self::Keys, String>;
}

/// Messages the typing loop reacts to.
#[derive(Debug)]
pub enum Command {
    Job(Job),
    Stop,
    Close(i32),
}

/// What a received command means for the loop.
enum Flow {
    Continue,
    Stopped,
    Exit(i32),
}

fn apply(cmd: Command, queue: &mut VecDeque<Job>) -> Flow {
    match cmd {
        Command::Job(job) => {
            queue.push_back(job);
            Flow::Continue
        }
        Command::Stop => {
            queue.clear();
            Flow::Stopped
        }
        Command::Close(code) => Flow::Exit(code),
    }
}

/// Emit a typing-state change, never repeating the current value.
fn set_typing(typing: &mut bool, on_typing: &mut dyn FnMut(bool), value: bool) {
    if *typing != value {
        *typing = value;
        on_typing(value);
    }
}

/// Wait between pieces, handling commands as they arrive. `until` is the deadline; `None` means no
/// delay, so only already-queued commands are handled.
fn pause(rx: &Receiver<Command>, queue: &mut VecDeque<Job>, until: Option<Instant>) -> Flow {
    loop {
        let cmd = match until {
            None => match rx.try_recv() {
                Ok(cmd) => cmd,
                Err(TryRecvError::Empty) => return Flow::Continue,
                Err(TryRecvError::Disconnected) => return Flow::Exit(1),
            },
            Some(deadline) => {
                match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(cmd) => cmd,
                    Err(RecvTimeoutError::Timeout) => return Flow::Continue,
                    Err(RecvTimeoutError::Disconnected) => return Flow::Exit(1),
                }
            }
        };
        match apply(cmd, queue) {
            Flow::Continue => {}
            other => return other,
        }
    }
}

/// Run until `Close(code)` (returns `code`) or the channel disconnects (returns 1).
pub fn run_typer<F: KeysFactory>(
    rx: &Receiver<Command>,
    factory: &mut F,
    on_typing: &mut dyn FnMut(bool),
) -> i32 {
    let mut queue: VecDeque<Job> = VecDeque::new();
    let mut keys: Option<F::Keys> = None;
    let mut typing = false;
    let mut rng = rand::rng();

    loop {
        // Handle everything already sent before choosing the next job, so a Stop or Close behind
        // queued jobs takes effect before they type.
        while let Ok(cmd) = rx.try_recv() {
            match apply(cmd, &mut queue) {
                Flow::Continue => {}
                Flow::Stopped => set_typing(&mut typing, on_typing, false),
                Flow::Exit(code) => {
                    set_typing(&mut typing, on_typing, false);
                    return code;
                }
            }
        }

        if queue.is_empty() {
            // Look for already-sent commands before declaring the queue drained, so a burst of
            // jobs doesn't flap the typing state.
            let cmd = match rx.try_recv() {
                Ok(cmd) => cmd,
                Err(TryRecvError::Empty) => {
                    set_typing(&mut typing, on_typing, false);
                    match rx.recv() {
                        Ok(cmd) => cmd,
                        Err(_) => return 1,
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    set_typing(&mut typing, on_typing, false);
                    return 1;
                }
            };
            match apply(cmd, &mut queue) {
                Flow::Continue => {}
                Flow::Stopped => set_typing(&mut typing, on_typing, false),
                Flow::Exit(code) => {
                    set_typing(&mut typing, on_typing, false);
                    return code;
                }
            }
            continue;
        }

        let Some(job) = queue.pop_front() else {
            continue;
        };
        set_typing(&mut typing, on_typing, true);

        if keys.is_none() {
            match factory.create() {
                Ok(k) => keys = Some(k),
                Err(e) => {
                    log("ERROR", &format!("could not open keyboard: {e}"));
                    continue;
                }
            }
        }

        let last = job.pieces.len().saturating_sub(1);
        for (i, piece) in job.pieces.iter().enumerate() {
            let Some(k) = keys.as_mut() else { break };
            let result = match piece {
                Piece::Text(s) => k.text(s),
                Piece::Enter(mods) => k.enter(*mods),
            };
            if let Err(e) = result {
                log("ERROR", &format!("typing failed: {e}"));
                keys = None;
                break;
            }
            if i == last {
                break;
            }
            let until = next_delay(&job.timing, &mut rng).map(|d| Instant::now() + d);
            match pause(rx, &mut queue, until) {
                Flow::Continue => {}
                Flow::Stopped => {
                    set_typing(&mut typing, on_typing, false);
                    break;
                }
                Flow::Exit(code) => {
                    set_typing(&mut typing, on_typing, false);
                    return code;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::chunks;
    use crate::escapes::parse;
    use crate::timing::Timing;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::mpsc::{channel, Sender};
    use std::thread;
    use std::time::Duration;

    type Log = Rc<RefCell<Vec<String>>>;

    struct FakeKeys {
        log: Log,
        calls: usize,
        fail_on: Option<usize>,
        /// Notified at the start of every call (before any delay).
        signal: Sender<()>,
        delay: Duration,
    }

    impl FakeKeys {
        fn step(&mut self, entry: String) -> Result<(), String> {
            self.calls += 1;
            let _ = self.signal.send(());
            thread::sleep(self.delay);
            if self.fail_on == Some(self.calls) {
                return Err("boom".into());
            }
            self.log.borrow_mut().push(entry);
            Ok(())
        }
    }

    impl Keys for FakeKeys {
        fn text(&mut self, s: &str) -> Result<(), String> {
            self.step(format!("T:{s}"))
        }
        fn enter(&mut self, mods: Mods) -> Result<(), String> {
            let mask = u32::from(mods.shift) | u32::from(mods.ctrl) << 1 | u32::from(mods.alt) << 2;
            self.step(format!("E:{mask}"))
        }
    }

    struct FakeFactory {
        log: Log,
        creates: Rc<Cell<usize>>,
        /// 1-based `create` attempts that fail.
        fail_creates: Vec<usize>,
        /// The first keyboard created fails on this 1-based call.
        first_keys_fail_on: Option<usize>,
        signal: Sender<()>,
        delay: Duration,
    }

    impl KeysFactory for FakeFactory {
        type Keys = FakeKeys;
        fn create(&mut self) -> Result<FakeKeys, String> {
            let n = self.creates.get() + 1;
            self.creates.set(n);
            if self.fail_creates.contains(&n) {
                return Err("no keyboard".into());
            }
            Ok(FakeKeys {
                log: self.log.clone(),
                calls: 0,
                fail_on: if n == 1 {
                    self.first_keys_fail_on
                } else {
                    None
                },
                signal: self.signal.clone(),
                delay: self.delay,
            })
        }
    }

    struct Harness {
        log: Log,
        creates: Rc<Cell<usize>>,
        states: Rc<RefCell<Vec<bool>>>,
        factory: FakeFactory,
        /// One message per keyboard call; lets a test thread sync on typing progress.
        calls: Option<Receiver<()>>,
    }

    fn harness(fail_creates: Vec<usize>, first_keys_fail_on: Option<usize>) -> Harness {
        harness_with_delay(fail_creates, first_keys_fail_on, Duration::ZERO)
    }

    fn harness_with_delay(
        fail_creates: Vec<usize>,
        first_keys_fail_on: Option<usize>,
        delay: Duration,
    ) -> Harness {
        let (signal, calls) = channel();
        let log: Log = Rc::default();
        let creates = Rc::new(Cell::new(0));
        let factory = FakeFactory {
            log: log.clone(),
            creates: creates.clone(),
            fail_creates,
            first_keys_fail_on,
            signal,
            delay,
        };
        Harness {
            calls: Some(calls),
            log,
            creates,
            states: Rc::default(),
            factory,
        }
    }

    impl Harness {
        fn run(&mut self, rx: &Receiver<Command>) -> i32 {
            let states = self.states.clone();
            run_typer(rx, &mut self.factory, &mut |b| states.borrow_mut().push(b))
        }
        /// A closure that blocks until the nth keyboard call has started (bounded wait).
        fn waiter(&mut self) -> impl FnMut(usize) + Send + 'static {
            let calls = self.calls.take().expect("waiter taken twice");
            let mut seen = 0;
            move |n| {
                while seen < n {
                    calls
                        .recv_timeout(Duration::from_secs(10))
                        .expect("keyboard call never happened");
                    seen += 1;
                }
            }
        }
        fn log(&self) -> Vec<String> {
            self.log.borrow().clone()
        }
        fn states(&self) -> Vec<bool> {
            self.states.borrow().clone()
        }
    }

    fn job(msg: &str, timing: Timing) -> Command {
        Command::Job(Job {
            pieces: chunks(&parse(msg), &timing),
            timing,
        })
    }

    #[test]
    fn jobs_type_in_order_and_state_toggles_once() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Instant)).unwrap();
        tx.send(job("cd", Timing::Instant)).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(2);
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        assert_eq!(h.log(), ["T:ab", "T:cd"]);
        assert_eq!(h.states(), [true, false]);
    }

    #[test]
    fn stop_during_long_delay_is_prompt_and_types_nothing_more() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Fixed(5000))).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1);
            thread::sleep(Duration::from_millis(50));
            tx.send(Command::Stop).unwrap();
            tx.send(Command::Close(0)).unwrap();
        });
        let start = Instant::now();
        assert_eq!(h.run(&rx), 0);
        assert!(start.elapsed() < Duration::from_millis(1000));
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a"]);
        assert_eq!(h.states(), [true, false]);
    }

    #[test]
    fn job_arriving_mid_delay_is_queued_not_interleaved() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Fixed(100))).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1);
            tx.send(job("c", Timing::Instant)).unwrap();
            wait(3);
            tx.send(Command::Close(0)).unwrap();
        });
        let start = Instant::now();
        assert_eq!(h.run(&rx), 0);
        assert!(start.elapsed() >= Duration::from_millis(100));
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a", "T:b", "T:c"]);
    }

    #[test]
    fn stop_clears_pending_jobs() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Fixed(2000))).unwrap();
        tx.send(job("zz", Timing::Instant)).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1);
            tx.send(Command::Stop).unwrap();
            tx.send(job("q", Timing::Instant)).unwrap();
            wait(2);
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a", "T:q"]);
        assert_eq!(h.states(), [true, false, true, false]);
    }

    #[test]
    fn stop_behind_queued_instant_jobs_clears_them() {
        let (tx, rx) = channel();
        tx.send(job("a", Timing::Instant)).unwrap();
        // The keyboard takes 300 ms per call, so everything below arrives while "a" is typing.
        let mut h = harness_with_delay(vec![], None, Duration::from_millis(300));
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1);
            tx.send(job("b", Timing::Instant)).unwrap();
            tx.send(job("c", Timing::Instant)).unwrap();
            tx.send(Command::Stop).unwrap();
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a"]);
        assert_eq!(h.states(), [true, false]);
    }

    #[test]
    fn stop_when_idle_sends_no_state() {
        let (tx, rx) = channel();
        tx.send(Command::Stop).unwrap();
        tx.send(Command::Close(0)).unwrap();
        let mut h = harness(vec![], None);
        assert_eq!(h.run(&rx), 0);
        assert_eq!(h.states(), Vec::<bool>::new());
        assert_eq!(h.creates.get(), 0);
    }

    #[test]
    fn keyboard_create_failure_drops_job_and_retries_next() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Instant)).unwrap();
        tx.send(job("cd", Timing::Instant)).unwrap();
        let mut h = harness(vec![1], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1); // only "cd" reaches the keyboard
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        assert_eq!(h.log(), ["T:cd"]);
        assert_eq!(h.creates.get(), 2);
        assert_eq!(h.states(), [true, false]);
    }

    #[test]
    fn keys_error_mid_job_abandons_job_and_recreates() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Fixed(0))).unwrap();
        tx.send(job("cd", Timing::Instant)).unwrap();
        let mut h = harness(vec![], Some(1));
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(2); // the failed "a", then "cd"
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        // The failed first call logs nothing and "b" is never attempted.
        assert_eq!(h.log(), ["T:cd"]);
        assert_eq!(h.creates.get(), 2);
        assert_eq!(h.states(), [true, false]);
    }

    #[test]
    fn close_mid_delay_returns_code_immediately() {
        let (tx, rx) = channel();
        tx.send(job("ab", Timing::Fixed(5000))).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(1);
            thread::sleep(Duration::from_millis(50));
            tx.send(Command::Close(7)).unwrap();
        });
        let start = Instant::now();
        assert_eq!(h.run(&rx), 7);
        assert!(start.elapsed() < Duration::from_millis(1000));
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a"]);
    }

    #[test]
    fn disconnected_channel_returns_1() {
        let (tx, rx) = channel();
        drop(tx);
        let mut h = harness(vec![], None);
        assert_eq!(h.run(&rx), 1);
        assert_eq!(h.states(), Vec::<bool>::new());
    }

    #[test]
    fn enter_pieces_reach_keys() {
        let (tx, rx) = channel();
        tx.send(job("a\\s\\nb", Timing::Instant)).unwrap();
        let mut h = harness(vec![], None);
        let mut wait = h.waiter();
        let t = thread::spawn(move || {
            wait(3);
            tx.send(Command::Close(0)).unwrap();
        });
        assert_eq!(h.run(&rx), 0);
        t.join().unwrap();
        assert_eq!(h.log(), ["T:a", "E:1", "T:b"]);
    }
}
