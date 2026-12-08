# V01 · The first Rust VM instructions

## 2026-12-08 UTC · Started the portable interpreter

R02 identifies the bytecodes and R01 supplies independent C traces. This step implements the seven bytecodes observed by those traces, plus constant assignment and an absolute jump. It will run a single script with fixed memory on the host, expose its instruction outcomes, and compile the same core for SM83. Q01 expands differential testing to generated scripts.

## 2026-12-08 UTC · Matched the first C traces

Both scripts run in the Rust host. The stack-and-wait script matches all seven reference boundaries, and the input-and-exception script matches six. The core also compiles for SM83. [Supported instructions and reproduction](CORE.md)

## 2026-12-08 UTC · Made false matches fail

QA demonstrated that the first comparator could miss a changed global value despite a matching reported write. It now reads actual VM memory and checks all semantic fields, including context and bank. Corrupting any one of those fields fails verification. A separate test jumps from a nonzero address to 0x1234 to catch byte-order and relative-address errors.

## 2026-12-08 UTC · Replayed the committed core

Fresh checkouts of `764d5bb` matched both C traces on macOS and Linux. All six VM tests and three host HAL tests passed. The nine-opcode core compiled for SM83. Seven opcodes have fixed-fixture C parity. The jump and constant-assignment instructions have Rust tests and await differential evidence. [Results](core-run.json) · [Token usage](token-usage.json)
