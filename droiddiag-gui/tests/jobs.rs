use droiddiag_gui::controller::jobs::{JobCoordinator, Jobs, JobPoll};
use std::sync::mpsc::{channel, TryRecvError};

#[test]
fn disconnected_sender_does_not_release_a_running_worker() {
    let coordinator = JobCoordinator::default();
    let mut first = Jobs::<()>::with_coordinator(coordinator.clone());
    let mut second = Jobs::<()>::with_coordinator(coordinator);
    let (release, wait) = channel();
    let (dropped, observed) = channel();
    assert!(first.start(false, "work", move |tx| {
        drop(tx);
        dropped.send(()).unwrap();
        wait.recv().unwrap();
    }));
    observed.recv().unwrap();
    assert!(matches!(first.poll_event(), JobPoll::Pending));
    assert!(!second.start(false, "conflict", |_| {}));
    release.send(()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match first.poll_event() {
            JobPoll::Pending if std::time::Instant::now() < deadline => std::thread::yield_now(),
            JobPoll::Disconnected => break,
            _ => panic!("worker did not finish"),
        }
    }
    assert!(!second.busy());
}

#[test]
fn terminal_message_does_not_release_a_running_worker() {
    let coordinator = JobCoordinator::default();
    let mut first = Jobs::<bool>::with_coordinator(coordinator.clone());
    let mut second = Jobs::<bool>::with_coordinator(coordinator);
    let (release, wait) = channel();
    let (sent, received) = channel();
    assert!(first.start(false, "work", move |tx| {
        tx.send(true).unwrap();
        sent.send(()).unwrap();
        let _ = wait.recv();
    }));
    received.recv().unwrap();
    assert!(matches!(first.poll_classified(|terminal| *terminal), JobPoll::Pending));
    assert!(!second.start(false, "conflict", |_| {}));
    release.send(()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match first.poll_classified(|terminal| *terminal) {
            JobPoll::Pending if std::time::Instant::now() < deadline => std::thread::yield_now(),
            JobPoll::Message(true) => break,
            _ => panic!("worker did not finish"),
        }
    }
    assert!(!second.busy());
}

