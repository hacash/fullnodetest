use super::*;

#[test]
fn numbered_hashes_can_overlap_and_cancel_independently() {
    let calls = Arc::new(calls::Calls::<()>::new(true));
    let query = Query::Hashes { end: 7, limit: 4 };
    let begin = || {
        calls
            .begin(query, futures::channel::oneshot::channel().0)
            .unwrap()
    };
    let (first, guard) = begin();
    let (second, _guard) = begin();
    assert!(calls.activate(first.id) && calls.activate(second.id));
    drop(guard);
    assert_eq!(calls.lookup_numbered(first.id), None);
    assert_eq!(calls.lookup_numbered(second.id), Some(second));
    assert!(calls.take(second.id).is_some());
    assert!(calls.take(second.id).is_none());
}

#[test]
fn unnumbered_hash_replies_require_an_unambiguous_pending_request() {
    let calls = Arc::new(calls::Calls::<()>::default());
    let query = Query::Hashes { end: 1, limit: 1 };
    let begin = || calls.begin(query, futures::channel::oneshot::channel().0);
    let (request, guard) = begin().unwrap();
    assert!(calls.activate(request.id));
    assert!(matches!(begin(), Err(node::network::SendError::Full)));
    let mut body = 1u64.to_be_bytes().to_vec();
    body.extend_from_slice(&[0x33; 32]);
    assert_eq!(calls.lookup(HASHES_RESPONSE, &body).unwrap(), Some(request));
    drop(guard);
    assert!(matches!(
        begin(),
        Err(node::network::SendError::Disconnected)
    ));
    assert_eq!(calls.lookup(HASHES_RESPONSE, &body).unwrap(), None);
    let (new, _guard) = begin().unwrap();
    assert_ne!(new.id, request.id);
    assert!(calls.activate(new.id));
    assert_eq!(calls.lookup(HASHES_RESPONSE, &body).unwrap(), Some(new));
    assert!(calls.take(new.id).is_some());
    assert!(calls.take(new.id).is_none());
}

#[test]
fn legacy_parent_uses_zero_but_ranges_preserve_the_call_id() {
    let id = 0x1122334455667788;
    let max_bytes = 1 << 20;
    let range = Request {
        id,
        query: Query::Range {
            start: 7,
            max_blocks: 1,
            max_bytes,
        },
    };
    let parent = Request { id: 0, ..range };
    for (request, wire_id) in [(parent, 0), (range, id)] {
        assert_eq!(request_fields(request).unwrap(), (wire_id, 7, 1, max_bytes));
        let mut body = vec![];
        put_u64(&mut body, wire_id);
        put_u64(&mut body, 7);
        body.extend_from_slice(&1u32.to_be_bytes());
        body.extend_from_slice(&max_bytes.to_be_bytes());
        let parsed = decode_request(&body).unwrap();
        assert_eq!(parsed, request);
        if wire_id != 0 {
            assert_eq!(parsed.id, id);
        }
        let mut header = vec![];
        for n in [9, 7, 7, 1, wire_id] {
            put_u64(&mut header, n);
        }
        header.extend_from_slice(&[1, 0, 0, 1]);
        header.extend_from_slice(&[0; 128]);
        let calls = Arc::new(calls::Calls::<()>::default());
        let (call, _guard) = calls
            .begin(request.query, futures::channel::oneshot::channel().0)
            .unwrap();
        assert!(calls.activate(call.id));
        let mut reply = header.clone();
        if wire_id != 0 {
            reply[32..40].copy_from_slice(&call.id.to_be_bytes());
        }
        assert_eq!(
            calls.lookup(BLOCKS, &reply).unwrap(),
            (wire_id != 0).then_some(call)
        );
        assert!(calls.take(call.id).is_some());
        assert_eq!(calls.lookup(BLOCKS, &reply).unwrap(), None);
        let batch = batch_info(&header).unwrap();
        assert_eq!(reply_number(batch.reply_to), wire_id);
        check_reply_budget(batch, 128, request).unwrap();
        let wrong = if request == parent { range } else { parent };
        assert!(matches!(
            check_reply_budget(batch, 128, wrong),
            Err(CodecError::RequestMismatch)
        ));
        assert!(check_reply_budget(batch, max_bytes as usize + 1, request).is_err());
    }
}

#[test]
fn independent_range_calls_complete_out_of_order_and_close_together() {
    let runtime = runtime_async::runtime();
    runtime.block_on(async {
        use futures::channel::oneshot;
        let calls = Arc::new(calls::Calls::<u64>::default());
        let query = |start| Query::Range {
            start,
            max_blocks: 1,
            max_bytes: 1 << 20,
        };
        let start = |height| {
            let (tx, rx) = oneshot::channel();
            let (request, guard) = calls.begin(query(height), tx).unwrap();
            (request, guard, rx)
        };
        let (a, _ga, mut first) = start(1);
        let (b, _gb, second) = start(2);
        let (cancelled, gc, third) = start(3);
        drop(gc);
        assert!(!calls.activate(cancelled.id));
        assert!(third.await.is_err());
        assert!(calls.activate(a.id));
        assert!(calls.activate(b.id));
        calls.take(b.id).unwrap().send(2).unwrap();
        assert_eq!(second.await.unwrap(), 2);
        assert!(calls.take(b.id).is_none());
        assert!(matches!(first.try_recv(), Ok(None)));

        let (old, guard, rx) = start(3);
        assert!(calls.activate(old.id));
        drop(guard);
        assert!(rx.await.is_err());
        let (new, _gn, last) = start(3);
        assert!(calls.activate(new.id));
        assert!(calls.take(old.id).is_none());
        calls.close();
        assert!(first.await.is_err());
        assert!(last.await.is_err());
        assert!(matches!(
            calls.begin(query(4), oneshot::channel().0),
            Err(node::network::SendError::Disconnected)
        ));
    });
}
