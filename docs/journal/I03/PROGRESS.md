# I03 · Reconcile starter and Pocket changes

Started on December 11 at 16:16:30 UTC from e4af646. The starter should expose inventory from Rust without changing the production game or Pocket’s named objects. The combined checks also cover dashboard links and incremental Mac builds. [Plan](plan.md)

The generated Pocket writer accepts the original player and latch arguments. The starter instead captures a Rust field list before movement. Selecting the writer at compile time kept the ordinary game and three named test cartridges byte-identical. The Rust-only inventory example first saw the key on frame 123 and retained it at the starting tile. [Starter evidence](../P06/PROGRESS.md)

The [Mac build](../RP06/PROGRESS.md) retained the archive timestamp on a repeated build, picked up an edited Rust message and reproduced the original bytes on restoration. All ten Xcode tests passed. Both console replays passed. The [hardware report checks](../RP10/PROGRESS.md) used synthetic observations. No real device verdict changed. The [compiler measurements](../RP07a/PROGRESS.md) now include the local combined trial and the subsequent hosted restore. CI continues to use its reviewed pin.

QA prompted an explicit check that the extended starter appends a two-byte clock field. The check rejected a duplicate of the base layout. Architecture review highlighted the need to stage the feature selection, build flags and both conflict resolutions together. The committed tree at `545f207` matched the tree that passed the final Pocket run.

Local verification closed at 16:27:53 UTC after 683 seconds. [Commands and results](run.json). Keep raw recordings and recovery files private.
