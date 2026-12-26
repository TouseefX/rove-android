//! Node: `cxx:Function:Luau.VM:VM/src/lstrlib.cpp:831:str_gsub`
//!
//! `string.gsub` — global substitution. Repeatedly match the pattern against the
//! source (up to `max_s` times), append each replacement via `add_value` and the
//! intervening literal text, then push the result string and the substitution
//! count. Honors a leading `^` anchor (single attempt).

use crate::enums::lua_type::lua_Type;
use crate::functions::add_value::add_value;
use crate::functions::lua_l_addchar::lua_l_addchar;
use crate::functions::lua_l_addlstring::lua_l_addlstring;
use crate::functions::lua_l_buffinit::lua_l_buffinit;
use crate::functions::lua_l_checklstring::lua_l_checklstring;
use crate::functions::lua_l_optinteger::lua_l_optinteger;
use crate::functions::lua_l_pushresult::lua_l_pushresult;
use crate::functions::lua_pushinteger::lua_pushinteger;
use crate::functions::lua_tolstring::lua_tolstring;
use crate::functions::lua_type::lua_type;
use crate::functions::prepstate::prepstate;
use crate::functions::r#match::match_item;
use crate::functions::reprepstate::reprepstate;
use crate::macros::l_esc::L_ESC;
use crate::macros::lua_l_argexpected::luaL_argexpected;
use crate::records::lua_l_strbuf::LuaLStrbuf;
use crate::records::match_state::MatchState;
use crate::type_aliases::lua_state::lua_State;
use core::ffi::{c_char, c_int};
use luaur_common::FFlag;

/// Upstream `isliteralpattern` (VM/src/lstrlib.cpp, release/745).
///
/// A pattern with no special characters can only ever match its own text, so
/// `gsub` can use `memchr`/`memcmp` instead of the full matcher. `)` is not in
/// `SPECIALS` but is still an error in a pattern, so it must take the regular
/// path; `]` is deliberately omitted because a set always starts with `[`,
/// which is itself special.
unsafe fn is_literal_pattern(p: *const c_char, lp: usize) -> bool {
    let mut specials = [false; 256];
    for &c in b"^$*+?.([%-)" {
        specials[c as usize] = true;
    }

    for i in 0..lp {
        if specials[*p.add(i) as u8 as usize] {
            return false;
        }
    }

    true
}

/// Upstream `findliteral` (VM/src/lstrlib.cpp, release/745): first occurrence of
/// a non-empty literal in `[s, end)`.
unsafe fn find_literal(
    mut s: *const c_char,
    end: *const c_char,
    p: *const c_char,
    lp: usize,
) -> *const c_char {
    if (end.offset_from(s) as usize) < lp {
        return core::ptr::null();
    }

    let last = end.sub(lp);

    if lp == 1 {
        // Matches that immediately follow each other do not need a memchr call.
        if *s == *p {
            return s;
        }

        let hay = core::slice::from_raw_parts(s as *const u8, last.offset_from(s) as usize + 1);
        return match hay.iter().position(|&b| b == *p as u8) {
            Some(idx) => s.add(idx),
            None => core::ptr::null(),
        };
    }

    // The first and last characters are checked inline to avoid a memcmp call
    // at most positions.
    let needle = core::slice::from_raw_parts(p as *const u8, lp);
    while s <= last {
        let head = *s as u8;
        let tail = *s.add(lp - 1) as u8;
        if head == needle[0] && tail == needle[lp - 1] {
            let candidate = core::slice::from_raw_parts(s as *const u8, lp);
            if candidate == needle {
                return s;
            }
        }
        s = s.add(1);
    }

    core::ptr::null()
}

pub unsafe fn str_gsub(L: *mut lua_State) -> c_int {
    let mut srcl: usize = 0;
    let mut lp: usize = 0;
    let mut src = lua_l_checklstring(L, 1, &mut srcl);
    let mut p = lua_l_checklstring(L, 2, &mut lp);
    let tr = lua_type(L, 3);
    let max_s = lua_l_optinteger(L, 4, srcl as c_int + 1);
    let anchor = *p == b'^' as c_char;
    let mut n: c_int = 0;

    let mut ms: MatchState = core::mem::zeroed();
    let mut b: LuaLStrbuf = LuaLStrbuf {
        p: core::ptr::null_mut(),
        end: core::ptr::null_mut(),
        L: core::ptr::null_mut(),
        storage: core::ptr::null_mut(),
        buffer: [0; 512],
    };

    luaL_argexpected!(
        L,
        tr == lua_Type::LUA_TNUMBER as c_int
            || tr == lua_Type::LUA_TSTRING as c_int
            || tr == lua_Type::LUA_TFUNCTION as c_int
            || tr == lua_Type::LUA_TTABLE as c_int,
        3,
        "string/function/table"
    );

    lua_l_buffinit(L, &mut b);

    if anchor {
        p = p.add(1);
        lp -= 1; // skip anchor character
    }

    prepstate(&mut ms, L, src, srcl, p, lp);

    // A non-empty pattern without special characters can only match its own
    // text, so search for it directly (upstream #2988).
    if FFlag::LuauOptimizeStringGsub.get() && !anchor && lp > 0 && is_literal_pattern(p, lp) {
        // Replacement strings without escapes can be appended as-is; this is
        // determined on the first match.
        let mut plain_repl: i32 = -1;
        let mut repl: *const c_char = core::ptr::null();
        let mut repl_len: usize = 0;

        while n < max_s {
            let e = find_literal(src, ms.src_end, p, lp);
            if e.is_null() {
                break;
            }

            n += 1;

            if e != src {
                lua_l_addlstring(&mut b, src, e.offset_from(src) as usize);
            }

            if plain_repl < 0 {
                let is_str = tr == lua_Type::LUA_TSTRING as c_int;
                let is_num = tr == lua_Type::LUA_TNUMBER as c_int;
                repl = if is_str || is_num {
                    lua_tolstring(L, 3, &mut repl_len)
                } else {
                    core::ptr::null()
                };
                let has_escape = !repl.is_null()
                    && core::slice::from_raw_parts(repl as *const u8, repl_len)
                        .iter()
                        .any(|&c| c == L_ESC as u8);
                plain_repl = (!repl.is_null() && !has_escape) as i32;
            }

            if plain_repl != 0 {
                if repl_len != 0 {
                    lua_l_addlstring(&mut b, repl, repl_len);
                }
            } else {
                reprepstate(&mut ms);
                add_value(&mut ms, &mut b, e, e.add(lp), tr);
            }

            src = e.add(lp);
        }
    } else {
        while n < max_s {
            reprepstate(&mut ms);
            let e = match_item(&mut ms, src, p);
            if !e.is_null() {
                n += 1;
                add_value(&mut ms, &mut b, src, e, tr);
            }

            if !e.is_null() && e > src {
                // non empty match?
                src = e; // skip it
            } else if src < ms.src_end {
                lua_l_addchar(&mut b, *src);
                src = src.add(1);
            } else {
                break;
            }

            if anchor {
                break;
            }
        }
    }

    lua_l_addlstring(&mut b, src, ms.src_end.offset_from(src) as usize);
    lua_l_pushresult(&mut b);
    lua_pushinteger(L, n); // number of substitutions
    2
}