#[test]
fn dropping_a_slot_keeps_its_running_worker_exclusive() {
    let coordinator = JobCoordinator::default();
    let mut first = Jobs::<()>::with_coordinator(coordinator.clone());
    let mut second = Jobs::<()>::with_coordinator(coordinator);
    let (release, wait) = channel();
    assert!(first.start(false, "work", move |_| { wait.recv().unwrap(); }));
    drop(first);
    assert!(!second.start(false, "conflict", |_| {}));
    release.send(()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while second.busy() && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(!second.busy());
}

#[test]
fn shared_coordinator_excludes_other_worker_slots_and_retires_stale_discovery() {
    let coordinator = JobCoordinator::default();
    let mut discovery = Jobs::<u8>::with_coordinator(coordinator.clone());
    let mut operations = Jobs::<u8>::with_coordinator(coordinator);
    let (release, wait) = channel();
    assert!(discovery.start(true, "discovery", move |tx| {
        wait.recv().unwrap();
        let _ = tx.send(1);
    }));
    assert!(operations.start(false, "operation", |tx| { let _ = tx.send(2); }));
    release.send(()).unwrap();
    assert!(matches!(discovery.poll_event(), JobPoll::Idle));
    assert!(discovery.busy());
    assert!(!discovery.start(false, "conflict", |_| {}));
    loop {
        match operations.poll_classified(|_| true) {
            JobPoll::Pending => std::thread::yield_now(),
            JobPoll::Message(2) => break,
            _ => panic!("unexpected worker state"),
        }
    }
    assert!(!discovery.busy());
}

#[test]
fn progress_keeps_the_worker_busy_until_its_terminal_event() {
    let mut jobs = Jobs::default();
    let (release, wait) = channel();
    assert!(jobs.start(false, "work", move |tx| {
        tx.send(false).unwrap();
        wait.recv().unwrap();
        tx.send(true).unwrap();
    }));
    loop {
        match jobs.poll_classified(|terminal| *terminal) {
            JobPoll::Pending => std::thread::yield_now(),
            JobPoll::Message(false) => break,
            _ => panic!("unexpected worker state"),
        }
    }
    assert!(jobs.busy());
    assert!(!jobs.start(false, "conflict", |_| {}));
    release.send(()).unwrap();
    loop {
        match jobs.poll_classified(|terminal| *terminal) {
            JobPoll::Pending => std::thread::yield_now(),
            JobPoll::Message(true) => break,
            _ => panic!("unexpected worker state"),
        }
    }
    assert!(!jobs.busy());
}

#[test]
fn nonblocking_poll_retires_disconnected_worker() {
    let mut jobs = Jobs::<()>::default();
    assert!(matches!(jobs.poll_event(), JobPoll::Idle));
    assert!(jobs.start(false, "work", |_| {}));
    loop {
        match jobs.poll_event() {
            JobPoll::Pending => std::thread::yield_now(),
            JobPoll::Disconnected => break,
            _ => panic!("unexpected worker state"),
        }
    }
    assert!(!jobs.busy());
    assert!(matches!(jobs.poll_event(), JobPoll::Idle));
}

#[test]
fn active_work_cannot_be_replaced() {
    let mut jobs = Jobs::default();
    let (release, wait) = channel();
    assert!(jobs.start(false, "first", move |tx| {
        wait.recv().unwrap();
        tx.send(1).unwrap();
    }));
    assert!(!jobs.start(false, "second", |tx| { let _ = tx.send(2); }));
    assert!(!jobs.start(true, "discovery", |tx| { let _ = tx.send(3); }));
    release.send(()).unwrap();
    loop {
        match jobs.poll() {
            Some(Ok(value)) => { assert_eq!(value, 1); break; }
            Some(Err(TryRecvError::Empty)) => std::thread::yield_now(),
            other => panic!("unexpected worker state: {other:?}"),
        }
    }
}

#[test]
fn quiet_work_can_be_superseded_without_delivering_stale_messages() {
    let mut jobs = Jobs::default();
    let (release, wait) = channel();
    assert!(jobs.start(true, "discovery", move |tx| {
        wait.recv().unwrap();
        let _ = tx.send(1);
    }));
    assert!(jobs.start(false, "read", |tx| { let _ = tx.send(2); }));
    release.send(()).unwrap();
    loop {
        match jobs.poll() {
            Some(Ok(value)) => { assert_eq!(value, 2); break; }
            Some(Err(TryRecvError::Empty)) => std::thread::yield_now(),
            other => panic!("unexpected worker state: {other:?}"),
        }
    }
}

#[test]
fn disconnected_worker_is_reported() {
    let mut jobs = Jobs::<()>::default();
    assert!(jobs.start(false, "work", |_| {}));
    loop {
        match jobs.poll() {
            Some(Err(TryRecvError::Disconnected)) => break,
            Some(Err(TryRecvError::Empty)) => std::thread::yield_now(),
            other => panic!("unexpected worker state: {other:?}"),
        }
    }
}

#[test]
fn retiring_quiet_work_leaves_active_work_intact() {
    let mut jobs = Jobs::<()>::default();
    let (release, wait) = channel();
    assert!(jobs.start(true, "discovery", move |_| { let _ = wait.recv(); }));
    assert!(jobs.retire_quiet());
    assert!(jobs.poll().is_none());
    release.send(()).unwrap();

    let (release, wait) = channel();
    assert!(jobs.start(false, "read", move |_| { let _ = wait.recv(); }));
    assert!(!jobs.retire_quiet());
    assert!(jobs.busy());
    release.send(()).unwrap();
}

#[test]
fn device_switch_retires_discovery_but_rejects_active_work() {
    let mut jobs = Jobs::<()>::default();
    assert!(jobs.prepare_device_change());
    let (release, wait) = channel();
    assert!(jobs.start(true, "discovery", move |_| { let _ = wait.recv(); }));
    assert!(jobs.prepare_device_change());
    assert!(jobs.poll().is_none());
    release.send(()).unwrap();

    let (release, wait) = channel();
    assert!(jobs.start(false, "read", move |_| { let _ = wait.recv(); }));
    assert!(!jobs.prepare_device_change());
    assert!(jobs.busy());
    release.send(()).unwrap();
}