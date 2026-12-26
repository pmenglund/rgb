# Pilot backlog

F01 has a verified GBVM source pin. Every task must produce reproducible evidence and journal entries. Foundation freezes contracts before dependent implementations. Parallel tasks may start after foundation; independent feasibility work may start sooner without changing shared interfaces.

## Reference selected on 2026-12-07

The GBVM fork used by GB Studio has no standalone GitHub releases. The pilot uses the runtime shipped with GB Studio v4.3.3, the latest stable release on the selection date (published 2026-12-03). The release commit `7d49d5d36739b3a68b2fc302019eb9bd473b93da` pins `appData/engine/gbvm` to `bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3`. Use that exact revision for the C reference and compatibility inventory. [GB Studio release](https://github.com/chrismaltby/gb-studio/releases/tag/v4.3.3) · [GBVM commit](https://github.com/chrismaltby/gbvm/commit/bd6f41cc5e05cbe6601dcc7f8e2db89bed527fe3) · [F01 verification record](docs/journal/F01/release-selection.json)

## Hardware availability

Defer all physical Chromatic checks until the owner has the device available. This includes D01–D03 and the device runs for T02, V02, and the demo. Host testing, emulator testing, benchmarking, and preparation of the evidence package can proceed. Record Chromatic results as pending. The runtime verdict still needs an observed demo on the Chromatic, for which manual boot is acceptable. Unattended testing has a separate verdict.

## Tasks

| ID | Workstream / task | Depends on | Acceptance evidence | Total tokens |
|---|---|---|---|---|
| F01 | [Foundation](docs/journal/F01/PROGRESS.md): record the selected GB Studio and GBVM pins, identify the corresponding GBDK revision, inventory licenses, settle workspace/contracts and CI setup | — | lock manifest, source/license inventory, interface ADRs, clean checkout validation | [10,658,038 partial](docs/journal/F01/token-usage.json) |
| T01 | [Rust-GB feasibility](docs/journal/T01/PROGRESS.md) in Codex Cloud; verify actual repositories/toolchain; minimal boot ROM | F01 | pinned compiler, reproducible ROM build, emulator boot | [19,147,422 partial](docs/journal/T01/token-usage.json) |
| T02 | [Target graphics/input/VBlank smoke](docs/journal/T02/PROGRESS.md) | T01 local boot verified; Cloud verification pending | deterministic ROM and emulator evidence; HIL evidence when available | [5,853,123 partial](docs/journal/T02/token-usage.json) |
| R01 | [C oracle build, independent harness and trace schema](docs/journal/R01/PROGRESS.md) | F01 | C reference runs, fault injection detects mismatch | [5,813,326 partial](docs/journal/R01/token-usage.json) |
| R02 | [Extract opcode and subsystem inventory](docs/journal/R02/PROGRESS.md) | F01 | complete machine-readable inventory, tests for extraction and drift | [6,934,550 partial](docs/journal/R02/token-usage.json) |
| V01 | [Portable no_std core and basic instructions](docs/journal/V01/PROGRESS.md) | F01,R02 | host tests, fixed memory, no allocator, implementation trace | [7,901,169 partial](docs/journal/V01/token-usage.json) |
| H01 | [HAL and target boundaries](docs/journal/H01/PROGRESS.md) | F01 | interface tests, fake HAL; target-specific implementation follows T01 | [4,414,323 partial](docs/journal/H01/token-usage.json) |
| Q01 | [Differential tests and valid program generator](docs/journal/Q01/PROGRESS.md) | R01,R02 | deterministic seeded results, minimization, regression fixture | [9,300,704 partial](docs/journal/Q01/token-usage.json) |
| B01 | [C size/cycles/RAM baseline and approved budgets](docs/journal/B01/PROGRESS.md) | R01 | repeatable benchmark report, owner-approved material thresholds | [7,216,998 partial](docs/journal/B01/token-usage.json) |
| D01 | Chromatic capability discovery | F01 | CLI commands, cartridge safety, capture and reset/telemetry matrix | — |
| D02 | Unattended HIL runner | D01 | deployment/readback or equivalent verification, crash recovery, queued job evidence | — |
| V02 | [Rust target integration](docs/journal/V02/PROGRESS.md) | V01,H01,T02,Q01 | differential ROM tests, hardware run if available | [18,094,370 partial](docs/journal/V02/token-usage.json) |
| P01 | [Demonstrator and regression replay](docs/journal/P01/PROGRESS.md) | V02 | equivalent C/Rust demo, frame/state comparisons | [15,832,647 partial](docs/journal/P01/token-usage.json) |
| B02 | [Compare performance and assess viability](docs/journal/B02/PROGRESS.md) | B01,V02 | ROM/RAM/stack/cycles/frame report with limits | [10,044,417 partial](docs/journal/B02/token-usage.json) |
| D03 | HIL reliability and comparison | D02,V02 | target 100 consecutive infrastructure-success runs, deliberate failure detected, no manual step in measured run | — |
| I01 | [Integration and publication package](docs/journal/I01/PROGRESS.md) | P01,B02 | independent review, evidence-backed dashboard and reproducible demo; record the device verdicts as evidence becomes available | [10,408,384 partial](docs/journal/I01/token-usage.json) |

## Token usage

For each run, record the task ID, run ID, reported token total, and usage source in the [task journal](docs/PUBLICATION.md). Use the reported total or sum input and output tokens, counting cached input only once. If a session spans tasks, use the measured usage for each task's portion. Record `null` when that portion cannot be measured.

At integration, update **Total tokens** from the journals for each ID. Count each run once, including failed attempts, retries, and reviews. Use `—` until the first run. If any run lacks a count, label the measured subtotal as partial (for example, `12,400 (2 of 3 runs measured)`). Use `null` when all counts are unavailable.

### Post-pilot profiling

The December 8 B02 lantern profile used **10,511,260 additional measured tokens (partial)** after the I01 cutoff. The pilot table above records the original measurement window. [Profile](docs/journal/B02/PROFILE.md) · [Follow-up token record](docs/journal/B02/profile-usage.json)

**V03** · [Script startup](docs/journal/V03/PROGRESS.md) used **7,155,134 measured tokens (partial)**. [Usage record](docs/journal/V03/token-usage.json)

**V04** · [Bytecode fetching](docs/journal/V04/PROGRESS.md) used **6,465,212 measured tokens (partial)**. [Usage record](docs/journal/V04/token-usage.json)

**V05** · [Checked GBVM instruction fetch](docs/journal/V05/PROGRESS.md) and **RP12** · [Shared Pocket engine](docs/journal/RP12/PROGRESS.md) have overlapping measurement windows. Token counts were unavailable.

**V06** · [Compact copy and stack performance](docs/journal/V06/PROGRESS.md) passed all local gates. [Usage record](docs/journal/V06/token-usage.json)

**V07** · [Compact variable access and instruction costs](docs/journal/V07/PROGRESS.md) brought copy and both input frames below C. [Usage record](docs/journal/V07/token-usage.json)

**V08** · [Assignments and busy passes](docs/journal/V08/PROGRESS.md) brought all 12 measured instruction paths below C. Busy resumption remains more expensive. [Usage record](docs/journal/V08/token-usage.json)

**V09** · [Shared frame processing](docs/journal/V09/PROGRESS.md) reduced Lantern Room and Pressure Plate replay work by 7.3% and 6.8%. [Usage record](docs/journal/V09/token-usage.json)

**V10** · [Compact scheduler](docs/journal/V10/PROGRESS.md) saved 12 T-cycles per pass and kept every measured instruction cost. [Usage record](docs/journal/V10/token-usage.json)

**V11** · [Extended VM benchmark](docs/journal/V11/PROGRESS.md) measured 15 workloads and 11 marginal costs against C. [Usage record](docs/journal/V11/token-usage.json)

**V12** · [Native memory](docs/journal/V12/PROGRESS.md) freed 987 fixed ROM bytes in the traced build and saved 120 stack bytes on short child launches. [Usage record](docs/journal/V12/token-usage.json)

**V13** · [Extended VM performance](docs/journal/V13/PROGRESS.md) cut all 26 measured costs to below 4× C. The benchmark checks each one against a 5× ceiling. [Usage record](docs/journal/V13/token-usage.json)

**B03** · [GBVM benchmarks · Rust vs C](docs/GBVM-BENCHMARKS.md) compares the compact and extended VMs with the pinned reference. [Verification record](docs/journal/B03/PROGRESS.md)

**I02** · [Cargo integration](docs/journal/I02/PROGRESS.md) used **6,889,342 measured tokens (partial)**. [Usage record](docs/journal/I02/token-usage.json)

**P02** · [Rust pressure-plate game](docs/journal/P02/PROGRESS.md) used **9,820,795 measured tokens (partial)**. [Usage record](docs/journal/P02/token-usage.json)

**P03** · [Standalone Rust game starter](docs/journal/P03/PROGRESS.md) used **6,896,225 measured tokens (partial)**. [Usage record](docs/journal/P03/token-usage.json)

**P04** · [Live emulator screen in Codex](docs/journal/P04/PROGRESS.md) used **6,290,789 measured tokens (partial)**. [Usage record](docs/journal/P04/token-usage.json)

**P05** · [Pressure Plate state and redraw inspection](docs/journal/P05/PROGRESS.md) used **11,952,520 measured tokens (partial)**. [Usage record](docs/journal/P05/token-usage.json) · [December 9 manual playtest](docs/journal/P05/PROGRESS.md#manual-pressure-plate-playtest--december-9-2026) usage unavailable and excluded from the subtotal.

**P06** · [Declare inspectable game values in Rust](docs/journal/P06/PROGRESS.md) used **8,566,953 measured tokens (partial)**, including 1,029,885 for the manual key pickup playtest. [Implementation usage](docs/journal/P06/token-usage.json) · [Manual usage](docs/journal/P06/manual-playtest/token-usage.json)

### Game development after P06

Each step links to its dated journal and machine-readable evidence. These follow-ups are outside the original pilot subtotal. [Ember Vault blog draft](docs/journal/P13/BLOG.md) · [P13 usage availability](docs/journal/P13/token-usage.json)

| Step | Progress | Evidence |
| --- | --- | --- |
| **P07** | [Play generated games in RGB Pocket](docs/journal/P07/PROGRESS.md) | [Run record](docs/journal/P07/run.json) |
| **P08** | [Set up and discover the toolchain](docs/journal/P08/PROGRESS.md) | [Run record](docs/journal/P08/run.json) |
| **P09** | [Build projects with Rust ROM tools](docs/journal/P09/PROGRESS.md) | [Run record](docs/journal/P09/run.json) |
| **P10** | [Name games and install prebuilt compilers](docs/journal/P10/PROGRESS.md) | [Run record](docs/journal/P10/run.json) |
| **P11** | [Restore automatic PR handling](docs/journal/P11/PROGRESS.md) | [Run record](docs/journal/P11/run.json) |
| **P12** | [Edit games and verify them offline](docs/journal/P12/PROGRESS.md) | [Run record](docs/journal/P12/run.json) |
| **P13** | [Build Ember Vault with the Rust SDK and screenshot assertions](docs/journal/P13/PROGRESS.md) | [Run record](docs/journal/P13/run.json) |
| **P14** | [Edit, play, save and package Ember Vault](docs/journal/P14/PROGRESS.md) · [Blog notes](docs/journal/P14/BLOG.md) | [Run record](docs/journal/P14/run.json) |
| **P15** | [Native development tools](docs/journal/P15/PROGRESS.md) · [Blog notes](docs/journal/P15/BLOG.md) | [Run record](docs/journal/P15/run.json) |
| **P16** | [Game tests in Rust](docs/journal/P16/PROGRESS.md) | [Run record](docs/journal/P16/run.json) |
| **P17** | [Local authoring](docs/journal/P17/PROGRESS.md) | [Run record](docs/journal/P17/run.json) |
| **P18** | [Native distribution](docs/journal/P18/PROGRESS.md) | [Run record](docs/journal/P18/run.json) |
| **P19** | [Rust player](docs/journal/P19/PROGRESS.md) | [Run record](docs/journal/P19/run.json) |
| **P20** | [Native cartridge tools](docs/journal/P20/PROGRESS.md) | [Run record](docs/journal/P20/run.json) |
| **P21** | [Build, edit, debug and record Beacon Shift](docs/journal/P21/PROGRESS.md) · [Blog notes](docs/journal/P21/BLOG.md) | [Run record](docs/journal/P21/run.json) |
| **P22** | [Make Rust the default and test clean installations](docs/journal/P22/PROGRESS.md) · [Blog notes](docs/journal/P22/BLOG.md) | [Run record](docs/journal/P22/run.json) |
| **P23** | [Studio, ROM banks, save compatibility, budgets and game export](docs/journal/P23/PROGRESS.md) · [Blog notes](docs/journal/P23/BLOG.md) | [Run record](docs/journal/P23/run.json) |

## Gate rules
Proposed pilot thresholds: all in-scope opcode cases and deterministic fixtures pass; zero unexplained divergence; all defined performance budgets pass or explicitly report no-go; device automation goal above is proposed, not yet demonstrated. Distinguish infrastructure unavailable from failed and passed. No complete feature claims based solely on code presence. Use a single entry command (e.g. `cargo xtask verify`) to run build/test/report; define `cargo xtask verify-hardware` separately for trusted runner. Run `cargo xtask verify-pilot` to reproduce the original pilot package. Use `cargo xtask verify-demo verify-benchmark verify-compact-benchmark verify-viability` for the optimized VM.

Parallel workstreams: toolchain, VM core, HAL, oracle/testing, benchmarks, hardware, licensing/provenance (foundation and ongoing), documentation/publication, integration. If compiler fails, keep host and oracle work moving while investigating alternatives; report feasibility decision before building a custom compiler.
