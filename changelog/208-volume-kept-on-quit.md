type: Fixed
A volume or the infinite-play switch set just before leaving is kept (#208): Chilpa writes a setting from a thread of its own, and chiltuipa now waits for it, up to 2 seconds, on every way out (`:q`, Ctrl+Q, a closed terminal, a stop from outside). Before, the last change was often lost, and a volume set with `:q` typed at once came back as 100 % in three starts out of four.
