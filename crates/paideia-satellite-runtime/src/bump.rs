//! Bump allocator over a static pool. Its own file so a host test can
//! `#[path]`-include it: the crate is `no_std` with a panic handler.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

/// 4 MiB. Bounds one Argon2id call's `m_cost` (KiB) to less than 4096.
pub const BUMP_POOL_BYTES: usize = 4 * 1024 * 1024;

/// The pool itself. `UnsafeCell` because `GlobalAlloc::alloc` needs
/// a `*mut u8` view on interior bytes even though the outer wrapper
/// is `Sync` (via `AtomicUsize` on the offset). Aligned to 4096 so
/// large-align allocation requests can be satisfied at the low end
/// without wasting page-worth of prefix padding.
#[repr(align(4096))]
struct BumpPool(UnsafeCell<[u8; BUMP_POOL_BYTES]>);

// SAFETY: interior access is mediated by `AtomicUsize`-serialized
// offset arithmetic in `BumpAllocator::alloc`; concurrent callers
// see distinct non-overlapping slices of the pool.
unsafe impl Sync for BumpPool {}

static POOL: BumpPool = BumpPool(UnsafeCell::new([0u8; BUMP_POOL_BYTES]));

/// Zero-sized ZST — the allocator's state is entirely in the two
/// `static`s above (`POOL` for the byte pool, `NEXT_OFFSET` for the
/// bump cursor). Keeps the `#[global_allocator]` binding shape
/// canonical: `static NAME: TypeName = TypeName;`.
pub struct BumpAllocator;

pub static NEXT_OFFSET: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        let align = layout.align();

        // Bump cursor forward, honouring the layout's alignment. Loop
        // on `compare_exchange_weak` so concurrent callers each end
        // up with a distinct, non-overlapping slice.
        let mut current = NEXT_OFFSET.load(Ordering::Relaxed);
        loop {
            // Round `current` up to `align`. `align` is always a
            // power of two per the `Layout` invariant, so the
            // `(align - 1)` mask is well-defined.
            let aligned = current
                .checked_add(align - 1)
                .map(|v| v & !(align - 1));
            let Some(aligned) = aligned else {
                return core::ptr::null_mut();
            };
            let Some(new_offset) = aligned.checked_add(size) else {
                return core::ptr::null_mut();
            };
            if new_offset > BUMP_POOL_BYTES {
                return core::ptr::null_mut();
            }
            match NEXT_OFFSET.compare_exchange_weak(
                current,
                new_offset,
                Ordering::Acquire,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    // SAFETY: `aligned` is < `BUMP_POOL_BYTES` per
                    // the bounds check above, so the pointer is
                    // inside `POOL`. `aligned + size` is also within
                    // bounds per `new_offset <= BUMP_POOL_BYTES`.
                    // The returned pointer is aligned to `align` per
                    // the mask above.
                    let base = POOL.0.get() as *mut u8;
                    return unsafe { base.add(aligned) };
                }
                Err(observed) => {
                    current = observed;
                    // retry with the updated cursor
                }
            }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // Roll the cursor back only if this block ends at it: no live
        // block can then lie above `start`, so the CAS is the whole
        // proof. Anything else stays leaked.
        let start = ptr as usize - POOL.0.get() as usize;
        let _ = NEXT_OFFSET.compare_exchange(
            start + layout.size(),
            start,
            Ordering::Release,
            Ordering::Relaxed,
        );
    }
}

