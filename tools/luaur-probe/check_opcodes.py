#!/usr/bin/env python3
"""Inspect pinned luaur's own compiler fixtures; never execute v14 bytecode."""
from pathlib import Path
import re
import struct

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / '.cache/luaur-current'


class Reader:
    def __init__(self, data):
        self.data, self.at = data, 0

    def take(self, size):
        result = self.data[self.at:self.at + size]
        if len(result) != size:
            raise ValueError('truncated fixture')
        self.at += size
        return result

    def byte(self):
        return self.take(1)[0]

    def var(self):
        value = 0
        for shift in range(0, 70, 7):
            byte = self.byte()
            value |= (byte & 127) << shift
            if not byte & 128:
                return value
        raise ValueError('invalid varint')


def inspect(path, ops, two_word):
    r = Reader(path.read_bytes())
    version, types = r.byte(), r.byte()
    for _ in range(r.var()):
        r.take(r.var())
    if types == 3:
        while r.byte():
            r.var()
    findings = []
    for pid in range(r.var()):
        size = r.var()
        end = r.at + size
        r.take(4)
        flags = r.byte()
        r.take(r.var())
        words = r.var()
        code = struct.unpack('<' + 'I' * words, r.take(4 * words))
        pc = 0
        while pc < words:
            op = code[pc] & 255
            if op >= len(ops):
                raise ValueError(f'{path.name}: unknown opcode {op}')
            name = ops[op]
            if name == 'FASTPCALL':
                findings.append((pid, pc))
            pc += 2 if name in two_word else 1
        if pc != words:
            raise ValueError(f'{path.name}: truncated instruction')
        # Proto length permits safely skipping constants and debug information.
        if end < r.at or end > len(r.data):
            raise ValueError(f'{path.name}: invalid proto length')
        r.at = end
    return version, findings


def main():
    header = (ROOT / 'vendor/luau0-src/luau/Common/include/Luau/Bytecode.h').read_text()
    enum = header.split('enum LuauOpcode', 1)[1].split('LOP__COUNT', 1)[0]
    ops = re.findall(r'^\s*LOP_([A-Z0-9_]+),', enum, re.M)
    utils = (ROOT / 'vendor/luau0-src/luau/Common/include/Luau/BytecodeUtils.h').read_text()
    lengths = utils.split('inline int getOpLength', 1)[1].split('default:', 1)[0]
    two_word = set(re.findall(r'case LOP_([A-Z0-9_]+):', lengths))
    assert ops[89] == 'FASTPCALL'
    luaur_enum = (SOURCE / 'crates/luaur-common/src/enums/luau_opcode.rs').read_text()
    assert 'LOP_FASTPCALL' not in luaur_enum
    for stem in ('c1_pcall', 'c3_mix'):
        for version in (13, 14):
            path = SOURCE / f'crates/luaur-vm/tests/fixtures/{stem}.v{version}.bc'
            actual, findings = inspect(path, ops, two_word)
            assert actual == version
            assert bool(findings) == (version == 14)
            print(f'{path.name}: version {actual}, FASTPCALL at {findings}')
    print('PASS: v14 fixtures contain an opcode missing from the pinned luaur VM; not executed')


if __name__ == '__main__':
    main()
