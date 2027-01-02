# qBittorrent for lemonfiber

**Downloads the torrents everything else asks for.**
qBittorrent is one of the parts the stack lemonfiber ships is built from.
Without it: No torrent downloads.

## How lemonfiber carries it

The default bundle in
[lemonfiber-plugins](https://github.com/lemonfiber/lemonfiber-plugins) pins this
repository by a revision and the digests of its manifest and its tree, and
lemonfiber compiles that tree in.
lemonfiber reaches qBittorrent through the adapter this repository holds, which
speaks lemonfiber's `download.torrent` contract in front of it: a Rust crate built
on the core's adapter kit, into the image `ghcr.io/lemonfiber-plugins/qbittorrent`,
published from every commit on `main` and from each tag the release train cuts.
lemonfiber mints the web UI account the adapter signs in with, writes its name and
the PBKDF2 hash of its password into qBittorrent's starting `qBittorrent.conf`,
writes both into the adapter's `upstream.json`, and hands them to nothing else.
The adapter signs in whether qBittorrent answers `200 Ok.` with a cookie named `SID`
or `204` with one named `QBT_SID_` and its web UI port, and carries whichever it set.
A session serves only the account it was opened with. A password qBittorrent refused
is not presented again by itself: it bans whoever gives five wrong ones, for an hour.
qBittorrent's host-header validation stays on: every address it is reached by names
the port its web UI listens on, which is the port a request's `Host` is held to.

A torrent you add yourself, without a category, lands in `downloads/complete` in
your data folder. To have another folder, change the default save path in
qBittorrent's options, under Downloads; the adapter leaves a folder you chose as
it is. Where qBittorrent still names `/downloads`, which is no folder of yours,
the adapter sets `downloads/complete` in its place, unless qBittorrent is set to
relocate torrents when the default save path changes: then change it yourself. A
torrent that stands as failed because its folder could not be written: remove it
and add it again.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The part's manifest |
| `config/qbittorrent/` | The files qBittorrent starts with, written into its configuration directory |
| `recordings/qbittorrent/` | The responses its proofs are held to |
| `recording/qbittorrent/` | The configuration qBittorrent is recorded over in place of its starting one: the same file with DHT, local peer discovery and the peer-country lookup off, so a recording reaches nothing outside it; an install keeps them on |
| `src/` | The adapter |
| `conformance/download.torrent@1/` | The adapter's answer to each conformance case, in front of the pinned qBittorrent |
| `Dockerfile` | The adapter's image |
| `targets.toml` | The lemonfiber its checks run against, and the core the adapter is built on |
| `proofs.json` | What those checks said, committed |

## Checks

The plugin verdict is spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every
proof against its recording, every pinned digest, and every recording taken again
against the pinned qBittorrent with the adapter built from this tree. The adapter is
held to its format, its lints, its tests, full line coverage, its dependency policy
and the toolchain it promises by spec's
[`adapter-rust`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/adapter-rust.yml)
workflow, and its image runs as lemonfiber runs it in
[`adapter-image`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/adapter-image.yml).
`just ci` runs the gates that need nothing but this tree.

## Licence

The code and data in this repository are under the licence in `LICENSE`.
qBittorrent itself is under GPL-2.0-only and is not distributed here: this
repository names an image, it does not contain one.
