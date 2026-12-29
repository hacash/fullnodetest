#[cfg(test)]
mod focused_tests;

#[cfg(test)]
mod isa_tests;

#[cfg(all(test, not(feature = "close-rv64-aot"), target_arch = "x86_64"))]
#[test]
fn a_disagreement_in_any_part_of_the_stop_state_rejects_the_execution() {
    let reference: StopState = (
        EngineOut {
            result: Ok(vec![7]),
            cycles_used: 15,
            exit_code: 0,
        },
        [0; 32],
        vec![0; 8],
    );
    let mutations: [fn(&mut StopState); 6] = [
        |s| s.0.result = Ok(vec![8]),
        |s| s.0.result = Err(CalcAbortKind::Trap),
        |s| s.0.cycles_used += 1,
        |s| s.0.exit_code += 1,
        |s| s.1[31] = 1,
        |s| s.2[7] = 1,
    ];
    for mutate in mutations {
        let mut native = reference.clone();
        mutate(&mut native);
        let out = checked_execution(reference.clone(), || native, 1, 1);
        assert_eq!(out.result, Err(CalcAbortKind::EngineMismatch));
    }
}

#[cfg(all(test, not(feature = "close-rv64-aot"), target_arch = "x86_64"))]
#[test]
fn only_a_host_deadline_skips_native_execution() {
    for result in [
        Ok(vec![1]),
        Err(CalcAbortKind::Trap),
        Err(CalcAbortKind::OutOfGas),
        Err(CalcAbortKind::Deadline),
    ] {
        let stop: StopState = (
            EngineOut {
                result: result.clone(),
                cycles_used: 33,
                exit_code: 0,
            },
            [0; 32],
            vec![0; 8],
        );
        let mut ran = false;
        let out = checked_execution(
            stop.clone(),
            || {
                ran = true;
                stop
            },
            1,
            1,
        );
        assert_eq!(ran, result != Err(CalcAbortKind::Deadline));
        assert_eq!(out.result, result);
        assert_eq!(out.cycles_used, 33);
    }
}
