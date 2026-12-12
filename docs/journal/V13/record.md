# V13 experiment record

The control build at `bfe3d81` reproduced [V12](../V12/extended.json) byte for byte. Twenty of 26 rows exceeded 5× C. The C cartridge and scripts, relocation rules, clock, call boundary, stack markers and repetition counts stayed fixed. Temporary hooks on the linked entry points identified repeated stream reads, result copies and scheduler work. All cycle counts below come from uninstrumented SM83 calls in PyBoy 2.9.0.

## Intermediate builds

The STOP column measures one complete pass. Other columns measure the additional T-cycles for one execution, using the difference between zero and one repetition for preliminary comparisons. Each row adds to the previous build except where noted.

| Change | STOP | Assign | Read switched word | Indirect write |
| --- | ---: | ---: | ---: | ---: |
| V12 control | 9,852 | 13,056 | 20,992 | 17,460 |
| Use the cartridge word reader | 9,852 | 9,216 | 16,984 | 13,620 |
| Return the observed outcome | 8,704 | 7,976 | 15,940 | 12,576 |
| Direct fixed reads and one switch per banked word | 7,680 | 6,956 | 11,752 | 11,520 |
| Skip redundant context switches | 7,440 | 6,628 | 11,424 | 11,192 |
| Select the dispatch bank in the pass and loop within a context | 5,952 | 6,464 | 11,260 | 11,028 |
| Move ROM and indirect operations into the first dispatch | 6,060 | 6,492 | 9,912 | 9,540 |
| Fetch complete fixed blocks for ROM and indirect operations | 6,276 | 6,708 | 7,272 | 7,664 |
| Extend block reads to copies, constants and branches | 6,276 | 4,832 | 7,276 | 7,628 |
| Return early on STOP and test the current context at the call site | 5,032 | 4,776 | 7,068 | 7,732 |
| Dispatch calls and returns directly | 5,032 | 4,720 | 7,284 | 7,764 |
| Check globals first and defer input lookup | 4,692 | 4,512 | 7,076 | 7,332 |
| Read the data address directly and resolve global pairs together | 4,724 | 4,564 | 6,296 | 6,088 |

Borrowing references into mapped ROM saved some cycles but would expose raw memory references through the HAL. The selected version copies small byte arrays with volatile reads. A separate helper for stack variables left indirect writes at 7,176 cycles. A shortcut for indirect global lookups added code without reducing their cost. Checking both copy operands together gave the best result across these workloads.

## Verification

The complete [report](extended.json) includes the 0, 1, 3 and 7 repetition series. Both stack fills and the unmarked run had to agree. The wrong-immediate control still failed as intended. The offline tests accept exactly 5× C and reject one cycle over the limit in either table. Target probes read a word spanning $3FFF and $4000, a word ending at $7FFF and a byte at $7FFF.

The verifier starts each boundary probe with the mapper and shadow set to bank 3 and a marker of $A3 at its first byte. A far call to SET_CONST at $3FFE reads an operand from both windows and stores $3412. Reading that immediate as little-endian data returns $1234. A word starting at $7FFF and two attempts to read missing bank $FF must return errors and preserve the destination value $BEEF. All seven probes check both the bank shadow and the mapped marker on return.

The [guide](../../GBVM-BENCHMARKS.md) was checked against the fresh compact, extended, memory and gameplay reports. Historical V10, V11 and V12 evidence is unchanged.
