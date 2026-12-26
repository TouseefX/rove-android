use crate::enums::constant_number_parse_result::ConstantNumberParseResult;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

#[allow(non_snake_case)]
pub fn parse_integer_64(result: &mut i64, data: &str, base: i32) -> ConstantNumberParseResult {
    LUAU_ASSERT!(base == 2 || base == 10 || base == 16);

    // Upstream calls `strtoll`/`strtoull`, which parse the *leading* numeric part
    // and hand back a pointer to the first character they did not consume; the
    // caller then requires that character to be `'i'` followed by `'\0'`.
    // `from_str_radix` instead requires the WHOLE string to be digits, so the
    // `'i'` suffix has to be removed before it is called — and the hex `0x`
    // prefix has to be stripped too, because `from_str_radix` rejects the `'x'`
    // that `strtoull` treats as part of the prefix.
    //
    // The 32-bit sibling `parse_integer` already carries exactly this fix (and a
    // comment explaining it); this function never received it, so every hex and
    // binary integer literal reported "Malformed integer" — `0xf_fi` in
    // integers.luau:11 was the first to be hit.
    let (digits, negative) = match data.as_bytes().first() {
        Some(b'-') => (&data[1..], true),
        _ => (data, false),
    };

    // Reject anything that is not "digits, then 'i', then end".
    let Some(num_str) = digits.strip_suffix('i') else {
        return ConstantNumberParseResult::Malformed;
    };
    if num_str.is_empty() {
        return ConstantNumberParseResult::Malformed;
    }

    // Base 2 arrives already stripped of its "0b" by the caller; base 16 still
    // carries "0x" because upstream relies on `strtoull` to consume it.
    let digits = if base == 16 && (num_str.starts_with("0x") || num_str.starts_with("0X")) {
        &num_str[2..]
    } else {
        num_str
    };

    if digits.is_empty() {
        return ConstantNumberParseResult::Malformed;
    }

    // Upstream's `strtoull` stops at the first character that is invalid for the
    // base and the caller's `*end != 'i'` check then reports Malformed. Rust's
    // `from_str_radix` would instead surface PosOverflow for a long run of valid
    // digits followed by junk, masking the trailing character; validating the
    // digits up front keeps the two orders of reporting identical.
    if !digits.bytes().all(|b| (b as char).is_digit(base as u32)) {
        return ConstantNumberParseResult::Malformed;
    }

    if base == 10 {
        // `strtoll` parses a signed value; the sign has to be re-attached because
        // it was stripped above along with the suffix.
        let signed = if negative {
            format!("-{}", digits)
        } else {
            digits.to_string()
        };
        return match i64::from_str_radix(&signed, 10) {
            Ok(val) => {
                *result = val;
                ConstantNumberParseResult::Ok
            }
            Err(e) => {
                if e.kind() == &core::num::IntErrorKind::PosOverflow
                    || e.kind() == &core::num::IntErrorKind::NegOverflow
                {
                    ConstantNumberParseResult::IntOverflow
                } else {
                    ConstantNumberParseResult::Malformed
                }
            }
        };
    }

    // Hex and binary literals represent bit patterns covering the full uint64
    // range, so they are parsed unsigned and reinterpreted.
    match u64::from_str_radix(digits, base as u32) {
        Ok(u) => {
            *result = u as i64;
            ConstantNumberParseResult::Ok
        }
        Err(e) => {
            if e.kind() == &core::num::IntErrorKind::PosOverflow {
                if base == 2 {
                    ConstantNumberParseResult::BinOverflow
                } else {
                    ConstantNumberParseResult::HexOverflow
                }
            } else {
                ConstantNumberParseResult::Malformed
            }
        }
    }
}
