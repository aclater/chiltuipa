# chilpa-sonos

Sonos speakers over the UPnP interface they publish. A core crate, written to drop into Chilpa as it is: no terminal code, built on
`chilpa-cast`, MIT, edition 2021, Rust 1.96. It is not a crate of Chilpa's own (`publish = false`).

A Sonos speaker is a UPnP MediaRenderer, so `chilpa-cast` can already play to it as it is. This crate adds what is Sonos only. This
first parts hold the foundation, the rooms and the volume:

| Module | What it does |
| --- | --- |
| `ssdp` | The search Sonos answers (`urn:schemas-upnp-org:device:ZonePlayer:1`) and the reading of a reply. A reply counts only when its location is on the address that sent it. |
| `description` | A speaker's device description: room, model, software generation (S1 or S2) and where each service listens. `Speaker::device()` gives the `chilpa_cast::Device`, with the id `chilpa-cast` gives the same speaker. |
| `soap` | One UPnP action in, named values or a fault out. |
| `http` | The one HTTP exchange it needs, with a deadline for the whole call and a limit for the head and the body. |
| `topology` | The household as groups: coordinator, members, stereo pairs, satellites, invisible players; join and leave a group. |
| `volume` | Volume and mute of one player and of a group (sent to the coordinator), as a checked 0 to 100 `Level`. |
| `topology` | The household as groups: coordinator, members, stereo pairs, satellites, invisible players; join and leave a group. |
| `volume` | Volume and mute of one player and of a group (sent to the coordinator), as a checked 0 to 100 `Level`. |
| `text` | Names from the network are cut and stripped of control and bidirectional characters before anything shows them. |

Planned in the next part, its own pull request: what a
speaker can play and the pure decision of what to convert (labelled, never silent); transport (play, pause, seek, next, queue) as a
`chilpa_cast::RemoteTransport`.

## Needs

`chilpa-cast` and `chilpa-i18n` (root `[workspace.dependencies]`, the pinned Chilpa commit), and `roxmltree` 0.21 (already in Chilpa's
`Cargo.lock`; no DTD, no entity expansion, node limit). Dev only: `proptest`. No other dependency; HTTP is `std`.

User-visible errors reuse msgids that exist in all nine catalogs at the pin, so no `.po` file changes in this part.

## Wiring

    let found = chilpa_sonos::ssdp::search(&Search::multicast(Duration::from_secs(3)), &running)?;
    for a in &found { let speaker = chilpa_sonos::description::fetch(a)?; /* speaker.device() */ }

`Search::multicast` is the only way to reach the home network. Every network call has a deadline and every read a limit.

## How it is tested

`cargo test -p chilpa-sonos`. The tests run against a simulated speaker (`tests/common`): an HTTP server and an SSDP responder on the
loopback address. They never send to the multicast group or to a real speaker; run them with `--network none` to be sure. Property
tests feed random bytes and a damaged real description into every reader; they must return an answer or an error, never panic, and
keep within the limits. A speaker that is silent, slow, endless, claims a terabyte, sends garbage or lies about its address is
simulated and the call ends in bounded time with the right error.

Not covered: real hardware (no real speaker was used, anywhere), S1 behaviour, IPv6 networks, Sonos `Sonos Roam`/`Move` differences.
The fixture description was written from the public description of the format, not copied from a speaker.

## Sources and licences

Read as public documentation, nothing copied: the UPnP Device Architecture 1.1 and AVTransport:1 / RenderingControl:1 service
specifications (UPnP Forum, open standards); Sonos's published support pages on supported formats; the SoCo project's documentation of
the Sonos UPnP services (MIT, read for the service names and the action argument names only; none of its code is used).
