use super::*;

fn addr(port: u16) -> SocketAddr {
    ([8, 8, 8, 8], port).into()
}

fn key(index: u16) -> [u8; 16] {
    let mut key = [0; 16];
    key[0] = (index / 128) as u8;
    key[1] = (index % 128) as u8;
    key
}

fn advertise(book: &PeerBook, port: u16, key: [u8; 16]) {
    let mut body = vec![0, 1, 4, 8, 8, 8, 8];
    body.extend(port.to_be_bytes());
    body.extend(key);
    book.learn(&body);
}

fn peer(port: u16, key: [u8; 16]) -> Peer {
    Peer {
        key,
        addr: addr(port),
        public: true,
        outbound: true,
        name: String::new(),
        connected: Instant::now(),
        active: Instant::now(),
        backbone: false,
    }
}

#[test]
fn handshake_overrides_advertisements_and_frees_previous_address() {
    let book = PeerBook::new([0; 16], &crate::Config::default(), None, Default::default());
    advertise(&book, 1, key(1));
    advertise(&book, 1, key(2));
    advertise(&book, 2, key(1));
    advertise(&book, 3, key(3));
    assert_eq!(book.dial_candidates(&[]).1, ["8.8.8.8:1", "8.8.8.8:3"]);
    assert!(book.register(peer(3, key(4)), || None).is_none());
    assert_eq!(book.dial_candidates(&[]).1, ["8.8.8.8:1"]);
    let id = ConnectionId::from_raw(1);
    book.register(peer(2, key(1)), || Some(id)).unwrap();
    advertise(&book, 1, key(2));
    assert_eq!(book.dial_candidates(&[]).1, ["8.8.8.8:1"]);
    book.retire(id);
    assert_eq!(book.dial_candidates(&[]).1, ["8.8.8.8:2", "8.8.8.8:1"]);
}

#[test]
fn boot_and_seed_priority_and_full_backbone_filter() {
    let config = crate::Config {
        backbone_peers: 1,
        ..Default::default()
    };
    let book = PeerBook::new([0; 16], &config, None, [addr(3), addr(5)].into());
    advertise(&book, 3, key(3));
    advertise(&book, 1, key(1));
    let boots = ["example.test:1".to_owned(), addr(3).to_string()];
    assert_eq!(
        book.dial_candidates(&boots).1,
        ["example.test:1", "8.8.8.8:3", "8.8.8.8:1", "8.8.8.8:5"]
    );
    book.register(peer(2, key(2)), || Some(ConnectionId::from_raw(2)))
        .unwrap();
    let (limit, targets) = book.dial_candidates(&boots);
    assert_eq!(limit, 1);
    assert_eq!(targets, ["8.8.8.8:1"]);
}

#[test]
fn full_table_preserves_strict_distance_and_tie_policy() {
    let book = PeerBook::new([0; 16], &crate::Config::default(), None, Default::default());
    for i in 3..=4097 {
        advertise(&book, i, key(i));
    }
    let mut tied = key(4097);
    tied[0] = tied[0].wrapping_neg();
    advertise(&book, 5000, tied);
    let before = book.dial_candidates(&[]).1;
    assert_eq!(before.len(), 4096);
    tied[1] = tied[1].wrapping_neg();
    advertise(&book, 5001, tied);
    assert_eq!(book.dial_candidates(&[]).1, before);
    // The last maximum in map iteration is also last in stable dial order.
    advertise(&book, 1, key(1));
    let after = book.dial_candidates(&[]).1;
    assert_eq!(after.len(), 4096);
    assert_eq!(after[0], addr(1).to_string());
    assert!(!after.contains(before.last().unwrap()));

    let id = ConnectionId::from_raw(1);
    book.register(peer(6000, key(6000)), || Some(id)).unwrap();
    book.retire(id);
    let verified = book.dial_candidates(&[]).1;
    assert_eq!(verified.len(), 4096);
    assert_eq!(verified.last().unwrap(), &addr(6000).to_string());
}

#[test]
fn ban_survives_source_retirement_and_expires_by_identity() {
    let book = PeerBook::new(key(0), &crate::Config::default(), None, Default::default());
    let id = ConnectionId::from_raw(1);
    book.register(peer(12, key(1)), || Some(id)).unwrap();
    book.ban(id, Duration::from_secs(7200));
    book.retire(id);
    assert!(book
        .register(peer(13, key(1)), || panic!("banned peer admitted"))
        .is_none());
    assert!(book.dial_candidates(&[addr(12).to_string()]).1.is_empty());
    book.register(peer(14, key(2)), || Some(ConnectionId::from_raw(2)))
        .unwrap();
    book.state
        .lock()
        .unwrap()
        .bans
        .get_mut(&key(1))
        .unwrap()
        .duration = Duration::ZERO;
    assert!(book
        .register(peer(13, key(1)), || Some(ConnectionId::from_raw(3)))
        .is_some());
}
