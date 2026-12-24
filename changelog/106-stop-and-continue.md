type: Fixed
Ctrl+Z now stops the window the way a shell expects: the screen, the paste mode and the terminal's settings are given back while it is stopped, and `fg` sets them up and draws again. A terminal whose terminfo entry has no colors (such as `xterm-mono`) gets no colors.
