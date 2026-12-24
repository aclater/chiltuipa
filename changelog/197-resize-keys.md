type: Fixed
A terminal resize no longer swallows keys: keys typed while the program asks the terminal about its cell size are kept and handled, in order, instead of being thrown away.
A paste that is still unfinished at the one second deadline is delivered as a paste, and its rest then arrives as keys.
