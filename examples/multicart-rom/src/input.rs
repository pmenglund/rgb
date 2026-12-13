// The direction and button rows of JOYP form the low and high nibbles.
pub fn advance(index: usize, previous: u8, current: u8, count: usize) -> (usize, bool) {
    if previous != 0 {
        return (index, false);
    }
    match current {
        4 => (if index == 0 { count - 1 } else { index - 1 }, false),
        8 => (if index + 1 == count { 0 } else { index + 1 }, false),
        16 | 128 => (index, true),
        _ => (index, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_action_per_neutral_edge() {
        for count in [2, 3] {
            for index in 0..count {
                for current in 0..=255 {
                    let expected = match current {
                        4 => ((index + count - 1) % count, false),
                        8 => ((index + 1) % count, false),
                        16 | 128 => (index, true),
                        _ => (index, false),
                    };
                    assert_eq!(advance(index, 0, current, count), expected);
                    for previous in [4, 8, 16, 128, 255] {
                        assert_eq!(advance(index, previous, current, count), (index, false));
                    }
                }
            }
        }
    }
}
