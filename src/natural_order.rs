//! The natural order of PHP — `natsort()` and the `strnatcmp()` it compares with (`ext/standard/strnatcmp.c`): the
//! order the chunks of a file are put end to end in, `part10` after `part9`. Byte by byte, as PHP compares: a run of
//! digits is compared as a number (the longest wins, then the greatest), as a fraction when one of the two starts
//! with a zero (the first different digit wins); the whitespace before a character is skipped, the zeros a name
//! starts with too.

use std::cmp::Ordering;

/// Sorts names as `natsort()` of PHP sorts them: two names the natural order does not tell apart (`part2` and
/// `part 2`) stay in the order they came in.
pub fn natsort(names: &mut [String]) {
    names.sort_by(|left, right| strnatcmp(left.as_bytes(), right.as_bytes()));
}

/// `strnatcmp()` of PHP.
fn strnatcmp(left: &[u8], right: &[u8]) -> Ordering {
    if left.is_empty() == true || right.is_empty() == true {
        left.len().cmp(&right.len())
    } else {
        compare(left, right)
    }
}

/// The byte at a position; past the end, the NUL that ends a string of C.
fn byte_at(bytes: &[u8], position: usize) -> u8 {
    bytes.get(position).copied().unwrap_or(0)
}

fn is_digit_at(bytes: &[u8], position: usize) -> bool {
    bytes.get(position).is_some_and(|byte| byte.is_ascii_digit())
}

/// `isspace()` of C.
fn is_space_at(bytes: &[u8], position: usize) -> bool {
    matches!(byte_at(bytes, position), b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn compare(left: &[u8], right: &[u8]) -> Ordering {
    let mut left_position = 0;
    let mut right_position = 0;
    let mut is_leading = true;
    let mut result = None;

    while result.is_none() == true {
        // Skip over leading zeros.
        while is_leading == true && byte_at(left, left_position) == b'0' && is_digit_at(left, left_position + 1) == true
        {
            left_position += 1;
        }

        while is_leading == true
            && byte_at(right, right_position) == b'0'
            && is_digit_at(right, right_position + 1) == true
        {
            right_position += 1;
        }

        is_leading = false;

        // Skip consecutive whitespace.
        while is_space_at(left, left_position) == true {
            left_position += 1;
        }

        while is_space_at(right, right_position) == true {
            right_position += 1;
        }

        // Process run of digits.
        if is_digit_at(left, left_position) == true && is_digit_at(right, right_position) == true {
            let is_fractional = left[left_position] == b'0' || right[right_position] == b'0';
            let digits = if is_fractional == true {
                compare_left(left, &mut left_position, right, &mut right_position)
            } else {
                compare_right(left, &mut left_position, right, &mut right_position)
            };

            if digits != Ordering::Equal {
                result = Some(digits);
            } else if left_position == left.len() && right_position == right.len() {
                // End of the strings.
                result = Some(Ordering::Equal);
            } else if left_position == left.len() {
                result = Some(Ordering::Less);
            } else if right_position == right.len() {
                result = Some(Ordering::Greater);
            }
        }

        // Keep on comparing from the current point.
        if result.is_none() == true {
            let left_byte = byte_at(left, left_position);
            let right_byte = byte_at(right, right_position);

            left_position += 1;
            right_position += 1;

            if left_byte != right_byte {
                result = Some(left_byte.cmp(&right_byte));
            } else if left_position >= left.len() && right_position >= right.len() {
                // The strings compare the same.
                result = Some(Ordering::Equal);
            } else if left_position >= left.len() {
                result = Some(Ordering::Less);
            } else if right_position >= right.len() {
                result = Some(Ordering::Greater);
            }
        }
    }

    result.unwrap_or(Ordering::Equal)
}

/// Two right-aligned numbers: the longest run of digits wins; that aside, the greatest value wins, and it is known
/// only once both runs are read to their end — remembered in `bias` meanwhile.
fn compare_right(left: &[u8], left_position: &mut usize, right: &[u8], right_position: &mut usize) -> Ordering {
    let mut bias = Ordering::Equal;
    let mut result = None;

    while result.is_none() == true {
        let is_left_digit = is_digit_at(left, *left_position);
        let is_right_digit = is_digit_at(right, *right_position);

        if is_left_digit == false && is_right_digit == false {
            result = Some(bias);
        } else if is_left_digit == false {
            result = Some(Ordering::Less);
        } else if is_right_digit == false {
            result = Some(Ordering::Greater);
        } else {
            if bias == Ordering::Equal {
                bias = left[*left_position].cmp(&right[*right_position]);
            }

            *left_position += 1;
            *right_position += 1;
        }
    }

    result.unwrap_or(bias)
}

/// Two left-aligned numbers: the first to have a different digit wins.
fn compare_left(left: &[u8], left_position: &mut usize, right: &[u8], right_position: &mut usize) -> Ordering {
    let mut result = None;

    while result.is_none() == true {
        let is_left_digit = is_digit_at(left, *left_position);
        let is_right_digit = is_digit_at(right, *right_position);

        if is_left_digit == false && is_right_digit == false {
            result = Some(Ordering::Equal);
        } else if is_left_digit == false {
            result = Some(Ordering::Less);
        } else if is_right_digit == false {
            result = Some(Ordering::Greater);
        } else if left[*left_position] != right[*right_position] {
            result = Some(left[*left_position].cmp(&right[*right_position]));
        } else {
            *left_position += 1;
            *right_position += 1;
        }
    }

    result.unwrap_or(Ordering::Equal)
}
