//! The `replay-host` binary: thin CLI over `replay_host::run::run`.
//!
//! Exit codes: 0 success (diff 0 or no compare); 2 usage error; 3 replay
//! failure or diff > 0.

#![forbid(unsafe_code)]

use replay_host::run::{parse_args, run};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match parse_args(args.into_iter()) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{}", e.msg);
            std::process::exit(2);
        }
    };
    match run(cfg) {
        Ok(summary) => {
            eprintln!("{summary}");
            if replay_host::run::summary_diff_count(&summary).unwrap_or(0) > 0 {
                std::process::exit(3);
            }
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("{}", e.msg);
            std::process::exit(3);
        }
    }
}
