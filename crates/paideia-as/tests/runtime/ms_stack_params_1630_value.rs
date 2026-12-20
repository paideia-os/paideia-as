//! #1630: an `@abi("ms")` function bound only its four register parameters; the fifth read rcx.
use super::harness::run_with_driver;

/// Calls every `ms_*` function with arguments 1..=8. Exit 42 when each returns its own;
/// otherwise the number of the first one that did not.
const DRIVER: &str = r#"
typedef unsigned long long u64;
#define MS __attribute__((ms_abi))
#define DECL(n) extern u64 MS n(u64, u64, u64, u64, u64, u64, u64, u64);
DECL(ms_a) DECL(ms_b) DECL(ms_c) DECL(ms_d) DECL(ms_e) DECL(ms_f) DECL(ms_g) DECL(ms_h)
DECL(ms_f_plus_h)
int main(void) {
    u64 (MS *pick[8])(u64, u64, u64, u64, u64, u64, u64, u64) =
        { ms_a, ms_b, ms_c, ms_d, ms_e, ms_f, ms_g, ms_h };
    for (int i = 0; i < 8; i++)
        if (pick[i](1, 2, 3, 4, 5, 6, 7, 8) != (u64)(i + 1)) return i + 1;
    if (ms_f_plus_h(1, 2, 3, 4, 5, 6, 7, 8) != 14) return 9;
    return 42;
}
"#;

#[test]
fn ms_function_reads_every_parameter() {
    run_with_driver("ms_stack_params_1630.pdx", DRIVER, 42);
}
