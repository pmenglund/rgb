"""Interactive local ROM selection. No hardware access."""
# SPDX-License-Identifier: MIT
import curses
import os
import sys
import unicodedata


def numbered(folder, files):
    print(f"Choose a game in {folder}")
    for i, path in enumerate(files, 1):
        print(f"  {i:>3}  {path.name}")
    while True:
        choice = input(f"Game number (1-{len(files)}, Enter to cancel) ").strip()
        if choice.casefold() in ("", "q", "quit"):
            return None
        if choice.isdecimal() and len(choice) <= len(str(len(files))) and 1 <= int(choice) <= len(files):
            return files[int(choice) - 1]
        print("Enter a number from the list.")


def fit(text, width):
    """Pad a row without letting wide filenames wrap into the next one."""
    if text.isascii():
        return text[:width].ljust(width)
    row = []
    for char in text:
        cells = 0 if unicodedata.combining(char) else 1 + (unicodedata.east_asian_width(char) in "WF")
        if cells > width:
            break
        row.append(char)
        width -= cells
    return "".join(row) + " " * width


def draw(screen, folder, matches, total, query, index, top, accent):
    height, width = screen.getmaxyx()
    screen.erase()
    if height < 8 or width < 32:
        raise curses.error("Small terminal")
    page = height - 6
    top = max(0, min(top, index, len(matches) - page), index - page + 1)

    def line(y, text, style=0):
        screen.addstr(y, 1, fit(text, width - 2), style)

    count = f"{index + 1 if matches else 0}/{len(matches)}"
    if query and width >= 48:
        count += f" of {total}"
    line(0, " RGB  /  Load game", accent)
    screen.addstr(0, width - len(count) - 3, count, curses.A_BOLD)
    line(1, f" {folder}", curses.A_DIM)
    line(3, " Filter  " + (query[-(width-13):] + "_" if query else "Type to search"), curses.A_BOLD)
    if not matches:
        line(5, " No match. Ctrl-U clears.")
    for i in range(top, min(len(matches), top + page)):
        selected = i == index
        line(5 + i - top, (" > " if selected else "   ") + matches[i].name,
             curses.A_REVERSE | curses.A_BOLD if selected else 0)
    help_text = " Up/Down  Move    Enter  Select    Esc  Cancel    Ctrl-U  Clear"
    if width < len(help_text) + 2:
        help_text = " Up/Down   Enter   Esc cancel"
    line(height - 1, help_text, accent)
    screen.refresh()
    return top, page


def read_key(screen):
    key = screen.get_wch()
    if key != "\x1b":
        return key
    # Some terminals send normal cursor sequences even in application mode.
    # ncurses has already waited for a complete key before returning Escape.
    screen.nodelay(True)
    try:
        if screen.get_wch() in ("[", "O"):
            return {"A": curses.KEY_UP, "B": curses.KEY_DOWN,
                    "H": curses.KEY_HOME, "F": curses.KEY_END}.get(screen.get_wch())
    except curses.error:
        return key
    finally:
        screen.nodelay(False)
    return None


def browse(screen, folder, files):
    try:
        curses.curs_set(0)
    except curses.error:
        pass
    if hasattr(curses, "set_escdelay"):
        curses.set_escdelay(100)
    accent = curses.A_BOLD
    if curses.has_colors() and not os.environ.get("NO_COLOR"):
        try:
            curses.use_default_colors()
            curses.init_pair(1, curses.COLOR_CYAN, -1)
            accent |= curses.color_pair(1)
        except curses.error:
            pass
    query = ""
    matches = files
    index = top = 0
    while True:
        top, page = draw(screen, folder, matches, len(files), query, index, top, accent)
        key = read_key(screen)
        if key in ("\x1b", "\x03", "\x04"):
            return None
        if key in ("\n", "\r", curses.KEY_ENTER):
            if matches:
                return matches[index]
            continue
        moves = {curses.KEY_UP: -1, curses.KEY_DOWN: 1, curses.KEY_PPAGE: -page,
                 curses.KEY_NPAGE: page, curses.KEY_HOME: -len(matches), curses.KEY_END: len(matches)}
        if key in moves:
            index = max(0, min(len(matches) - 1, index + moves[key]))
            continue
        if key in (curses.KEY_BACKSPACE, "\x7f", "\b"):
            query = query[:-1]
        elif key == "\x15":
            query = ""
        elif isinstance(key, str) and key.isprintable():
            query += key
        else:
            continue
        terms = query.casefold().split()
        matches = [p for p in files if all(term in p.name.casefold() for term in terms)]
        index = top = 0


def choose(folder, files):
    if not files:
        raise ValueError(f"No .gb or .gbc files found in {folder}")
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        raise ValueError("A directory needs an interactive terminal. Supply a ROM file instead")
    try:
        if os.environ.get("TERM", "dumb") not in ("", "dumb"):
            try:
                return curses.wrapper(browse, folder, files)
            except curses.error:
                pass  # The terminal lacks cursor support or is too small.
        return numbered(folder, files)
    except (KeyboardInterrupt, EOFError):
        return None
