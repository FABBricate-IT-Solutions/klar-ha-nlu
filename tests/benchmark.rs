//! Honest 100% all-language Rust NLU benchmark gate.
//!
//! Every compiled language (`LangId::all()`) must achieve 100.0% (0 failures)
//! across all 22 NLU categories on the full 3-floor reference home and all
//! hand-authored natural gold sentences, with zero hidden failure ceilings.

use klar_nlu::eval::benchmark::{format_report, run_all, BenchmarkConfig};

#[test]
fn all_67_languages_achieve_100_percent_benchmark() {
    let report = run_all(&BenchmarkConfig::default()).expect("run all-language benchmark");
    assert_eq!(report.total_languages, 67, "expected all 67 compiled languages");
    let rendered = format_report(&report, true);
    assert!(report.is_perfect(), "{rendered}");
}
