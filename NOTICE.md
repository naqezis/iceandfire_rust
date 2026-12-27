# Notices

This is a Horizon (Rust) rewrite of **Ice and Fire** 2.1.13 for Minecraft 26.4.1. It is not made or endorsed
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

TheApple05 maintains the 26.4.1 fork. Changes from December 26, 2026 onward are published
as source at <https://github.com/TheApple05/iceandfire_rust> under the same terms.
The original port targeted Minecraft 26.3.

The fork adapts advancement definitions from the [original 2.1.13 beta 5 source](https://github.com/AlexModGuy/Ice_and_Fire/tree/d3a6fda1413942ab7d182a330b79d444e982765d).
The definitions in `data/iceandfire/advancement/` use the 26.4.1 predicate format, current item
and tag IDs, and the port's taming and projectile events. They retain the original Ice and Fire terms.

Minecraft is a trademark of Mojang. This project contains no code,
assets or data from Minecraft; players bring their own copy of the game.

### Loom patterns

The 19 banner and shield patterns in `assets/iceandfire/textures/entity/` are from the same
[Ice and Fire source revision](https://github.com/AlexModGuy/Ice_and_Fire/tree/d3a6fda1413942ab7d182a330b79d444e982765d/src/main/resources/assets/iceandfire/textures/entity).
The fork adapts their recipes and tags for the 26.4.1 loom. The pattern items refer to a vanilla
model provided by the game. The original Ice and Fire terms apply.

### Dragon equipment models

The horn, crystal and dragonbone bow variants use the original [Ice and Fire item textures and model transforms](https://github.com/AlexModGuy/Ice_and_Fire/tree/d3a6fda1413942ab7d182a330b79d444e982765d/src/main/resources/assets/iceandfire).
This fork adapts their model selection to the 26.4.1 item format. The original Ice and Fire terms apply.
