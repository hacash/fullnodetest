#[cfg(test)]
mod tests {
    use super::*;
    fn runtime() -> Runtime {
        runtime_async::runtime()
    }

    #[test]
    fn service_gate_observes_host_shutdown() {
        let host = Shutdown::new();
        let gate: WorkGate = host.handle().into();
        let hold = gate.try_hold().expect("accept work while running");
        host.handle().request_stop();
        assert!(gate.is_stopping());
        assert!(gate.try_hold().is_none());
        drop(hold);
        host.handle().wait_for_work();
    }

    #[test]
    fn drains_work_and_preserves_first_background_failure_after_request() {
        let runtime = runtime();
        let shutdown = Shutdown::new();
        let handle = shutdown.handle();
        let worker = handle.clone();
        let hold = worker.try_hold().unwrap();
        let task = runtime.spawn(async move {
            worker.cancelled().await;
            worker.report_failure("worker", errc("first", "first error"));
            worker.report_failure("worker", errc("second", "second error"));
            drop(hold);
        });
        assert!(!handle.wait_timeout(Duration::ZERO));
        handle.request_stop();
        shutdown.wait();
        assert!(handle.try_hold().is_none());
        let error = shutdown.finish(&runtime).unwrap_err();
        assert!(error.is("first"));
        runtime.block_on(task).unwrap();
    }

    #[test]
    fn signal_task_panic_wakes_shutdown() {
        let runtime = runtime();
        let mut shutdown = Shutdown::new();
        shutdown
            .start_signal_listener(&runtime, async { panic!("signal task panic") })
            .unwrap();
        assert!(shutdown.handle().wait_timeout(Duration::from_secs(2)));
        let error = shutdown.finish(&runtime).unwrap_err();
        assert!(error.is("app_signal"));
        assert_eq!(
            error.msg,
            "signal listener failed: signal task terminated unexpectedly"
        );
    }

    #[test]
    fn signal_task_cancelled_before_first_poll_wakes_shutdown() {
        let runtime = runtime();
        // Keep the single worker busy long enough to abort the queued listener
        // before its future can be polled.
        let (started, busy) = std::sync::mpsc::channel();
        let (release, blocked) = std::sync::mpsc::channel();
        let worker = runtime.spawn(async move {
            started.send(()).unwrap();
            blocked.recv().unwrap();
        });
        busy.recv_timeout(Duration::from_secs(2)).unwrap();
        let mut shutdown = Shutdown::new();
        shutdown
            .start_signal_listener(&runtime, std::future::pending())
            .unwrap();
        shutdown.signal_task.as_ref().unwrap().abort();
        release.send(()).unwrap();
        assert!(shutdown.handle().wait_timeout(Duration::from_secs(2)));
        assert!(shutdown.finish(&runtime).unwrap_err().is("app_signal"));
        runtime.block_on(worker).unwrap();
    }

    #[test]
    fn intentional_stop_joins_signal_listener_cleanly() {
        let runtime = runtime();
        let mut shutdown = Shutdown::new();
        shutdown
            .start_signal_listener(&runtime, std::future::pending())
            .unwrap();
        shutdown.finish(&runtime).unwrap();
    }
}
