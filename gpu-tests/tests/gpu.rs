use worker_opencl::{devices, Device};

// Inject SHA3/X16RS output pairs only in the test build. Each interval
// still uses the real predicate, atomic append, reduction and split replay.
fn diamonds(d: &mut Device) {
    let mut data = [0u8; 128];
    data[32 + 20..].fill(1);
    let first = u64::MAX - 17;
    let mut run = |data: &[u8; 128], number: u32, count: usize| {
        d.filter_sample(data, number, first, count).unwrap().hits
    };
    for count in [1, 31, 32, 33, 129, 173] {
        assert_eq!(run(&data, 1, count), (0..count as u32).collect::<Vec<_>>());
    }
    for i in (64..96).step_by(3) {
        data[i] = 17;
    }
    let expected = (0..173u32)
        .filter(|i| !(first.wrapping_add(u64::from(*i)) % 32).is_multiple_of(3))
        .collect::<Vec<_>>();
    assert_eq!(run(&data, 1, 173), expected);
    data[64..96].fill(1);
    for (number, index, pass, fail) in [
        (42000, 0, 127, 128),
        (84000, 1, 131, 132),
        (65536, 31, 254, 255),
        (3277, 32, 238, 255),
        (3277 * 255, 32, 0, 17),
        (3277 * 256, 33, 238, 255),
        (1, 32, 0, 1),
        (1, 63, 1, 17),
    ] {
        let mut sample = data;
        if index == 32 {
            sample[33] = 1;
        }
        if index == 33 {
            sample[32] = 0;
        }

        sample[index] = pass;
        assert_eq!(run(&sample, number, 7).len(), 7, "pass {number} {index}");
        sample[index] = fail;
        assert!(run(&sample, number, 7).is_empty(), "fail {number} {index}");
    }
}

#[test]
#[ignore = "requires OpenCL hardware"]
fn all_hashes() {
    let devices = devices(0).unwrap();
    assert!(!devices.is_empty());
    for dev in devices {
        for (groups, local, units) in [(2, 32, 4), (3, 64, 3), (5, 7, 5)] {
            let mut d = Device::open_filter_test(dev, groups, local, units).unwrap();
            d.verify_all().unwrap();
            diamonds(&mut d);
        }
    }
}
