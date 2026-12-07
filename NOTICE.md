# Notices

This is a Horizon (Rust) rewrite of **Ice and Fire** 2.1.13 for Minecraft 26.3. It is not made or endorsed
by the original authors.

## Ice and Fire

- **Authors:** Raptorfarian and Alexthe666.
- **Source:** <https://github.com/Alex-the-666/Ice_and_Fire> (1.20.1, version 2.1.13-beta-5).
- **Licence:** the Ice and Fire Custom Open-Source Library License, in [LICENSE](LICENSE).
- **What this port takes from it:**
  - The behaviour of its code, rewritten in Rust in `src/`.
  - Its textures, models, sounds, language files, recipes, loot tables, tags and structures, in `assets/` and
    `data/`.

## Ice and Fire Community Edition

- **Authors:** IAFEnvoy, xiaowu and uoay. Copyright (c) 2024 IAFEnvoy.
- **Source:** <https://github.com/IAFEnvoy/IceAndFire-CE>. The port uses the files of its jar
  `iceandfire-2.1-beta.1.jar`, carried into 26.3's format by Horizon's port tool.
- **Licence:** GNU Lesser General Public License, version 3 or (at your option) any later version. The text is in
  [LICENSE-LGPL-3.0.txt](LICENSE-LGPL-3.0.txt), and the GNU General Public License it builds on is in
  [LICENSE-GPL-3.0.txt](LICENSE-GPL-3.0.txt).
- **What this port takes from it:** the 26.3 forms of many files in `assets/` and `data/`:
  - item model definitions (`assets/iceandfire/items/`)
  - block states and block models
  - recipes and loot tables
  - some textures
  - the gorgon temple's structure pieces
  - convention tags

  Some of these files are used as they are, and some were changed for this port.

## This port

The Horizon port is by naqezis: <https://github.com/naqezis/iceandfire_rust>. It is conveyed under the same
terms as the work it comes from:

- the Ice and Fire licence for the whole;
- LGPL-3.0-or-later for the parts from Community Edition.

Every change is published there as source. Minecraft is a trademark of Mojang. This project contains no code,
assets or data from Minecraft; players bring their own copy of the game.
