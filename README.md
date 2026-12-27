# Ice and Fire for Horizon

**Unofficial 26.4.1 fork** · [Releases](https://github.com/TheApple05/iceandfire_rust/releases) · [Original Horizon port](https://github.com/naqezis/iceandfire_rust)

This fork updates naqezis’s Rust port of [Ice and Fire 2.1.13 beta 5](https://github.com/AlexModGuy/Ice_and_Fire/releases/tag/1.20.1-2.1.13-beta-5) by Raptorfarian and Alexthe666.
It targets [Horizon Nightly 2026-12-25](https://github.com/horizon-rust/horizon/releases/tag/sdk-0342a42bd8279d6d5ba4b06ef6f3271b797f5667) (`0342a42`, Minecraft Java 26.4.1). Gameplay parity with the Forge version is incomplete.

It includes:

- dragons (fire, ice and lightning) from egg to stage 5, with riding, breath, roosts, caves and dragonforges;
- the other creatures: hippogryphs, amphitheres, cockatrices, pixies, sirens, hippocampi, sea serpents, trolls,
  cyclopes, gorgons, stymphalian birds, death worms, hydras, myrmex hives and the dread;
- their gear, blocks and structures;
- the bestiary.

## What changed in this fork

The 26.4.1 update keeps the original port's save identifiers. The fork adds the Blocks and Items creative tabs,
middle-click aliases for 29 spawn eggs, dragon courtship, 19 loom patterns, the 38 main advancements and 309 recipe unlocks.
It also changes how colonies save, how staff edits are checked, and how the game handles failed egg and horn transfers.

Preview .8 adds scribe houses to all five village pools and repairs the purple dragonscale block drop.
It brings back filled horn, bound crystal and drawn bow models, fixes bestiary diagrams and page layout,
and uses server food tags for five species. Put a bestiary and manuscripts in an Ice and Fire lectern.
Each Survival purchase costs three manuscripts.

To breed dragons, feed a stage 4 or 5 pair of the same species and opposite sexes their matching stew.
Use fire stew for fire dragons, frost stew for ice dragons and lightning stew for lightning dragons.
Keep both awake, standing and close together. Nest blocks replace only bare soil with mob griefing enabled.

To make a banner pattern, combine paper with a matching ingredient such as a fire dragon heart.
Put the resulting pattern, a banner and a dye into a loom.

## Install

**Use [preview .8](https://github.com/TheApple05/iceandfire_rust/releases/tag/v2.1.13-horizon.8).** Preview .7 fixed a resource failure that stopped .6 before the title screen.
Both .7 and .8 reached gameplay on Windows and reopened fresh saves. The red fire banner and two bestiary pages bought
in Survival persisted in .8. One initial manual save exceeded the test interface's 10-second timeout.
Later saves succeeded. See the [audit](https://github.com/TheApple05/iceandfire_rust/releases/download/v2.1.13-horizon.8/Audit.md)
for tested behavior and remaining gaps.

1. Create a separate Horizon instance for Nightly `0342a42`. Start with a fresh world. Keep backups of existing saves with their original game and mod versions.
2. Download the `.hmod` from [this fork’s releases](https://github.com/TheApple05/iceandfire_rust/releases) and add it to the instance as a local mod.
3. Review the source before trusting native code. The launcher compiles the mod locally and runs it with your account’s permissions.

Enable only one port at a time. This fork keeps the mod ID `iceandfire_rust` and the `iceandfire:` content namespace. Remove the old mod or the separate Community Edition port from the test instance before adding this one. World migration from 26.3 has not been verified.

## Build from source

```
horizon-launcher native-build "." --instance <instance> --trust-native-code
```

## Licence and credits

This port is conveyed under the original's terms:

- the Ice and Fire Custom Open-Source Library License ([LICENSE](LICENSE)) for the whole;
- LGPL-3.0-or-later for the files that come from Ice and Fire Community Edition, by IAFEnvoy, xiaowu and uoay.

[NOTICE.md](NOTICE.md) says what comes from where.
