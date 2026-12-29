#[test]
fn legacy_and_versioned_transport() {
    use super::StatusCode as S;
    for v2 in [false, true] {
        for status in [S::NOT_FOUND, S::METHOD_NOT_ALLOWED, S::PAYLOAD_TOO_LARGE] {
            let r = finish(failure(status), v2);
            assert_eq!(r.status(), if v2 { status } else { S::OK });
            assert_eq!(r.headers()["cache-control"], "no-store");
        }
        let policy = super::ResponsePolicy {
            status: |_| S::ACCEPTED,
            ..Default::default()
        };
        let r = finish(
            policy.render(Output::Json((policy.submission_timeout)(None))),
            v2,
        );
        assert_eq!(r.status(), if v2 { S::ACCEPTED } else { S::OK });
    }
}

#[test]
fn transport_errors_honor_the_host_status_policy_only_on_v2() {
    use super::ResponsePolicy;
    use super::StatusCode as S;

    let generic = ResponsePolicy::default();
    assert_eq!(
        finish(generic.retry("busy"), true).status(),
        S::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        finish(generic.error("failed"), true).status(),
        S::BAD_REQUEST
    );

    let custom = ResponsePolicy {
        status: |body| {
            if body["ret"] == 2 {
                S::TOO_MANY_REQUESTS
            } else {
                S::CONFLICT
            }
        },
        ..generic
    };
    for v2 in [false, true] {
        assert_eq!(
            finish(custom.retry("busy"), v2).status(),
            if v2 { S::TOO_MANY_REQUESTS } else { S::OK }
        );
        assert_eq!(
            finish(custom.error("failed"), v2).status(),
            if v2 { S::CONFLICT } else { S::OK }
        );
        let r = custom.classified(sys::errf!("failed"), |_| true);
        assert_eq!(
            finish(r, v2).status(),
            if v2 { S::TOO_MANY_REQUESTS } else { S::OK }
        );
    }
}

#[cfg(test)]
struct InlineExecutor;

#[cfg(test)]
impl Executor for InlineExecutor {
    fn spawn_blocking(&self, work: Box<dyn FnOnce() + Send>) {
        work();
    }

    fn sleep(&self, _: Duration) -> BoxFuture<'static, ()> {
        Box::pin(std::future::pending())
    }
}

#[cfg(test)]
fn request(service: &Service, method: Method, path: &str, body: &'static [u8]) -> Response {
    use futures::FutureExt;
    service
        .dispatch(
            method,
            path.parse().unwrap(),
            "127.0.0.1:8082".parse().unwrap(),
            |_| async move { Ok(Body::from_static(body)) },
        )
        .now_or_never()
        .expect("inline request")
}

