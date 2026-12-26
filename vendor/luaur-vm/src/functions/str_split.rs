use crate::functions::lua_createtable::lua_createtable;
use crate::functions::lua_l_checklstring::lua_l_checklstring;
use crate::functions::lua_l_optlstring::lua_l_optlstring;
use crate::functions::lua_pushinteger::lua_pushinteger;
use crate::functions::lua_pushlstring::lua_pushlstring;
use crate::functions::lua_rawseti::lua_rawseti;
use crate::functions::lua_settable::lua_settable;
use crate::type_aliases::lua_state::lua_State;
use core::ffi::{c_char, c_int};
use luaur_common::FFlag;

#[export_name = "luaur_str_split"]
pub unsafe fn str_split(l: *mut lua_State) -> c_int {
    extern "C" {
        fn memcmp(s1: *const core::ffi::c_void, s2: *const core::ffi::c_void, n: usize) -> c_int;
    }

    let mut haystack_len: usize = 0;
    let haystack = lua_l_checklstring(l, 1, &mut haystack_len);
    let mut needle_len: usize = 0;
    let needle = lua_l_optlstring(l, 2, c",".as_ptr() as *const c_char, &mut needle_len);

    // Upstream release/745 (#2981). The fast paths size the result table up
    // front and use memchr/rawseti, which matters because a split result is
    // usually consumed as an array.
    if FFlag::LuauOptimizeStringSplit.get() {
        let end = haystack.add(haystack_len);
        let mut span_start = haystack;
        let mut num_matches = 0;

        if needle_len == 0 {
            // An empty separator splits the string into individual characters,
            // so the result size is known up front.
            lua_createtable(l, haystack_len as c_int, 0);

            let mut iter = haystack;
            while iter < end {
                lua_pushlstring(l, iter, 1);
                num_matches += 1;
                lua_rawseti(l, -2, num_matches);
                iter = iter.add(1);
            }

            return 1;
        } else if needle_len == 1 {
            // Every occurrence of a single character separator is a split, so
            // the result table can be allocated at its final size.
            let sep = *needle as c_char;

            let mut count: c_int = 1;
            let bytes = core::slice::from_raw_parts(haystack as *const u8, haystack_len);
            for &b in bytes.iter() {
                if b == sep as u8 {
                    count += 1;
                }
            }

            lua_createtable(l, count, 0);

            let mut iter = haystack;
            while iter < end {
                let remaining =
                    core::slice::from_raw_parts(iter as *const u8, end.offset_from(iter) as usize);
                let found = match remaining.iter().position(|&b| b == sep as u8) {
                    Some(idx) => iter.add(idx),
                    None => core::ptr::null(),
                };
                if found.is_null() {
                    break;
                }

                lua_pushlstring(l, span_start, found.offset_from(span_start) as usize);
                num_matches += 1;
                lua_rawseti(l, -2, num_matches);

                span_start = found.add(1);
                iter = span_start;
            }
        } else {
            lua_createtable(l, 0, 0);

            if needle_len <= haystack_len {
                // Don't iterate the last needleLen - 1 bytes of the string -
                // they are impossible to be splits and would let us memcmp past
                // the end of the buffer.
                let last = end.sub(needle_len);
                let needle_bytes = core::slice::from_raw_parts(needle as *const u8, needle_len);

                let mut iter = haystack;
                while iter <= last {
                    // The first and last characters are checked inline to avoid
                    // a memcmp call at most positions.
                    let head = *iter as u8;
                    let tail = *iter.add(needle_len - 1) as u8;
                    if head == needle_bytes[0] && tail == needle_bytes[needle_len - 1] {
                        let candidate = core::slice::from_raw_parts(iter as *const u8, needle_len);
                        if candidate == needle_bytes {
                            lua_pushlstring(l, span_start, iter.offset_from(span_start) as usize);
                            num_matches += 1;
                            lua_rawseti(l, -2, num_matches);

                            span_start = iter.add(needle_len);
                            iter = span_start;
                            continue;
                        }
                    }
                    iter = iter.add(1);
                }
            }
        }

        lua_pushlstring(l, span_start, end.offset_from(span_start) as usize);
        num_matches += 1;
        lua_rawseti(l, -2, num_matches);

        return 1;
    }

    let begin = haystack;
    let end = haystack.add(haystack_len);
    let mut span_start = begin;
    let mut num_matches = 0;

    lua_createtable(l, 0, 0);

    let mut iter = begin;
    if needle_len == 0 {
        iter = iter.add(1);
    }

    // Don't iterate the last needleLen - 1 bytes of the string - they are
    // impossible to be splits and would let us memcmp past the end of the
    // buffer.
    while iter <= end.offset(-(needle_len as isize)) {
        // Use of memcmp here instead of strncmp is so that we allow embedded
        // nulls to be used in either of the haystack or the needle strings.
        if memcmp(
            iter as *const core::ffi::c_void,
            needle as *const core::ffi::c_void,
            needle_len,
        ) == 0
        {
            num_matches += 1;
            lua_pushinteger(l, num_matches);
            lua_pushlstring(l, span_start, iter.offset_from(span_start) as usize);
            lua_settable(l, -3);

            span_start = iter.add(needle_len);
            if needle_len > 0 {
                iter = iter.add(needle_len - 1);
            }
        }
        iter = iter.add(1);
    }

    if needle_len > 0 {
        num_matches += 1;
        lua_pushinteger(l, num_matches);
        lua_pushlstring(l, span_start, end.offset_from(span_start) as usize);
        lua_settable(l, -3);
    }

    1
}
