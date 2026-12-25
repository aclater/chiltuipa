type: Fixed
Pictures on sixel and iTerm2 terminals (foot, xterm, WezTerm) are no longer all sent again, with a cleared screen, each time a cover arrives or the page moves: only a new picture is sent, and only the cells of a place that was left are written over (#281).
