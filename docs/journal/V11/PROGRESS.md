# V11 · Extended GBVM timing against C

The largest whole-pass gaps in the [15-workload report](extended.json) are nested calls (+78,644 T-cycles), signed branches (+74,236) and starting a child with one argument (+65,904). They combine several operations. All 15 matched C's completion status and the independently expected word in global 7.

## Cost of one additional operation

The measured increase includes dispatch. Each row reproduces a linear increase over 0, 1, 3 and 7 repetitions within one scheduler pass. Each postfix expression includes loading two signed bytes, doing the operation and writing the result. A call includes its return. Times refer to the extended runtime in PyBoy 2.9.0.

| Operation | C | Rust | Extra T-cycles |
| --- | ---: | ---: | ---: |
| Postfix multiply | 6,648 | 27,976 | 21,328 |
| Postfix add | 6,344 | 26,948 | 20,604 |
| Postfix divide | 8,868 | 29,384 | 20,516 |
| Switched ROM word | 1,672 | 20,992 | 19,320 |
| Fixed ROM word | 1,672 | 20,568 | 18,896 |
| Taken conditional branch | 2,292 | 21,068 | 18,776 |
| Near call and return | 3,272 | 19,580 | 16,308 |
| Indirect read | 1,756 | 17,460 | 15,704 |
| Indirect write | 1,756 | 17,460 | 15,704 |
| Direct word copy | 1,676 | 14,316 | 12,640 |
| Constant assignment | 1,408 | 13,056 | 11,648 |

Reading the same word through bank 7 costs Rust 424 cycles more than reading it through the fixed window. Most of the gap already exists in the fixed case. Even an empty STOP pass costs 9,852 versus 1,416. This makes the common extended dispatch and operand reads strong candidates for a future CPU pass. The compact VM has separate costs.

The child workload touched 474 CPU stack bytes below the Rust entry SP, versus 59 on C. The untraced Rust cartridge has 2,607 fixed bytes free by ELF load extent. The larger native parity cartridge includes tracing and a different driver. Its fixed-bank occupancy must be measured separately.

## Method and checks

Run `cargo xtask verify-extended-benchmark` with the same [target environment](../../../reference/benchmark/README.md) as the compact sweep. The [driver](../../../examples/native-rom/benchmark.rs) uses the native runtime without per-instruction callbacks. The host measures entry to return, checks the disabled interrupts and eight-NOP clock, and runs each case with no marker and two opposing stack markers. The deepest write covers these inputs only. A wrong assignment immediate must fail. The [plan](plan.md) and [run](run.json) describe reproduction and limits.

The unchanged B01 images are authenticated before patching in-memory copies. Bytecode follows RGB's core fixtures and the pinned GBVM MIT definitions at `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`, `include/vm.i` lines 72–182, 238–288, 367–381 and the VM_SET_INDIRECT and VM_GET_INDIRECT macros. The [upstream notice](../../../LICENSES/GBVM-MIT.txt) is retained. No C logic was translated. Hosted CI and hardware remain pending. ROMs stay local.

Independent QA reviewed the driver, controls, regression tests and retained measurements and found no actionable issues.
