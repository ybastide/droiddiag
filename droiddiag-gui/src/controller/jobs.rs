use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct JobCoordinator(Arc<Mutex<Coordination>>);

#[derive(Default)]
struct Coordination {
    next: u64,
    active: Option<Active>,
}

struct Active {
    id: u64,
    quiet: bool,
    finished: bool,
    abandoned: bool,
}

struct Job<T> {
    id: u64,
    quiet: bool,
    label: String,
    started: Instant,
    rx: Receiver<T>,
}

pub struct Jobs<T> {
    job: Option<Job<T>>,
    coordinator: JobCoordinator,
    terminal: Option<T>,
}

pub enum JobPoll<T> {
    Idle,
    Pending,
    Message(T),
    Disconnected,
}

impl<T> Default for Jobs<T> {
    fn default() -> Self {
        Self::with_coordinator(JobCoordinator::default())
    }
}

impl<T> Jobs<T> {
    pub fn with_coordinator(coordinator: JobCoordinator) -> Self {
        Self {
            job: None,
            coordinator,
            terminal: None,
        }
    }

    fn current(&self) -> bool {
        self.job.as_ref().is_some_and(|job| {
            self.coordinator
                .0
                .lock()
                .unwrap()
                .active
                .as_ref()
                .is_some_and(|active| active.id == job.id)
        })
    }

    fn finished(&self) -> bool {
        self.job.as_ref().is_some_and(|job| {
            self.coordinator
                .0
                .lock()
                .unwrap()
                .active
                .as_ref()
                .is_some_and(|active| active.id == job.id && active.finished)
        })
    }
}

impl<T> Drop for Jobs<T> {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            let mut coordinator = self.coordinator.0.lock().unwrap();
            if let Some(active) = &mut coordinator.active
                && active.id == job.id
            {
                if active.finished {
                    coordinator.active = None;
                } else {
                    active.abandoned = true;
                }
            }
        }
    }
}

impl<T: Send + 'static> Jobs<T> {
    pub fn start(
        &mut self,
        quiet: bool,
        label: &str,
        work: impl FnOnce(Sender<T>) + Send + 'static,
    ) -> bool {
        let id = {
            let mut coordinator = self.coordinator.0.lock().unwrap();
            if coordinator
                .active
                .as_ref()
                .is_some_and(|active| !active.quiet)
            {
                return false;
            }
            coordinator.next = coordinator
                .next
                .checked_add(1)
                .expect("job identifier exhausted");
            let id = coordinator.next;
            coordinator.active = Some(Active {
                id,
                quiet,
                finished: false,
                abandoned: false,
            });
            id
        };
        let (tx, rx) = channel();
        let coordinator = self.coordinator.clone();
        std::thread::spawn(move || {
            struct Completion(JobCoordinator, u64);
            impl Drop for Completion {
                fn drop(&mut self) {
                    let mut coordinator = self.0.0.lock().unwrap();
                    if let Some(active) = &mut coordinator.active
                        && active.id == self.1
                    {
                        if active.abandoned {
                            coordinator.active = None;
                        } else {
                            active.finished = true;
                        }
                    }
                }
            }
            let _completion = Completion(coordinator, id);
            work(tx);
        });
        self.job = Some(Job {
            id,
            quiet,
            label: label.into(),
            started: Instant::now(),
            rx,
        });
        self.terminal = None;
        true
    }

    pub fn busy(&self) -> bool {
        self.coordinator
            .0
            .lock()
            .unwrap()
            .active
            .as_ref()
            .is_some_and(|active| !active.quiet)
    }

    pub fn poll(&self) -> Option<Result<T, TryRecvError>> {
        self.job
            .as_ref()
            .filter(|_| self.current())
            .map(|job| job.rx.try_recv())
    }

    pub fn poll_event(&mut self) -> JobPoll<T> {
        match self.poll() {
            None => JobPoll::Idle,
            Some(Ok(message)) => JobPoll::Message(message),
            Some(Err(TryRecvError::Empty)) => JobPoll::Pending,
            Some(Err(TryRecvError::Disconnected)) => {
                if self.finished() {
                    self.finish();
                    JobPoll::Disconnected
                } else {
                    JobPoll::Pending
                }
            }
        }
    }

    pub fn poll_classified(&mut self, terminal: impl FnOnce(&T) -> bool) -> JobPoll<T> {
        if self.terminal.is_some() {
            if self.finished() {
                let message = self.terminal.take().unwrap();
                self.finish();
                return JobPoll::Message(message);
            }
            if !self.current() {
                self.terminal = None;
                self.job = None;
                return JobPoll::Idle;
            }
            return JobPoll::Pending;
        }
        match self.poll_event() {
            JobPoll::Message(message) => {
                if terminal(&message) {
                    self.terminal = Some(message);
                    JobPoll::Pending
                } else {
                    JobPoll::Message(message)
                }
            }
            other => other,
        }
    }

    pub fn finish(&mut self) {
        if let Some(job) = &self.job {
            let mut coordinator = self.coordinator.0.lock().unwrap();
            if coordinator
                .active
                .as_ref()
                .is_some_and(|active| active.id == job.id)
            {
                coordinator.active = None;
            }
        }
        self.job = None;
        self.terminal = None;
    }

    pub fn retire_quiet(&mut self) -> bool {
        let mut coordinator = self.coordinator.0.lock().unwrap();
        let quiet = coordinator
            .active
            .as_ref()
            .is_some_and(|active| active.quiet);
        if quiet {
            coordinator.active = None;
            if self.job.as_ref().is_some_and(|job| job.quiet) {
                self.job = None;
            }
            true
        } else {
            false
        }
    }

    pub fn prepare_device_change(&mut self) -> bool {
        if self.busy() {
            return false;
        }
        self.retire_quiet();
        true
    }

    pub fn set_label(&mut self, label: String) {
        if let Some(job) = &mut self.job {
            job.label = label;
        }
    }

    pub fn visible_label(&self, delay: Duration) -> Option<&str> {
        self.job
            .as_ref()
            .filter(|job| self.current() && !job.quiet && job.started.elapsed() > delay)
            .map(|job| job.label.as_str())
    }
}
