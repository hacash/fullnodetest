use super::*;

#[test]
fn stable_classes_round_trip_through_their_numeric_origins() {
    for (class, origin, code) in [
        ("invalid_format", 11, 0),
        ("not_found", 12, 0),
        ("unsupported", 16, 0),
        ("storage_read_failed", 20, 581),
        ("state_decode_failed", 21, 582),
    ] {
        let error = errc(class, "error");
        assert_eq!((error.origin, error.code), (origin, code));
        assert_eq!(error.class(), Some(class));
        assert!(error.is_fault());
    }
    assert_eq!(Error::fault_origin(19, "extension").class(), None);
}

#[test]
fn merge_upgrade_revert_and_fault() {
    assert_eq!(
        ErrorKind::Revert.merge_upgrade(ErrorKind::Revert),
        ErrorKind::Revert
    );
    assert_eq!(
        ErrorKind::Revert.merge_upgrade(ErrorKind::Fault),
        ErrorKind::Fault
    );
    assert_eq!(
        ErrorKind::Fault.merge_upgrade(ErrorKind::Revert),
        ErrorKind::Fault
    );
    assert_eq!(
        ErrorKind::Fault.merge_upgrade(ErrorKind::Fault),
        ErrorKind::Fault
    );

    let merged = Error::revert("biz").merge_upgrade(Error::fault("settle"));
    assert!(merged.is_fault(), "{merged:?}");
    assert!(merged.msg.contains("settle"), "{merged}");
    assert!(merged.msg.contains("biz"), "{merged}");
}

#[test]
fn merge_prioritizes_the_whole_error_and_keeps_the_first_on_ties() {
    let cases = [
        Error::revert("rejected"),
        Error::fault("failed"),
        errc(codes::STORAGE_READ_FAILED, "read"),
    ];
    let others = [
        Error::revert("declined"),
        Error::fault("broken"),
        errc(codes::STATE_DECODE_FAILED, "decode"),
    ];
    for (i, first) in cases.iter().enumerate() {
        for (j, second) in others.iter().enumerate() {
            let first = first.clone().with_value(Arc::new(1u8));
            let second = second.clone().with_value(Arc::new(2u8));
            let (winner, loser) = if i >= j {
                (&first, &second)
            } else {
                (&second, &first)
            };
            let mut expected = winner.clone();
            let label = ["[revert] ", "", "[abort] "][i.min(j)];
            expected.msg = format!("{} | secondary: {label}{}", winner.msg, loser.msg);
            assert_eq!(first.merge_upgrade(second), expected);
        }
    }
}

#[test]
fn fatal_is_code_not_kind() {
    let read = errc(codes::STORAGE_READ_FAILED, "disk");
    assert!(read.is_fault());
    assert!(read.is_fatal());
    assert_eq!(read.code, storage_code::STATE_READ_FAILED);
    assert_eq!(read.origin, origin::STORAGE_READ);
    assert!(read.is(codes::STORAGE_READ_FAILED));

    let decode = errc(codes::STATE_DECODE_FAILED, "bytes");
    assert!(decode.is_fatal());
    assert_eq!(decode.code, storage_code::STATE_DECODE_FAILED);

    let fault = Error::fault("ordinary");
    assert!(!fault.is_fatal());
}

#[test]
fn extension_codes_do_not_select_the_error_kind() {
    for kind in [ErrorKind::Revert, ErrorKind::Fault] {
        let e = Error::from_parts(kind, 1, 5, "extension error");
        assert_eq!((e.kind, e.code, e.origin), (kind, 1, 5));
        assert_eq!(e.class(), None);
        assert!(!e.is_fatal());
    }
}

#[test]
fn execution_values_cannot_forge_or_overwrite_classes() {
    const CLASS: &str = "engine_invariant";
    let payload = Arc::new(codes::STATE_DECODE_FAILED.to_string());
    let bare = Error::from_class(CLASS, "engine");
    assert!(bare.value.is_none());
    assert_eq!(bare.class(), None);

    let tagged = bare.with_value(payload.clone());
    let cloned = tagged.clone();
    assert_eq!(cloned, tagged);
    assert!(cloned.is(CLASS));
    assert!(!cloned.is(codes::STATE_DECODE_FAILED));
    assert!(!cloned.is_fatal());
    let forged = Error::revert("user").with_value(Arc::new(CLASS.to_string()));
    assert!(!forged.is(CLASS));

    let primary = Error::fault("first").with_value(payload);
    let merged = primary.merge_upgrade(tagged);
    assert!(merged.is(CLASS));
    assert!(!merged.is(codes::STATE_DECODE_FAILED));
    let merged_value = merged.value.unwrap();
    assert_eq!(
        merged_value.downcast_ref::<String>().unwrap(),
        codes::STATE_DECODE_FAILED
    );
}

#[test]
fn fatal_origin_and_extra_class_survive_merge() {
    const CLASS: &str = "engine_invariant";
    const FIRST: &str = "first_fault";
    let payload = Arc::new("first payload".to_string());
    let first = errc(FIRST, "first").with_value(payload.clone());
    let fatal = errc(codes::STATE_DECODE_FAILED, "disk").with_extra_class(CLASS);
    let merged = first.clone().merge_upgrade(fatal);
    assert!(merged.is(CLASS));
    assert!(!merged.is(FIRST));
    assert!(merged.is(codes::STATE_DECODE_FAILED));
    assert_eq!(merged.class(), Some(codes::STATE_DECODE_FAILED));
    assert_eq!(merged.origin, origin::STORAGE_DECODE);
    assert_eq!(merged.code, storage_code::STATE_DECODE_FAILED);
    assert!(merged.is_fatal());
    assert_eq!(
        merged.value.unwrap().downcast_ref::<String>(),
        Some(payload.as_ref())
    );

    let merged = first.merge_upgrade(errc(codes::STATE_DECODE_FAILED, "disk"));
    assert!(merged.is(FIRST));
    assert!(merged.is(codes::STATE_DECODE_FAILED));
}

#[test]
fn merge_keeps_fatal_code() {
    let merged = Error::revert("biz").merge_upgrade(errc(codes::STORAGE_READ_FAILED, "disk"));
    assert!(merged.is_fault());
    assert!(merged.is_fatal());
    assert_eq!(merged.code, storage_code::STATE_READ_FAILED);
}

#[test]
fn into_fault_changes_only_the_handling_kind() {
    let original = Error::from_parts(ErrorKind::Revert, 1, 5, "rejected")
        .with_extra_class("business")
        .with_value(std::sync::Arc::new(42u32));
    let mut expected = original.clone();
    expected.kind = ErrorKind::Fault;
    assert_eq!(original.into_fault(), expected);
    for class in [codes::STORAGE_READ_FAILED, codes::STATE_DECODE_FAILED] {
        let fatal = errc(class, "failure");
        assert_eq!(fatal.clone().into_fault(), fatal);
        assert!(fatal.into_fault().is_fatal());
    }
}
