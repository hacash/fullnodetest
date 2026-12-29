#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_wellformed_document() {
        let suites = vec![Suite {
            name: "smoke.test.fitsh".into(),
            cases: vec![
                Case {
                    id: "smoke::add_ok".into(),
                    failure: None,
                    time_ms: 3,
                },
                Case {
                    id: "smoke::add_zero".into(),
                    failure: Some("require failed: 0 <&> \"q\"".into()),
                    time_ms: 1,
                },
            ],
            lock_failure: None,
            error: None,
            time_ms: 4,
        }];
        let x = render(&suites);
        assert!(x.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(x.contains("tests=\"2\" failures=\"1\" errors=\"0\""));
        assert!(x.contains("<testcase classname=\"smoke\" name=\"add_ok\" time=\"0.003\"/>"));
        assert!(x.contains("<failure message=\"require failed: 0 &lt;&amp;&gt; &quot;q&quot;\">"));
        assert!(x.trim_end().ends_with("</testsuites>"));
        // Escaping is complete: no raw markup-breaking characters survive.
        assert!(!x.contains("<&>"));
    }

    #[test]
    fn zero_cases_is_still_a_suite() {
        let suites = vec![Suite {
            name: "empty.test.fitsh".into(),
            cases: Vec::new(),
            lock_failure: None,
            error: None,
            time_ms: 0,
        }];
        let x = render(&suites);
        assert!(x.contains("tests=\"0\" failures=\"0\""));
        assert!(x.contains("</testsuite>"));
    }

    /// every file gets its own `<testsuite>` in one
    /// document; a lock mismatch is a `name="lock"` failure case; a
    /// file-level error is an `<error>` case. Both make the run red.
    #[test]
    fn one_suite_per_file_with_lock_and_error_cases() {
        let suites = vec![
            Suite {
                name: "a.test.fitsh".into(),
                cases: vec![Case {
                    id: "a::ok_root".into(),
                    failure: None,
                    time_ms: 2,
                }],
                lock_failure: Some("line mismatch in [a::ok_root]".into()),
                error: None,
                time_ms: 5,
            },
            Suite {
                name: "b.test.fitsh".into(),
                cases: Vec::new(),
                lock_failure: None,
                error: Some("reading state.json: No such file".into()),
                time_ms: 1,
            },
        ];
        let x = render(&suites);
        assert!(x.contains("<testsuite name=\"a.test.fitsh\""), "{x}");
        assert!(x.contains("<testsuite name=\"b.test.fitsh\""), "{x}");
        // Totals: a carries 1 root + 1 lock case (failure), b carries the
        // error case → tests=3 failures=1 errors=1.
        assert!(
            x.contains("tests=\"3\" failures=\"1\" errors=\"1\""),
            "top totals: {x}"
        );
        assert!(x.contains("name=\"lock\""), "{x}");
        assert!(x.contains("<failure message=\"line mismatch in [a::ok_root]\""));
        assert!(x.contains("name=\"error\""), "{x}");
        assert!(x.contains("<error message=\"reading state.json: No such file\""));
        // The lock case counts as a failure of suite a, not an error; the
        // error case is suite b's error.
        assert!(
            x.contains("<testsuite name=\"a.test.fitsh\" tests=\"2\" failures=\"1\" errors=\"0\"")
        );
        assert!(
            x.contains("<testsuite name=\"b.test.fitsh\" tests=\"1\" failures=\"0\" errors=\"1\"")
        );
    }
}
