//! Streamlined Rust CLI replacing `tools/*.py` gates and checks.
//! Usage:
//!   dick-cli accept   (runs all 5 streamlined gates -> ALL_BLOCKS_OK)
//!   dick-cli env      (prints version.json & workspace info)

mod gates;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("accept");

    match cmd {
        "accept" | "gate" | "audit" => {
            let outcomes = gates::run_all_gates();
            let mut failed = false;
            for g in &outcomes {
                let tag = if g.ok { "PASS" } else { "FAIL" };
                println!("[{tag}] {:<12} {}", g.name, g.detail);
                if !g.ok {
                    failed = true;
                }
            }
            if failed {
                std::process::exit(1);
            }
            println!("ALL_BLOCKS_OK gates={}", outcomes.len());
        }
        "env" => {
            let ver = std::fs::read_to_string("version.json").unwrap_or_else(|_| "unknown".into());
            println!("DICK Rust CLI | version.json={}", ver.trim());
        }
        other => {
            eprintln!("Unknown command: {other}. Use: accept | gate | audit | env");
            std::process::exit(2);
        }
    }
}
