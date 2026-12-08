# R02 · What the runtime supports

## 2026-12-08 UTC · Started the instruction inventory

This step defines the denominator for reporting GBVM compatibility. We will cross-check the instructions that game scripts can encode against the handlers in the runtime selected in F01. The inventory must distinguish runnable instructions, unused dispatch slots and the stop byte. It must also detect duplicate opcodes and operand-length changes. R01’s passing examples cover only a small part of this list.

## 2026-12-08 UTC · Counted the instructions against both ROMs

The assembler defines 134 bytecodes. The C dispatch table has 133 active handlers plus 16 holes. The interpreter processes the stop byte directly. All 149 linked entries match the expected handler address, bank, and operand size in both the Linux and Mac reference cartridges. [Inventory](../../../compatibility/inventory.json)

## 2026-12-08 UTC · Checked generator output and extraction failures

We checked 522 generated assembly files and validated both compiled dispatch tables. QA found a macro name parsed with a trailing comma and a risk that readers could mistake fixed argument counts for whole instruction lengths. The inventory now marks inline payloads and uncharacterized lengths explicitly. It also tracks cross-instruction pilot behaviors separately. Ten regression tests passed on macOS and Linux. [Measured run](inventory-run.json)

## 2026-12-08 UTC · Reproduced the committed inventory

A clean clone of `6737735` reproduced the inventory, validated both reference ROMs and passed all ten tests on each host. Hosted CI remains pending. [Results](inventory-run.json) · [Token usage](token-usage.json)
