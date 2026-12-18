//! Straight-line rsp tracker over a function's machine code, for asserting
//! call-site alignment (paideia-as#1625). It decodes only the forms the call
//! emitters produce and panics on anything else, so a new form fails loudly
//! instead of being skipped.

/// Bytes pushed since entry (the return address excluded) at each CALL.
pub fn call_offsets(code: &[u8]) -> Vec<i64> {
    let mut calls = Vec::new();
    let (mut off, mut frame): (i64, Option<i64>) = (0, None);
    let mut i = 0;
    while i < code.len() {
        let start = i;
        let rex = if (0x40..=0x4F).contains(&code[i]) {
            i += 1;
            code[start]
        } else {
            0
        };
        let (w, r, b) = (rex & 8 != 0, rex & 4 != 0, rex & 1 != 0);
        let op = code[i];
        i += 1;
        let modrm = |at: usize| {
            let m = code[at];
            (m >> 6, (m >> 3) & 7, m & 7)
        };
        // Destination is rsp itself (register form, no REX.B).
        let rm_is_rsp = |at: usize| {
            let (md, _, rm) = modrm(at);
            md == 3 && rm == 4 && !b
        };
        match op {
            0x50..=0x57 => off += 8,
            0x58..=0x5F => {
                assert!(op != 0x5C || b, "pop rsp at {start:#x}");
                off -= 8;
            }
            0x89 => {
                let (md, reg, rm) = modrm(i);
                if md == 3 && !r && !b && reg == 4 && rm == 5 {
                    frame = Some(off); // mov rbp, rsp
                } else if rm_is_rsp(i) {
                    assert!(reg == 5 && !r, "unknown write to rsp at {start:#x}");
                    off = frame.expect("mov rsp, rbp without a frame"); // mov rsp, rbp
                }
                i += modrm_len(code, i);
            }
            0x8B | 0x8D | 0x01 | 0x03 | 0x09 | 0x0B | 0x21 | 0x23 | 0x29 | 0x2B | 0x31 | 0x33
            | 0x39 | 0x3B | 0x85 => {
                let (_, reg, _) = modrm(i);
                let reg_is_rsp = reg == 4 && !r;
                let writes_reg = matches!(op, 0x8B | 0x8D | 0x03 | 0x0B | 0x23 | 0x2B | 0x33);
                let writes_rm = matches!(op, 0x01 | 0x09 | 0x21 | 0x29 | 0x31);
                let to_rsp = (writes_reg && reg_is_rsp) || (writes_rm && rm_is_rsp(i));
                assert!(!to_rsp, "unknown write to rsp at {start:#x}");
                i += modrm_len(code, i);
            }
            0x81 | 0x83 => {
                let (_, ext, _) = modrm(i);
                let to_rsp = rm_is_rsp(i);
                i += modrm_len(code, i);
                let imm = if op == 0x83 {
                    i64::from(code[i] as i8)
                } else {
                    i64::from(i32::from_le_bytes(code[i..i + 4].try_into().unwrap()))
                };
                i += if op == 0x83 { 1 } else { 4 };
                if to_rsp {
                    match ext {
                        0 => off -= imm, // add rsp
                        5 => off += imm, // sub rsp
                        7 => {}          // cmp rsp
                        _ => panic!("unknown write to rsp at {start:#x}"),
                    }
                }
            }
            0xC7 => {
                assert!(!rm_is_rsp(i), "mov rsp, imm at {start:#x}");
                i += modrm_len(code, i) + 4;
            }
            0xB8..=0xBF => {
                assert!(op != 0xBC || b, "mov rsp, imm at {start:#x}");
                i += if w { 8 } else { 4 };
            }
            0xE8 => {
                calls.push(off);
                i += 4;
            }
            0xFF => {
                let (_, ext, _) = modrm(i);
                assert_eq!(ext, 2, "only `call r/m64` is decoded at {start:#x}");
                calls.push(off);
                i += modrm_len(code, i);
            }
            0xC3 => break,
            _ => panic!("rsp_walk: undecoded opcode {op:#04x} at {start:#x}"),
        }
    }
    calls
}

/// ModRM + SIB + displacement length starting at `at`.
fn modrm_len(code: &[u8], at: usize) -> usize {
    let m = code[at];
    let (md, rm) = (m >> 6, m & 7);
    let mut n = 1;
    if md != 3 && rm == 4 {
        n += 1;
        if md == 0 && code[at + 1] & 7 == 5 {
            n += 4;
        }
    }
    n + match (md, rm) {
        (0, 5) => 4,
        (1, _) => 1,
        (2, _) => 4,
        _ => 0,
    }
}
