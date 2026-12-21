use std::process::Command;

use super::driver_template;
use crate::common::fixture;
use crate::common::harness as build_harness;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg {
    Rdi,
    Rsi,
    Rdx,
    Rcx,
    R8,
    R9,
    Rax,
}

impl Reg {
    pub fn name(&self) -> &'static str {
        match self {
            Reg::Rdi => "rdi",
            Reg::Rsi => "rsi",
            Reg::Rdx => "rdx",
            Reg::Rcx => "rcx",
            Reg::R8 => "r8",
            Reg::R9 => "r9",
            Reg::Rax => "rax",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Poison {
    pub reg: Reg,
    pub value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetTy {
    I32,
    I64,
}

pub struct RuntimeCase<'a> {
    pub fixture_pdx: &'a str,
    pub entry: &'a str,
    pub ret_ty: RetTy,
    pub poison: &'a [Poison],
    pub expected: i64,
}

pub fn gcc_available() -> bool {
    Command::new("gcc")
        .arg("--version")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

pub fn run_and_verify(case: &RuntimeCase) {
    run_and_verify_with(case, &[]);
}

/// [`run_and_verify`] with extra `paideia-as build` arguments, such as `["-O", "1"]`.
pub fn run_and_verify_with(case: &RuntimeCase, build_args: &[&str]) {
    let driver_c = driver_template::synthesize_driver_c(case.entry, case.ret_ty, case.poison);
    run_with_driver_args(case.fixture_pdx, &driver_c, case.expected as i32, build_args);
}

/// Link the C program `driver_c` against the compiled fixture and check its exit code.
pub fn run_with_driver(fixture_pdx: &str, driver_c: &str, expected_code: i32) {
    run_with_driver_args(fixture_pdx, driver_c, expected_code, &[]);
}

fn run_with_driver_args(fixture_pdx: &str, driver_c: &str, expected_code: i32, build_args: &[&str]) {
    if !gcc_available() {
        println!("[runtime harness] skipping: gcc unavailable");
        return;
    }

    let fixture_path = fixture::build_emit(fixture_pdx);
    let scratch = (!build_args.is_empty()).then(|| fixture::ScratchDir::new("runtime"));
    let outcome = match &scratch {
        None => build_harness::run_build(&fixture_path),
        Some(dir) => {
            let opts = build_args.iter().fold(build_harness::BuildOpts::new(&fixture_path), |o, a| o.extra(*a));
            build_harness::run_build_with(opts.emit(build_harness::EmitFmt::Elf64).output(dir.artifact("out.o")))
        }
    };
    outcome.assert_ok();
    let artifact_path = outcome.artifact.as_ref().expect("artifact path should be set");
    let scratch_dir = artifact_path.parent().expect("artifact should have parent dir");

    let driver_c_path = scratch_dir.join("driver.c");
    std::fs::write(&driver_c_path, driver_c).expect("failed to write driver.c");

    let bin_path = scratch_dir.join("bin");
    let gcc_output = Command::new("gcc")
        .arg(&driver_c_path)
        .arg(artifact_path)
        .arg("-no-pie")
        .arg("-o")
        .arg(&bin_path)
        .output()
        .expect("failed to run gcc");
    if !gcc_output.status.success() {
        panic!(
            "gcc failed to link driver + fixture.\nFixture: {}\nDriver C:\n{}\nstderr:\n{}",
            fixture_pdx,
            driver_c,
            String::from_utf8_lossy(&gcc_output.stderr)
        );
    }

    let run_output = Command::new(&bin_path).output().expect("failed to run binary");
    let actual_code = run_output.status.code().expect("process should have exited normally");
    assert_eq!(
        actual_code, expected_code,
        "exit code of {fixture_pdx} under driver:\n{driver_c}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run_output.stdout),
        String::from_utf8_lossy(&run_output.stderr)
    );
}
