#[cfg(feature = "testsleep")]
use std::time::Duration;
use worker::{
    test_support::{confirmed, open, valid_reply, Solution},
    Miner,
};

#[tokio::test(flavor = "current_thread")]
async fn sleep_mode_is_limited_to_the_pow_test_build() {
    let dir = std::env::temp_dir().join(format!("hacash-worker-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let config = format!(
        "[worker]\npending_dir = {}\nthreads = 3\nnonce_chunk = 4096\n",
        dir.display()
    );
    for invalid in [
        "[default]\nthreads=1",
        "[worker]\nsupervene=1",
        "[gpu]\nuse_opencl=false",
        "[worker]\nnotice_wait_secs=301",
        "[worker]\nnonce_chunk=4097",
        "[gpu]\nlocal_size=invalid",
    ] {
        assert!(open(Miner::Block, invalid).await.is_err(), "{invalid}");
    }
    for miner in [Miner::Block, Miner::Diamond] {
        let (interval, devices) = open(miner, &config).await.unwrap();
        let paced = cfg!(feature = "testsleep") && matches!(miner, Miner::Block);
        assert_eq!(devices.len(), if paced { 1 } else { 3 });
        assert!(devices[0] == Some(4096));
        #[cfg(feature = "testsleep")]
        assert_eq!(interval, paced.then_some(Duration::from_secs(5)));
        #[cfg(not(feature = "testsleep"))]
        assert_eq!(interval, None);
    }
    #[cfg(feature = "testsleep")]
    {
        let invalid = format!("{config}block_interval_ms = 0\n");
        assert!(open(Miner::Block, &invalid).await.is_err());
        let custom = format!("{config}block_interval_ms = 2500\n[gpu]\nenable = true\n");
        let (interval, devices) = open(Miner::Block, &custom).await.unwrap();
        assert_eq!(interval, Some(Duration::from_millis(2500)));
        assert!(devices[0].is_some());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn versioned_work_outcomes() {
    use serde_json::json;
    assert!(valid_reply(409, &json!({"ret":1,"status":"already_known"})));
    assert!(valid_reply(404, &json!({"ret":1,"code":"not_found"})));
    assert!(!valid_reply(
        404,
        &json!({"ret":1,"code":"route_not_found"})
    ));
    assert!(!valid_reply(503, &json!({"ret":0})));
    assert!(valid_reply(202, &json!({"ret":2,"status":"unknown"})));
}

#[test]
fn only_verified_delivery_removes_pending_proof() {
    use serde_json::json;
    let proof = Solution::Block {
        height: 1,
        coin: [0; 32],
        nonce: 0,
        hash: [1; 32],
    };
    for (status, ret, ok) in [
        ("canonical", 0, true),
        ("side_branch", 1, true),
        ("already_known", 0, true),
        ("already_known", 1, true),
        ("stale", 1, false),
        ("unknown", 2, false),
        ("deferred", 2, false),
    ] {
        let mut reply = json!({"ret":ret,"status":status,"hash":"01".repeat(32)});
        assert_eq!(confirmed(&proof, &reply), ok);
        reply["hash"] = json!("00".repeat(32));
        assert!(!confirmed(&proof, &reply));
    }
    for status in [
        "stored",
        "duplicate",
        "replaced",
        "capacity",
        "underpriced_replacement",
    ] {
        let reply = json!({"ret":0,"status":status,"relay_queued":true,"tx_id":"01".repeat(32)});
        assert_eq!(
            confirmed(&Solution::Diamond(vec![]), &reply),
            matches!(status, "stored" | "duplicate" | "replaced")
        );
    }
}
