# luaur vendoring (D5 stage 2)

`luaur-rt` (vendored earlier) and its six sibling crates `luaur-vm`,
`luaur-common`, `luaur-code-gen`, `luaur-compiler`, `luaur-ast`,
`luaur-bytecode` live here as path dependencies, sourced from
TouseefX/luaur `b42635206735f64ec90842db51d4e048bbb3a30f`.

`luaur-vm` additionally carries **D5 stage-2 tranche 1**: storage-faithful
ports of r-engine's 17 patched-C++ thread/state-field accessors
(`lua_set/getthreadglobals`, `lua_threadglobalspointer`,
`lua_set/getthreadowner`, `lua_setfenvguard`, `lua_setfloatmode`,
`lua_setsafesandbox`, `lua_setsafeglobalbase`, `lua_settypeofnames`,
`lua_sethostcfunctions`, `lua_setenginecfunction`,
`lua_setlightudfallbackhook`, `lua_lightudfallbacks`,
`lua_closelightudkeys`, `lua_ownhashids`, `lua_metamethodname`), including
State fields, GC marking and thread inheritance. The diff against upstream
`b426352` is preserved at `patches/luaur/01-thread-state-fields.patch`;
interpreter consumption sites land in later tranches directly here.

To re-vendor at a newer upstream rev: copy the six crate dirs from a luaur
checkout at that rev, re-inline `[workspace.package]` fields in each
Cargo.toml, re-apply `patches/luaur/*.patch` in order, and let CI refresh
Cargo.lock (path-dep entries carry no source/checksum).
