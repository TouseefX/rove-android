//! D5 VM-foundation swap, stage 1: present the `rustudio-vm` facade
//! under the `mlua` package name (version `=0.12.2`) that r-engine
//! pins, so the spike workspace's `[patch.crates-io]` can put
//! r-engine on the dual-backend facade without vendoring its
//! checkout.
//!
//! Stage 1 keeps the facade's default backend (`mlua`, the C++
//! Luau): r-engine's patched-VM externs (work counters et al.) are
//! still satisfied by the vendored C++ stack, and every state is a
//! C++ state, so behavior is unchanged — this stage measures
//! r-engine's compile against the facade API surface (including the
//! `ffi` completeness landed for D5). Stage 2 flips the
//! `default-luaur` shim feature once those externs have luaur-side
//! implementations or stubs (PORT.md §9.2 kernel); until then a
//! luaur state reaching a C++ extern would corrupt memory.

pub use rustudio_vm::*;
