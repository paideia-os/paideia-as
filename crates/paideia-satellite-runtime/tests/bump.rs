//! The bump allocator's top-only reclaim never frees a live block (paideia-as#1626).

#[path = "../src/bump.rs"]
#[allow(dead_code)]
mod bump;

use bump::{BUMP_POOL_BYTES, BumpAllocator, NEXT_OFFSET};
use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::Ordering;

/// One test at a time: the pool and cursor are process-global.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn cursor() -> usize {
    NEXT_OFFSET.load(Ordering::SeqCst)
}

#[test]
fn only_the_topmost_block_is_reclaimed() {
    let _g = LOCK.lock().unwrap();
    let a = BumpAllocator;
    let l = |n, al| Layout::from_size_align(n, al).unwrap();
    unsafe {
        let x = a.alloc(l(100, 8));
        let y = a.alloc(l(200, 16));
        let before_z = cursor();
        let z = a.alloc(l(50, 1));
        let top = cursor();
        // Freeing an older block must not move the cursor.
        a.dealloc(x, l(100, 8));
        assert_eq!(cursor(), top, "older free moved the cursor");
        a.dealloc(y, l(200, 16));
        assert_eq!(cursor(), top, "older free moved the cursor");
        // z is on top: its free rolls back to z's start, not into y or x.
        a.dealloc(z, l(50, 1));
        assert_eq!(cursor(), before_z);
        let again = a.alloc(l(50, 1));
        assert_eq!(again, z, "freed top block is reused");
        a.dealloc(again, l(50, 1));
    }
}

#[test]
fn live_blocks_survive_random_interleaving() {
    let _g = LOCK.lock().unwrap();
    let a = BumpAllocator;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    // (ptr, layout, fill byte)
    let mut live: Vec<(*mut u8, Layout, u8)> = Vec::new();
    for step in 0..20_000u32 {
        let r = rnd();
        if live.len() < 64 && (live.is_empty() || r % 3 != 0) {
            let size = (rnd() % 64) as usize; // includes 0
            let align = 1usize << (rnd() % 7);
            let layout = Layout::from_size_align(size, align).unwrap();
            let p = unsafe { a.alloc(layout) };
            assert!(!p.is_null(), "pool exhausted at step {step}");
            assert_eq!(p as usize % align, 0);
            let fill = (step % 251) as u8 + 1;
            unsafe { core::ptr::write_bytes(p, fill, size) };
            live.push((p, layout, fill));
        } else {
            // Free a random live block: top, bottom or middle.
            let i = (rnd() as usize) % live.len();
            let (p, layout, fill) = live.swap_remove(i);
            let s = unsafe { core::slice::from_raw_parts(p, layout.size()) };
            assert!(s.iter().all(|&b| b == fill), "block corrupted before free");
            unsafe { a.dealloc(p, layout) };
        }
        // Every live block must still hold its fill and never overlap another.
        if step % 997 == 0 {
            for &(p, layout, fill) in &live {
                let s = unsafe { core::slice::from_raw_parts(p, layout.size()) };
                assert!(s.iter().all(|&b| b == fill), "live block corrupted at step {step}");
            }
            let mut ranges: Vec<(usize, usize)> = live.iter().map(|&(p, l, _)| (p as usize, p as usize + l.size())).collect();
            ranges.sort();
            for w in ranges.windows(2) {
                assert!(w[0].1 <= w[1].0 || w[0].0 == w[0].1 || w[1].0 == w[1].1, "overlap {w:?}");
            }
        }
        assert!(cursor() <= BUMP_POOL_BYTES);
    }
    for (p, layout, _) in live.drain(..) {
        unsafe { a.dealloc(p, layout) };
    }
}

/// A repeated alloc/free of one layout is stable: alignment padding is leaked at most once.
#[test]
fn repeated_alloc_free_does_not_grow() {
    let _g = LOCK.lock().unwrap();
    let a = BumpAllocator;
    let l = Layout::from_size_align(1024 * 1000, 64).unwrap();
    unsafe { a.dealloc(a.alloc(l), l) };
    let c = cursor();
    for _ in 0..20 {
        unsafe { a.dealloc(a.alloc(l), l) };
        assert_eq!(cursor(), c);
    }
}
