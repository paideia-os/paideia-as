//! #1665: arms after a guard read a stack-form scrutinee through registers the guard clobbered.
use super::harness::run_with_driver;

/// Exit 42 when every call returns its expected value; otherwise the number of the first that did not.
const DRIVER: &str = r#"
typedef unsigned long long u64;
extern u64 guarded(u64, u64, u64, u64, u64, u64);
extern u64 after_guard(u64, u64);
int main(void) {
    if (guarded(1, 2, 3, 4, 5, 6) != 1 + 2 + 4 + 5 + 6 + 1000) return 1;
    if (guarded(600, 500, 3, 4, 5, 6) != 600 + 500 + 4 + 5 + 6) return 2;
    if (after_guard(1, 2) != 3) return 3;
    if (after_guard(2, 1) != 1) return 4;
    return 42;
}
"#;

#[test]
fn arms_after_a_guard_reload_the_scrutinee() {
    run_with_driver("enum_guard_1665.pdx", DRIVER, 42);
}
