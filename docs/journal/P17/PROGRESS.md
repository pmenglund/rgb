# Local authoring

2026-12-25 06:52 UTC. Reuse P15 builds and P16 replay for the launcher. Verify polling after atomic file replacement, owned player shutdown, loopback access checks, declared room validation and revision conflicts. Keep the browser UI and legacy project entry point available.

2026-12-25. The real launcher built, previewed and tested a game. Dummy PyBoy survived a deliberate compile error, restarted on recovery and exited on SIGTERM. The automated watcher double also covered a spontaneous exit. The editor test checked host, token, origin, duplicate headers, transfer encoding, malformed edits and stale saves.

A test first edited a row to its existing value. The corrected fixture changes a tile. Preview now isolates the ROM path from build progress. The sandbox denied the loopback bind, so the same suite ran with loopback access. The watcher double needed current_exe to copy itself when invoked via PATH.

The browser UI was unchanged and not manually exercised. An unrelated process ignoring native editor locks can race the final rename. Generated ./play expects native rgb on PATH. The prior script remains play-legacy.

[Run record](run.json) · [Draft and screenshots](../P15/BLOG.md) · [Provenance](../P15/PROVENANCE.md)
