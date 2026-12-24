# D06 · Terminal game picker

2026-12-24 20:38:17 UTC. Select a local .gb or .gbc file from a directory with the keyboard. Keep direct names and paths, preview, confirmation, backup and verification intact. The standard Python terminal library should support this without installing packages. Verify selection, scrolling, filtering, cancellation and the simulated load path. No live cartridge writes.

The first pseudo-terminal run showed a normal-mode Down key was read as Escape. The picker now accepts both normal and application cursor sequences. Terminal checks covered 33 filenames, filtering, preview, the numbered fallback and cancellation at both stages. All 22 cartridge tests passed on Python 3.9.6 and 3.14.3. The simulated installation checked both the selected ROM and the automatic pre-write backup.

The local RGB verification suite passed. Independent UX review found no release blockers. Rechecked the installed launcher from outside the checkout with an explicit folder and with the default folder. Both selected the expected games in preview mode. [Run record](run.json)
