# Ice and Fire for Horizon

A rewrite of [Ice and Fire](https://github.com/Alex-the-666/Ice_and_Fire) 2.1.13 (by Raptorfarian and Alexthe666)
for [Horizon](https://gitlab.com/horizon-rust/horizon), the Rust version of Minecraft: Java Edition 26.3.

It includes:

- dragons (fire, ice and lightning) from egg to stage 5, with riding, breath, roosts, caves and dragonforges;
- the other creatures: hippogryphs, amphitheres, cockatrices, pixies, sirens, hippocampi, sea serpents, trolls,
  cyclopes, gorgons, stymphalian birds, death worms, hydras, myrmex hives and the dread;
- their gear, blocks and structures;
- the bestiary.

## Install

This is a native mod: the Horizon launcher compiles it on your computer against the Horizon build it is pinned to,
Nightly 2026-12-06 (`11cd443`). Install it from the launcher's mod browser once the registry lists it, or add this repository's
latest release from GitHub. Native code runs with your account's rights.

The mod's id is `iceandfire_rust`. Its blocks, items and creatures keep the `iceandfire:` names, so a world made
with an earlier release (`2.1.13-horizon.0` or `.1`, whose id was `iceandfire`) opens as it was. Remove that older
install before you add this one.

Another registry project uses the id `iceandfire`: a separate port of Ice and Fire Community Edition. The two
can't be on at the same time.

## Build from source

```
horizon-launcher native-build <this folder> --instance <instance> --trust-native-code
```

## Licence and credits

This port is conveyed under the original's terms:

- the Ice and Fire Custom Open-Source Library License ([LICENSE](LICENSE)) for the whole;
- LGPL-3.0-or-later for the files that come from Ice and Fire Community Edition, by IAFEnvoy, xiaowu and uoay.

[NOTICE.md](NOTICE.md) says what comes from where.
