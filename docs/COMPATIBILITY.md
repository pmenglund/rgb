# Compatibility inventory

Generate the authoritative list from the pinned GBVM source, including `include/vm.i` if present, decoder/dispatch tables, operand encoding, script generator output and runtime subsystems. Cross-check extracted opcode counts against independent sources in the same pinned tree; fail on unknowns, duplicate opcode values or unclassified dispatch entries. Never invent total counts. Record version, upstream hashes and extraction command.

R02 generated the [pinned inventory and reproduction commands](../compatibility/README.md). It identifies 134 bytecodes across 15 dispatch groups, including the stop instruction.

## Initial checklist (categories, not claims of actual opcode names)
- [ ] Opcode definitions/encoding and decoder coverage
- [ ] Stack, variables, arithmetic, bitwise and comparisons
- [ ] Branches, calls/returns and control flow
- [ ] Contexts, threads, scheduling, waits and synchronization
- [ ] ROM banking, memory operations, interrupts and frame timing
- [ ] Input, scene/actor interactions, graphics, text/UI
- [ ] Save/load, audio, additional peripherals and GB Studio integration (post-pilot unless required)
- [ ] Host differential, emulator, Chromatic and original-hardware evidence (separately)

Machine-readable per-feature record: stable ID; exact source symbol/path/commit; numeric opcode and operands if applicable; semantics incl. side effects and timing; scope; implementation path; test IDs; per-platform statuses; evidence hashes/links; known differences. Status dimensions independently `pending`, `pass`, `fail`, `blocked`, `not_applicable` (reason mandatory for latter). Track implemented and host/emulator/Chromatic/original hardware tested separately. Progress is numerator/denominator per dimension and pinned scope, not a blended percentage. A new feature cannot be marked verified without the referenced passing test on that platform. Emit Markdown dashboard and JSON for CI/blog use. Include original-hardware status even when no original unit exists.
