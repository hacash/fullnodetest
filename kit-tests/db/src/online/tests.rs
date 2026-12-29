use super::*;

#[test]
fn disk_sample_counts_only_regular_files_in_the_state_directory() {
    use std::os::unix::fs::{symlink, MetadataExt};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("data");
    fs::write(&file, [0u8; 16384]).unwrap();
    let nested = dir.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::copy(&file, nested.join("other")).unwrap();
    symlink(&file, dir.path().join("link")).unwrap();
    assert_eq!(
        allocated_bytes(dir.path()).unwrap(),
        fs::metadata(file).unwrap().blocks() * 512
    );
}

#[test]
fn listener_handles_reconnects_and_stops_after_path_removal() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let path = socket_path(&state);
    let (tx, rx) = std::sync::mpsc::channel();
    let service = SnapshotService::start(&state, move |_, _| {
        tx.send(()).unwrap();
        Ok(())
    })
    .unwrap();
    assert!(service.wake.is_some());
    for _ in 0..3 {
        let _client = UnixStream::connect(&path).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    // Stopping an idle service must not depend on reconnecting to its path.
    fs::remove_file(&path).unwrap();
    let (done, stopped) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        drop(service);
        done.send(()).unwrap();
    });
    stopped.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.join().unwrap();
}

#[test]
fn shutdown_takes_priority_over_a_queued_connection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("listener");
    let listener = UnixListener::bind(&path).unwrap();
    let _client = UnixStream::connect(&path).unwrap();
    let (wake, signal) = UnixStream::pair().unwrap();
    assert!(wait_for_client(&listener, Some(&signal)));
    drop(wake);
    assert!(!wait_for_client(&listener, Some(&signal)));
}

fn reader(bytes: &[u8]) -> Reader {
    let (input, mut output) = UnixStream::pair().unwrap();
    output.write_all(bytes).unwrap();
    Reader {
        header: BTreeMap::new(),
        stream: Mutex::new(BufReader::with_capacity(3, input)),
    }
}

#[test]
fn header_distinguishes_empty_absent_and_truncated_fields() {
    let mut data = vec![];
    field(&mut data, b"").unwrap();
    data.extend(NONE.to_be_bytes());
    data.extend((NONE - 1).to_be_bytes());
    data.push(1);
    let mut input = BufReader::with_capacity(2, &data[..]);
    assert_eq!(read_field(&mut input).unwrap(), Some(vec![]));
    assert_eq!(read_field(&mut input).unwrap(), None);
    assert_eq!(
        read_field(&mut input).unwrap_err().msg,
        "truncated snapshot"
    );
    assert!(read_field(&mut input)
        .unwrap_err()
        .msg
        .starts_with("local snapshot:"));
}

#[test]
fn fragmented_fields_reuse_capacity_without_reserving_the_declared_length() {
    let fields = [b"longer field".as_slice(), b"", b"short"];
    let mut data = Vec::new();
    for value in fields {
        field(&mut data, value).unwrap();
    }
    data.extend(4096u32.to_be_bytes());
    data.extend(b"partial");

    let mut input = BufReader::with_capacity(3, data.as_slice());
    let mut buffer = Vec::with_capacity(32);
    let allocation = buffer.as_ptr();
    let capacity = buffer.capacity();
    for expected in fields {
        let value = read_field_into(&mut input, &mut buffer).unwrap().unwrap();
        assert_eq!(value, expected);
        assert_eq!(value.as_ptr(), allocation);
    }
    let error = read_field_into(&mut input, &mut buffer).unwrap_err();
    assert_eq!(error.msg, "truncated snapshot");
    assert_eq!(buffer.capacity(), capacity);
}

#[test]
fn fragmented_rows_can_resume_after_callback_error() {
    let mut data = vec![];
    for (key, value) in [
        ("a1", "first"),
        ("a2-longer", "more bytes"),
        ("a3", ""),
        ("a4", "z"),
    ] {
        field(&mut data, key.as_bytes()).unwrap();
        field(&mut data, value.as_bytes()).unwrap();
    }
    data.extend(NONE.to_be_bytes());
    let input = reader(&data);
    let err = input
        .try_scan_prefix(b"a", &mut |k, v| {
            assert_eq!(k, b"a1");
            assert_eq!(v, b"first");
            Err(sys::errc("stop_scan", "stop"))
        })
        .unwrap_err();
    assert!(err.is("stop_scan"));
    let mut rows = vec![];
    input
        .scan_prefix(b"a", &mut |k, v| rows.push((k.to_vec(), v.to_vec())))
        .unwrap();
    assert_eq!(
        rows,
        [
            (b"a2-longer".to_vec(), b"more bytes".to_vec()),
            (b"a3".to_vec(), vec![]),
            (b"a4".to_vec(), b"z".to_vec()),
        ]
    );
}

#[test]
fn row_errors_are_reported_before_prefix_filtering() {
    let mut key = vec![];
    field(&mut key, b"bad").unwrap();
    for (value, expected) in [
        (&NONE.to_be_bytes()[..], "missing state value"),
        (&[0, 0, 0, 2, 1][..], "truncated snapshot"),
        (&[0, 0, 0, 0][..], "invalid state prefix"),
    ] {
        let input = reader(&[key.as_slice(), value].concat());
        let err = input
            .scan_prefix(b"a", &mut |_, _| panic!("invalid row"))
            .unwrap_err();
        assert_eq!(err.msg, expected);
    }
}
