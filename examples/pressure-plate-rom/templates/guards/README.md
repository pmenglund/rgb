# Guards and chest

Press Left, Up, Right or Down to defeat guards A, B, C or D. Start resets. The chest plays a chime once when every linked guard is defeated. Use Studio's inspector to select guards, change movement speed, reset an override or link the selected group to the chest.

The nine digits in `assets/guards.txt` store the default speed, four overrides (zero inherits) and four links to the chest. Keep the final newline. The CLI compiles this file directly. The first four enemy slots and the chest are fixed reference roles. The inspection scenario checks that repeated defeat events cannot replay the chime.
