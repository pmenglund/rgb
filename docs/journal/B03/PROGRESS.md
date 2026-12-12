# B03 · Comparing GBVM performance

On December 12, 2026 UTC, we collected the [Rust and C benchmarks](../../GBVM-BENCHMARKS.md) in one guide. We separated the two Rust runtimes and checked the game replay independently because its timings include rendering and interrupts.

The compact copy and stack scripts took fewer cycles than C. In Lantern Room the highest frame cost fell while total work increased. Nested calls had the largest absolute gap in the extended runtime.

Local integration runs reproduced all six reports used in the tables. We checked the cycle counts, ratios, percentages, memory values and links. The [run record](run.json) lists the input digests and verification scope. Physical hardware and hosted CI remain pending. The guide links to the measurements and includes no cartridge images.