#[test]
fn dispatch_preserves_versioning_and_limits_without_a_network_driver() {
    let mut routes = Routes::default();
    routes.register("/item", false, |params, _| Ok(Output::Json(json!(params))));
    routes.register("/item", true, |_, body| {
        Ok(Output::Data {
            bytes: body.to_vec(),
            binary: true,
            next: Some(9),
        })
    });
    routes.read_alias("/items/", "", "id", "/item", &["id"]);
    routes.enable_v2();
    routes.register("/extension", false, |_, _| Ok(Output::Json(json!({}))));
    let stop = ShutdownHandle::new();
    let service = Service::new(routes, Arc::new(InlineExecutor), 2, stop.clone());
    let result = request(&service, Method::GET, "/v2/items/abc?name=hi+there", b"");
    let body: serde_json::Value = serde_json::from_slice(result.body()).unwrap();
    assert_eq!(body, json!({"ret":0, "id":"abc", "name":"hi there"}));
    let invalid = request(&service, Method::GET, "/v2/items/abc?id=other", b"");
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let extension = request(&service, Method::GET, "/v2/extension", b"");
    assert_eq!(extension.status(), StatusCode::NOT_FOUND);
    let binary = request(&service, Method::POST, "/v2/item", b"ab");
    assert_eq!(binary.headers()["x-next-cursor"], "9");
    assert_eq!(binary.body().as_ref(), b"ab");
    let large = request(&service, Method::POST, "/v2/item", b"abc");
    assert_eq!(large.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let method = request(&service, Method::PUT, "/v2/item", b"");
    assert_eq!(method.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(method.headers()["allow"], "GET,HEAD,POST");
    stop.trigger();
    let stopped = request(&service, Method::GET, "/v2/item", b"");
    assert_eq!(stopped.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[test]
fn cancellation_releases_long_poll_slots() {
    let mut routes = Routes::default();
    let active = routes.long_poll("/poll", |_| Ok((Duration::from_secs(1), |_| Ok(None))));
    let stop = ShutdownHandle::new();
    let service = Service::new(routes, Arc::new(InlineExecutor), 2, stop.clone());
    let mut poll = std::pin::pin!(service.dispatch(
        Method::GET,
        "/poll".parse().unwrap(),
        "127.0.0.1:8082".parse().unwrap(),
        |_| async { unreachable!() },
    ));
    let mut context = std::task::Context::from_waker(futures::task::noop_waker_ref());
    assert!(poll.as_mut().poll(&mut context).is_pending());
    assert_eq!(active(), 1);
    stop.trigger();
    assert!(poll.as_mut().poll(&mut context).is_ready());
    assert_eq!(active(), 0);
}

#[cfg(test)]
#[derive(Default)]
struct DeferredExecutor {
    jobs: std::sync::Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    timers: std::sync::Mutex<Vec<Duration>>,
}

#[cfg(test)]
impl Executor for DeferredExecutor {
    fn spawn_blocking(&self, work: Box<dyn FnOnce() + Send>) {
        self.jobs.lock().unwrap().push(work);
    }

    fn sleep(&self, duration: Duration) -> BoxFuture<'static, ()> {
        self.timers.lock().unwrap().push(duration);
        Box::pin(std::future::ready(()))
    }
}

#[test]
fn timeout_keeps_admitted_jobs_and_reports_submission_recovery() {
    let mut routes = Routes::with_policy(
        |_| false,
        ResponsePolicy {
            submission_timeout: |by| json!({"ret":2, "check_by":by}),
            ..Default::default()
        },
    );
    routes.submit("/submit", true, |_, _| Ok(Output::Json(json!({}))));
    routes.recovery("/submit", "transaction_id");
    routes.sandbox_get("/trial", |_, _, _| Ok(Output::Json(json!({}))));
    routes.register("/query", false, |_, _| Ok(Output::Json(json!({}))));
    routes.enable_v2();
    let executor = Arc::new(DeferredExecutor::default());
    let stop = ShutdownHandle::new();
    let service = Service::new(routes, executor.clone(), 10, stop.clone());
    let submitted = request(&service, Method::POST, "/v2/submit", b"");
    assert_eq!(submitted.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body: serde_json::Value = serde_json::from_slice(submitted.body()).unwrap();
    assert_eq!(body["check_by"], "transaction_id");
    let query = request(&service, Method::GET, "/v2/query", b"");
    assert_eq!(query.status(), StatusCode::SERVICE_UNAVAILABLE);
    for _ in 0..2 {
        let sandbox = request(&service, Method::GET, "/v2/trial", b"");
        let body: serde_json::Value = serde_json::from_slice(sandbox.body()).unwrap();
        assert_eq!(body["err"], "sandbox_wall_clock_timeout");
    }
    let busy = request(&service, Method::GET, "/v2/trial", b"");
    assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(executor.jobs.lock().unwrap().len(), 4);
    let timers = executor.timers.lock().unwrap();
    assert_eq!(
        timers
            .iter()
            .filter(|&&d| d == Duration::from_secs(30))
            .count(),
        5
    );
    assert_eq!(
        timers
            .iter()
            .filter(|&&d| d <= Duration::from_secs(5))
            .count(),
        2
    );
    drop(timers);
    stop.trigger();
    for job in executor.jobs.lock().unwrap().drain(..) {
        job();
    }
    stop.wait_complete();
}
