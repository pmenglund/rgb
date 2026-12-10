//! Allocation-free publication into two fixed work RAM slots.
#![no_std]

/// Publish all bytes of one complete observation. Alternate slots on every
/// update, including when the contents are unchanged.
///
/// # Safety
/// The caller owns the initialized selector and two adjacent slots of N bytes each at
/// `base` for the duration of the call. There must be only one writer and
/// no concurrent Rust references to the storage.
#[inline(always)]
pub unsafe fn publish<const N: usize>(base: *mut u8, bytes: [u8; N]) {
    assert!(N > 0 && N <= 255);
    // A game may skip a publication or reset its update counter.
    // The selector, initialized to zero, is the sole source of slot identity.
    let slot = u8::from(unsafe { base.read_volatile() } == 0xa0);
    // The external observer treats only the final byte store as a commit.
    unsafe {
        base.add(1 + usize::from(slot) * N)
            .cast::<[u8; N]>()
            .write_volatile(bytes);
        base.write_volatile(0xa0 | slot);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wraps_without_overwriting_the_previous_slot() {
        let mut region = [0u8; 7];
        for (n, selector) in [(65535u16, 0xa0), (0, 0xa1), (2, 0xa0)] {
            let [lo, hi] = n.to_le_bytes();
            // The test owns the selector and both three-byte slots.
            unsafe {
                super::publish(region.as_mut_ptr(), [lo, hi, 7]);
            }
            assert_eq!(region[0], selector);
        }
        assert_eq!(region, [0xa0, 2, 0, 7, 0, 0, 7]);
    }
}
