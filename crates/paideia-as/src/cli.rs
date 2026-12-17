//! Command-line argument parsing for `paideia-as`.
//!
//! Subcommands are split across sibling modules (`cmd_*.rs`); this file
//! only defines the clap `Cli` and `Cmd` enums.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Guidance text for the 8 output selections. Used both in `--help` epilog and
/// error messages when output selection is required but missing.
pub const OUTPUT_SELECTION_GUIDANCE: &str = "Output selection is required. Choose one of:\n  --target uefi-x86_64          UEFI firmware / bootloader (PE32+)\n  --target elf-kernel-x86_64    Kernel-mode ELF64 object\n  --target elf-user-x86_64      User-mode ELF64 object\n  --target pax-x86_64           PaideiaOS native (PAX)\n  --emit   elf64                Raw ELF64 emitter\n  --emit   pe-coff              Raw PE/COFF emitter\n  --emit   pax                  Raw PAX emitter\n  --emit   placeholder          Front-end smoke artifact";

/// Output format for test results.
#[derive(Copy, Clone, Debug, Eq, PartialEq, clap::ValueEnum)]
pub enum OutputFormat {
    /// Human-readable summary (default).
    Human,
    /// JSON newline-delimited events.
    Json,
    /// TAP 13 format.
    Tap,
}

/// Target triplet for `--target` shortcut.
#[derive(Copy, Clone, Debug, Eq, PartialEq, clap::ValueEnum)]
pub enum Target {
    /// UEFI x86-64 (PE32+/COFF output format)
    #[value(name = "uefi-x86_64")]
    UefiX86_64,
    /// ELF64 kernel object x86-64
    #[value(name = "elf-kernel-x86_64")]
    ElfKernelX86_64,
    /// ELF64 user object x86-64
    #[value(name = "elf-user-x86_64")]
    ElfUserX86_64,
    /// PAX (PaideiaOS Architectural Executable) x86-64
    #[value(name = "pax-x86_64")]
    PaxX86_64,
}

/// Top-level CLI shape for `paideia-as`.
#[derive(Parser)]
#[command(name = "paideia-as", version, about = "PaideiaOS custom assembler")]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Cmd,
}

/// Subcommand selection.
#[derive(Subcommand)]
pub enum Cmd {
    /// Compile `.pdx` files into an output artifact. Requires one of `--target`
    /// (triplet shortcut) or `--emit` (raw format selector) to specify output
    /// selection. Real ELF/PAX/PE emitters arrive at deliverable 8; Phase-1
    /// also supports `--emit placeholder` for smoke-test determinism.
    #[command(
        group = clap::ArgGroup::new("output_mode").required(true).args(["emit", "target"]),
        after_help = OUTPUT_SELECTION_GUIDANCE
    )]
    Build {
        /// Path to the input `.pdx` file.
        input: PathBuf,
        /// Output artifact path. When `--emit elf64` is passed, defaults
        /// to `<stem>.o` next to the input.
        #[arg(short = 'o', long = "output")]
        output: Option<PathBuf>,
        /// Output format. Supported values: `placeholder` (front-end smoke artifact),
        /// `elf64` (raw ELF64 emitter), `pax` (raw PAX emitter), `pe-coff` (raw PE/COFF emitter).
        #[arg(long = "emit", conflicts_with = "target")]
        emit: Option<String>,
        /// Target triplet shortcut for output format.
        #[arg(long = "target", value_enum, conflicts_with = "emit")]
        target: Option<Target>,
        /// Optimization level (0=off, 1+=enabled). Level 1 runs peephole, instruction scheduling, etc.
        #[arg(short = 'O', long = "optimize", default_value = "0")]
        optimize: u32,
        /// Phase-5 behaviour: warn on encoder failure and drop instruction instead of exiting.
        /// Default (Phase-6+): encoder failures abort the build with exit 2.
        #[arg(long)]
        encoder_warn: bool,
        /// Accepted for compatibility: strict binding is the default since v0.43.0.
        #[arg(long, hide = true)]
        strict_binding: bool,
        /// ELF64: bind every data `let` STB_WEAK (the pre-v0.43.0 default) instead of private LOCAL, `pub` GLOBAL.
        #[arg(long, conflicts_with = "strict_binding")]
        weak_binding: bool,
        /// Write SARIF 2.1.0 diagnostic output to the specified file.
        #[arg(long = "sarif", value_name = "PATH")]
        sarif: Option<PathBuf>,
    },
    /// Type-check without emitting object files. Phase-1: lex + parse +
    /// lower; the type checker is a stub.
    Check {
        /// Path to the input `.pdx` file.
        input: PathBuf,
        /// Print the IR pretty-printed dump to stdout after lowering.
        #[arg(long)]
        dump_ir: bool,
        /// Write SARIF 2.1.0 diagnostic output to the specified file.
        #[arg(long = "sarif", value_name = "PATH")]
        sarif: Option<PathBuf>,
        /// Suppress the success summary line (`checked 1 file, 0 errors, ...`).
        /// #1265: default is to print a summary so users can tell success
        /// from a silent no-op; scripts that don't want it pass `-q`.
        #[arg(short = 'q', long)]
        quiet: bool,
    },
    /// Run linearity / effect / opt-pass linters.
    #[command(hide = true)]
    Lint { inputs: Vec<String> },
    /// Emit a specific format.
    #[command(hide = true)]
    Emit { format: String, inputs: Vec<String> },
    /// Print the unsafe-block audit catalog.
    #[command(hide = true)]
    Audit { inputs: Vec<String> },
    /// Generate reference documentation from inline annotations.
    Doc { inputs: Vec<String> },
    /// Lex, parse, and pretty-print the AST for one `.pdx` file.
    DumpAst {
        /// Path to the input `.pdx` file.
        input: PathBuf,
    },
    /// Discover and run tests in `.pdx` files.
    Test {
        /// Paths to scan for tests. If not provided, scans `tests/` and `src/`.
        #[arg(value_name = "PATHS")]
        paths: Vec<PathBuf>,
        /// Filter tests by regex pattern.
        #[arg(long)]
        filter: Option<String>,
        /// List discovered tests without running them.
        #[arg(long)]
        list: bool,
        /// Output format for test results.
        #[arg(long, value_enum, default_value = "human")]
        format: OutputFormat,
    },
    /// Format source code.
    ///
    /// Positional args may be literal file paths or shell-style globs
    /// (e.g. `src/**/*.pdx`). With no positional args and no `--stdin`,
    /// the formatter discovers the nearest ancestor workspace (marker:
    /// `.pdxfmt` first, then `Cargo.toml`) and formats every `.pdx`
    /// file under `src/` and `tests/`.
    Fmt {
        /// Paths or glob patterns matching input `.pdx` files. Omit to
        /// read from stdin (`--stdin`) or fall back to workspace default.
        inputs: Vec<String>,
        /// Read from stdin instead of a file.
        #[arg(long, conflicts_with = "inputs")]
        stdin: bool,
        /// Check mode: exit with status 1 if formatting would change any file.
        #[arg(long, conflicts_with_all = ["diff", "list_different"])]
        check: bool,
        /// Diff mode: display unified diff to stdout; exit 1 if formatting would change any file.
        #[arg(long, conflicts_with_all = ["check", "list_different"])]
        diff: bool,
        /// List-different mode: print paths of files that would be
        /// reformatted (one per line) to stdout. Exits 0 regardless
        /// of whether any file would change — ideal for script
        /// pipelines (`paideia-as fmt --list-different | xargs ...`).
        #[arg(long = "list-different", conflicts_with_all = ["check", "diff"])]
        list_different: bool,
    },
}
