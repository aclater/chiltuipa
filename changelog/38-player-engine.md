type: Added
The engine of the player process (#38): `FacadeEngine` puts Chilpa's facade behind the host's `Engine`
trait, with row keys that stay with their entries, the queue read again only when it changed, and the
facade's own refusals (the entry that plays cannot be moved or removed) answered as failures. The
protocol gets `PlayTracks` (replace the queue and start, in one step), `path:` track references for
files and server songs that have no library id (local socket only), and the text of such entries on
the wire. The host builds its engine on its own thread, so the engine need not be `Send`, and runs it
every time round its loop. The player process and its window are in the other changes of #38.
