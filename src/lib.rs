//! Ice and Fire for Horizon.
//!
//! A rewrite of Ice and Fire 2.1.13 (Forge 1.20.1, by Raptorfarian and Alexthe666) on Horizon's
//! mod API. Content (blocks, items, recipes, entity types) is data under `data/` and `assets/`;
//! this crate gives it behaviour.
/// The mod's id (`horizon-mod.toml`): its key mappings and its own screens are filed under it.
pub const MOD_ID: &str = "iceandfire_rust";

mod album;
mod anim;
mod armour3d;
mod arrows;
mod bestiary;
mod chains;
mod creature;
mod dragon;
mod dread_torch;
mod egg_in_ice;
mod enchant_bonus;
mod events;
mod frozen;
mod ice_spikes;
mod items;
mod menu;
mod models;
mod podium;
mod ride;
mod scepter;
mod skull;
mod tabula;
mod tide_trident;
mod tooltip_table;
mod tooltips;
mod weapons;
mod world;

use dragon::{egg, server, DragonKind};
use mod_api::{
    self, AttackEntityEvent, ClientHost, ClientTickPostEvent, EntityInteractEvent,
    EntityInvulnerabilityCheckEvent, EntityJoinLevelEvent, EntitySizeEvent, EntityTickListenedEvent, Host,
    LivingConversionPreEvent, LevelSide, EntityTickPreEvent, Flow, Hand, HearsProjectileImpactsEvent, HostSide, Hooks,
    InteractionResult, LivingChangeTargetEvent, LivingDamagePostEvent, LivingIncomingDamageEvent, LevelRandomHost,
    LivingDeathEvent, PlayerLoggedInEvent, FinalizeSpawnEvent, MobSpawnPlacementCheckEvent,
    MenuClosedEvent, ProjectileImpactEvent, RegisterEntityRenderersEvent, Registrar, RegistrationContext,
    RenderLivingPostEvent, ScreenClosingEvent, ScreenRenderPostEvent, ServerHost, ServerStoppedEvent,
    ServerTickEvent,
    Text, UseItemOnBlockEvent, UsePhase,
};
use creature::{amphithere, cockatrice, dread, hippogryph};

#[derive(Default)]
struct Mod;

/// The vanilla spawner's block entity type and the dread spawner (`BlockDreadSpawner`, a
/// `SpawnerBlock`), which holds one: kept from `register` for `block_entity_type_add_blocks`.
static SPAWNER: std::sync::OnceLock<(mod_api::BlockEntityTypeKey, mod_api::BlockKey)> = std::sync::OnceLock::new();
/// The ghost chest holds a trapped chest's block entity (`TileEntityGhostChest` is a chest's).

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// What the mod asks of the game at load: the particles of the dragons' breath, the dragons'
    /// attributes, and the rider's keys and the payload they travel in.
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        dragon::controls::register(r);
        creature::ghost_sword::register(r);
        dragon::inventory::register(r);
        dragon::camera::register(r);
        weapons::register(r);
        tooltips::register(r);
        dragon::tools::register(r);
        scepter::register(r);
        arrows::register(r);
        tide_trident::register(r);
        items::register(r);
        creature::statue::register(r);
        let _ = creature::gorgon::PARTICLE.set(r.particle_key("minecraft:dust"));
        let _ = creature::gorgon::CLOUD.set(r.particle_key("minecraft:cloud"));
        let _ = creature::pixie::PARTICLE.set(r.particle_key("minecraft:dust"));
        world::returning::register(r);
        let _ = frozen::BLOCK_PARTICLE.set(r.particle_key("minecraft:block"));
        creature::hippogryph_menu::register(r);
        menu::register(r);
        let keys = [r.particle_key("minecraft:flame"), r.particle_key("minecraft:snowflake"), r.particle_key("minecraft:electric_spark")];
        let _ = dragon::breath::PARTICLES.set(keys);
        // A content living type has no attribute row of its own: declare it from the wolf's, then
        // give it what the wolf lacks here, the scale a dragon grows by (`getScale`) and armour.
        let base = |health: f64, speed: f64| {
            vec![
                ("minecraft:max_health".to_owned(), health),
                ("minecraft:movement_speed".to_owned(), speed),
                ("minecraft:attack_damage".to_owned(), 1.0),
                ("minecraft:follow_range".to_owned(), 64.0),
            ]
        };
        for kind in DragonKind::ALL {
            let id = kind.entity_type();
            let _ = r.declare_entity_attributes(id, "minecraft:wolf", base(20.0, 0.15));
            let _ = r.modify_entity_attributes(
                id,
                vec![("minecraft:scale".to_owned(), Some(1.0)), ("minecraft:armor".to_owned(), Some(4.0))],
            );
        }
        // The dragons' roosts: a structure type of the mod's own (`worldgen/structure/*_roost.json`).
        let keys = std::sync::Arc::new(world::roost::Keys::resolve(r));
        r.register_structure_type("iceandfire:dragon_roost", world::roost::Roost { keys });
        // And their caves, deep under the same lands (`worldgen/structure/*_cave.json`).
        let keys = std::sync::Arc::new(world::cave::Keys::resolve(r));
        r.register_structure_type("iceandfire:dragon_cave", world::cave::Cave { keys });
        // The cyclopes' caves on the beaches, and those that wander the plains.
        let keys = std::sync::Arc::new(world::cyclops_cave::Keys::resolve(r));
        r.register_structure_type("iceandfire:cyclops_cave", world::cyclops_cave::CyclopsCave { keys });
        r.register_structure_type("iceandfire:wandering_cyclops", world::cyclops_cave::WanderingCyclops);
        r.register_structure_type("iceandfire:stymphalian_birds", world::stymphalian_flock::StymphalianBirds);
        r.register_structure_type("iceandfire:death_worm", world::deathworm_spawn::DeathWorms);
        let hippocampi = world::hippocampus_spawn::Hippocampi::new(r);
        r.register_structure_type("iceandfire:hippocampi", hippocampi);
        // Dead dragons the world is made with (`SpawnDragonSkeleton`).
        for kind in dragon::DragonKind::ALL {
            let name = format!("iceandfire:{}_dragon_skeleton", kind.prefix());
            r.register_structure_type(&name, world::dragon_skeleton::Skeletons { kind });
        }
        let _ = creature::hippocampus::PARTICLES.set([r.particle_key("minecraft:heart"), r.particle_key("minecraft:happy_villager")]);
        // The sirens: their islands, splashes, song notes and the charm's hearts, the client's word
        // of a charm, and the siren flute.
        let island_keys = std::sync::Arc::new(world::siren_island::Keys::resolve(r));
        r.register_structure_type("iceandfire:siren_island", world::siren_island::SirenIslands { keys: island_keys });
        let _ = creature::siren::PARTICLES.set([
            r.particle_key("minecraft:splash"),
            r.particle_key("minecraft:bubble"),
            r.particle_key("iceandfire:siren_music"),
        ]);
        let _ = creature::siren_charm::PARTICLES.set([r.particle_key("minecraft:heart")]);
        // The sea serpents: their spawns in the oceans, their bubbles, the bubble of their breath
        // and the hearts of their love; the wolf's row with Ice and Fire's values (`bakeAttributes`),
        // its armour, step and aim's scale, which its size changes.
        let serpents = world::sea_serpent_spawn::SeaSerpents::new(r);
        r.register_structure_type("iceandfire:sea_serpents", serpents);
        let _ = creature::sea_serpent::PARTICLES.set([
            r.particle_key("minecraft:bubble"),
            r.particle_key("iceandfire:serpent_bubble"),
            r.particle_key("minecraft:heart"),
        ]);
        let _ = r.declare_entity_attributes(
            "iceandfire:sea_serpent",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), 20.0),
                ("minecraft:movement_speed".to_owned(), 0.15),
                ("minecraft:attack_damage".to_owned(), 4.0),
                ("minecraft:follow_range".to_owned(), 128.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::sea_serpent::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(3.0)),
                ("minecraft:step_height".to_owned(), Some(0.6)),
                ("minecraft:scale".to_owned(), Some(1.0)),
            ],
        );
        // The hydras: their caves in the swamps, their poison spit, the blood of a cut-off head and
        // the bubbles of spit in water; the wolf's row with Ice and Fire's values (`bakeAttributes`,
        // the mob's follow range) and its aim's scale.
        let hydra_keys = std::sync::Arc::new(world::hydra_cave::Keys::resolve(r));
        r.register_structure_type("iceandfire:hydra_cave", world::hydra_cave::HydraCaves { keys: hydra_keys });
        let _ = creature::hydra::PARTICLES.set([
            r.particle_key("iceandfire:hydra_breath"),
            r.particle_key("iceandfire:blood"),
            r.particle_key("minecraft:bubble"),
        ]);
        let _ = r.declare_entity_attributes(
            "iceandfire:hydra",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), creature::hydra::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.3),
                ("minecraft:attack_damage".to_owned(), 3.0),
                ("minecraft:follow_range".to_owned(), 16.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::hydra::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(1.0)),
                ("minecraft:step_height".to_owned(), Some(0.6)),
                ("minecraft:scale".to_owned(), Some(creature::hydra::PICK_SCALE)),
            ],
        );
        // The myrmex: the wandering trader's row with each caste's values (`bakeAttributes`), the
        // block they step up (`setMaxUpStep(1)`), their jump (`getJumpPower`) and their aim's
        // scale; the egg the wolf's, as the dragon egg.
        for caste in creature::myrmex::Caste::ALL {
            let s = caste.stats();
            let _ = r.declare_entity_attributes(
                caste.id(),
                "minecraft:wandering_trader",
                vec![
                    ("minecraft:max_health".to_owned(), s.health),
                    ("minecraft:movement_speed".to_owned(), s.speed),
                    ("minecraft:attack_damage".to_owned(), s.attack),
                    ("minecraft:follow_range".to_owned(), s.follow),
                ],
            );
            let _ = r.modify_entity_attributes(
                caste.id(),
                vec![
                    ("minecraft:armor".to_owned(), Some(s.armor)),
                    ("minecraft:step_height".to_owned(), Some(1.0)),
                    ("minecraft:jump_strength".to_owned(), Some(0.52)),
                    ("minecraft:scale".to_owned(), Some(creature::myrmex::pick_scale(caste, 2))),
                ],
            );
        }
        let _ = r.declare_entity_attributes("iceandfire:myrmex_egg", "minecraft:wolf", base(10.0, 0.0));
        let _ = r.modify_entity_attributes(creature::myrmex::egg::TYPE, vec![("minecraft:scale".to_owned(), Some(0.75))]);
        // The swarmer: the trader's row with its own values (`EntityMyrmexSwarmer.bakeAttributes`)
        // and its size; the swarm items call five up.
        let _ = r.declare_entity_attributes(
            "iceandfire:myrmex_swarmer",
            "minecraft:wandering_trader",
            vec![
                ("minecraft:max_health".to_owned(), 5.0),
                ("minecraft:movement_speed".to_owned(), 0.35),
                ("minecraft:attack_damage".to_owned(), 2.0),
                ("minecraft:follow_range".to_owned(), 64.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::myrmex::swarmer::TYPE,
            vec![("minecraft:armor".to_owned(), Some(0.0)), ("minecraft:scale".to_owned(), Some(creature::myrmex::swarmer::SIZE[0] as f64 / 0.6))],
        );
        for swarm in ["iceandfire:myrmex_desert_swarm", "iceandfire:myrmex_jungle_swarm"] {
            let key = r.item_key(swarm);
            r.attach_item_part(key, "myrmex_swarm", std::sync::Arc::new(creature::myrmex::swarmer::SwarmPart));
        }
        let _ = creature::myrmex::PARTICLES.set([r.particle_key("minecraft:happy_villager"), r.particle_key("minecraft:heart")]);
        creature::myrmex::register(r);
        bestiary::register(r);
        skull::register(r);
        podium::register(r);
        // 7b1: the egg in ice, the ice spikes and the dread torch's snowflakes.
        egg_in_ice::register(r);
        dragon::melee::register(r);
        dragon::charge::register(r);
        dragon::corpse::register(r);
        ice_spikes::register(r);
        let _ = dread_torch::PARTICLE.set(r.particle_key("iceandfire:dread_torch"));
        creature::siren_charm::register(r);
        let flute = r.item_key(creature::siren_charm::FLUTE);
        r.attach_item_part(flute, "siren_flute", std::sync::Arc::new(creature::siren_charm::SirenFlutePart));
        let keys = std::sync::Arc::new(world::pixie_village::Keys::resolve(r));
        r.register_structure_type("iceandfire:pixie_village", world::pixie_village::PixieVillage { keys });
        let hive_keys = std::sync::Arc::new(world::myrmex_hive::HiveKeys::resolve(r));
        r.register_structure_type("iceandfire:myrmex_hive_desert", world::myrmex_hive::MyrmexHives { jungle: false, keys: hive_keys.clone() });
        r.register_structure_type("iceandfire:myrmex_hive_jungle", world::myrmex_hive::MyrmexHives { jungle: true, keys: hive_keys });
        let _ = r.declare_entity_attributes("iceandfire:dragon_egg", "minecraft:wolf", base(10.0, 0.0));
        // Trolls spawn on the ground in the dark, as monsters do (`SpawnPlacements` of `EntityTroll`).
        let _ = r.declare_spawn_placement("iceandfire:troll", mod_api::SpawnPlacementRule {
            placement: mod_api::SpawnPlacementType::OnGround,
            heightmap: mod_api::Heightmap::MotionBlockingNoLeaves,
            spawnable_on: None,
            light: mod_api::SpawnLight::Dark,
            biome_tag: None,
        });
        let _ = r.modify_entity_attributes(egg::EGG_TYPE, vec![("minecraft:scale".to_owned(), Some(0.75))]);
        // The hippogryph: the wolf's row with Ice and Fire's values, and the armour its gear
        // gives and the full block it steps up (`setMaxUpStep(1)`).
        let _ = r.declare_entity_attributes(
            "iceandfire:hippogryph",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), hippogryph::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.3),
                ("minecraft:attack_damage".to_owned(), 5.0),
                ("minecraft:follow_range".to_owned(), 32.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            hippogryph::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(0.0)),
                ("minecraft:step_height".to_owned(), Some(1.0)),
                ("minecraft:scale".to_owned(), Some(hippogryph::PICK_SCALE)),
            ],
        );
        // The hippocampus: the wolf's row with Ice and Fire's values (`bakeAttributes`, the mob's
        // follow range), the armour its gear gives, the full block it steps up and its aim's scale.
        let _ = r.declare_entity_attributes(
            "iceandfire:hippocampus",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), creature::hippocampus::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.3),
                ("minecraft:attack_damage".to_owned(), 1.0),
                ("minecraft:follow_range".to_owned(), 16.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::hippocampus::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(0.0)),
                ("minecraft:step_height".to_owned(), Some(1.0)),
                ("minecraft:scale".to_owned(), Some(creature::hippocampus::PICK_SCALE)),
            ],
        );
        // The siren: the wolf's row with Ice and Fire's values (`bakeAttributes`, the mob's follow
        // range), the full block it steps up and its aim's scale.
        let _ = r.declare_entity_attributes(
            "iceandfire:siren",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), creature::siren::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.25),
                ("minecraft:attack_damage".to_owned(), 6.0),
                ("minecraft:follow_range".to_owned(), 16.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::siren::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(0.0)),
                ("minecraft:step_height".to_owned(), Some(1.0)),
                ("minecraft:scale".to_owned(), Some(creature::siren::PICK_SCALE)),
            ],
        );
        // The troll's row (its type's values over the zombie's), so its scale can be given.
        let _ = r.declare_entity_attributes(
            "iceandfire:troll",
            "minecraft:zombie",
            vec![
                ("minecraft:max_health".to_owned(), 50.0),
                ("minecraft:movement_speed".to_owned(), 0.35),
                ("minecraft:attack_damage".to_owned(), 10.0),
                ("minecraft:knockback_resistance".to_owned(), 1.0),
                ("minecraft:armor".to_owned(), 9.0),
                ("minecraft:spawn_reinforcements".to_owned(), 0.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::troll::TYPE,
            vec![("minecraft:scale".to_owned(), Some(creature::troll::PICK_SCALE))],
        );
        // Hippogryphs spawn on any solid ground of their lands, in any light (`checkMobSpawnRules`).
        let _ = r.declare_spawn_placement("iceandfire:hippogryph", mod_api::SpawnPlacementRule {
            placement: mod_api::SpawnPlacementType::OnGround,
            heightmap: mod_api::Heightmap::MotionBlockingNoLeaves,
            spawnable_on: None,
            light: mod_api::SpawnLight::Any,
            biome_tag: None,
        });
        let _ = hippogryph::PARTICLES.set([r.particle_key("minecraft:heart"), r.particle_key("minecraft:enchant")]);
        let egg_item = r.item_key("iceandfire:hippogryph_egg");
        r.attach_item_part(egg_item, "hippogryph_egg", std::sync::Arc::new(hippogryph::EggPart));
        // The cockatrice: the wolf's row with Ice and Fire's values, and its aim's scale.
        let _ = r.declare_entity_attributes(
            "iceandfire:cockatrice",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), cockatrice::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.4),
                ("minecraft:attack_damage".to_owned(), 5.0),
                ("minecraft:follow_range".to_owned(), 64.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            cockatrice::TYPE,
            vec![("minecraft:armor".to_owned(), Some(2.0)), ("minecraft:scale".to_owned(), Some(cockatrice::PICK_SCALE))],
        );
        // Cockatrices spawn on any solid ground of the savannas, in any light (`checkMobSpawnRules`).
        let _ = r.declare_spawn_placement("iceandfire:cockatrice", mod_api::SpawnPlacementRule {
            placement: mod_api::SpawnPlacementType::OnGround,
            heightmap: mod_api::Heightmap::MotionBlockingNoLeaves,
            spawnable_on: None,
            light: mod_api::SpawnLight::Any,
            biome_tag: None,
        });
        let _ = cockatrice::PARTICLES.set([r.particle_key("minecraft:heart"), r.particle_key("minecraft:damage_indicator")]);
        let rotten = r.item_key(cockatrice::ROTTEN_EGG);
        r.attach_item_part(rotten, "rotten_egg", std::sync::Arc::new(cockatrice::RottenEggPart));
        let blindfold = r.item_key(cockatrice::BLINDFOLD);
        r.attach_item_part(blindfold, "blindfold", std::sync::Arc::new(cockatrice::BlindfoldPart));
        // The amphithere: the wolf's row with Ice and Fire's values, the block it steps up
        // (`setMaxUpStep(1F)`) and its aim's scale.
        let _ = r.declare_entity_attributes(
            "iceandfire:amphithere",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), amphithere::MAX_HEALTH as f64),
                ("minecraft:movement_speed".to_owned(), 0.4),
                ("minecraft:attack_damage".to_owned(), 7.0),
                ("minecraft:follow_range".to_owned(), 32.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            amphithere::TYPE,
            vec![("minecraft:step_height".to_owned(), Some(1.0)), ("minecraft:scale".to_owned(), Some(amphithere::PICK_SCALE))],
        );
        // Amphitheres spawn on the canopy (`NO_RESTRICTIONS` on the motion-blocking heightmap),
        // over leaves, logs or grass (`canAmphithereSpawnOn`), in any light.
        let _ = r.declare_spawn_placement("iceandfire:amphithere", mod_api::SpawnPlacementRule {
            placement: mod_api::SpawnPlacementType::NoRestrictions,
            heightmap: mod_api::Heightmap::MotionBlocking,
            spawnable_on: Some("iceandfire:amphithere_spawnable_on".to_owned()),
            light: mod_api::SpawnLight::Any,
            biome_tag: None,
        });
        let _ = amphithere::PARTICLES.set([r.particle_key("minecraft:heart")]);
        // The dread mobs: the zombie's row with Ice and Fire's values (`bakeAttributes`), and no
        // zombie reinforcements.
        let dread_rows: [(&str, f64, f64, f64, f64, f64); 7] = [
            ("dread_lich", 50.0, 0.3, 1.0, 128.0, 2.0),
            ("dread_thrall", 20.0, 0.2, 2.0, 128.0, 2.0),
            ("dread_ghoul", 30.0, 0.35, 5.0, 128.0, 4.0),
            ("dread_beast", 30.0, 0.45, 4.0, 128.0, 1.0),
            ("dread_scuttler", 40.0, 0.34, 7.0, 12.0, 10.0),
            ("dread_knight", 40.0, 0.25, 2.0, 128.0, 20.0),
            // `EntityDreadHorse.bakeAttributes`: a horse's, with its own health, speed and armour.
            ("dread_horse", 25.0, 0.3, 2.0, 16.0, 4.0),
        ];
        for (path, health, speed, attack, follow, armor) in dread_rows {
            let _ = r.declare_entity_attributes(
                &format!("iceandfire:{path}"),
                "minecraft:zombie",
                vec![
                    ("minecraft:max_health".to_owned(), health),
                    ("minecraft:movement_speed".to_owned(), speed),
                    ("minecraft:attack_damage".to_owned(), attack),
                    ("minecraft:follow_range".to_owned(), follow),
                    ("minecraft:armor".to_owned(), armor),
                    ("minecraft:spawn_reinforcements".to_owned(), 0.0),
                ],
            );
        }
        // The creatures whose aim (`minecraft:scale`), armour or step their code sets: a content
        // type has no attribute row of its own, and without one those writes do nothing (the
        // client then aims at the template's own box). The rows hold their types' values.
        let zombie_rows: [(&str, f64, f64, f64, f64, f64); 3] = [
            ("cyclops", 150.0, 0.35, 15.0, 32.0, 20.0),
            ("ghost", 30.0, 0.15, 3.0, 64.0, 1.0),
            ("stymphalian_bird", 24.0, 0.3, 6.0, 64.0, 4.0),
        ];
        for (path, health, speed, attack, follow, armor) in zombie_rows {
            let _ = r.declare_entity_attributes(
                &format!("iceandfire:{path}"),
                "minecraft:zombie",
                vec![
                    ("minecraft:max_health".to_owned(), health),
                    ("minecraft:movement_speed".to_owned(), speed),
                    ("minecraft:attack_damage".to_owned(), attack),
                    ("minecraft:follow_range".to_owned(), follow),
                    ("minecraft:armor".to_owned(), armor),
                    ("minecraft:spawn_reinforcements".to_owned(), 0.0),
                ],
            );
        }
        let _ = r.modify_entity_attributes(
            creature::cyclops::TYPE,
            vec![
                ("minecraft:step_height".to_owned(), Some(2.5)),
                ("minecraft:scale".to_owned(), Some(creature::cyclops::PICK_SCALE)),
            ],
        );
        let _ = r.modify_entity_attributes(creature::ghost::TYPE, vec![("minecraft:scale".to_owned(), Some(creature::ghost::PICK_SCALE))]);
        let _ = r.modify_entity_attributes(
            creature::stymphalian::TYPE,
            vec![("minecraft:scale".to_owned(), Some(creature::stymphalian::PICK_SCALE))],
        );
        let _ = r.declare_entity_attributes(
            "iceandfire:pixie",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), 10.0),
                ("minecraft:movement_speed".to_owned(), 0.25),
                ("minecraft:follow_range".to_owned(), 16.0),
            ],
        );
        // The wolf's 0.6 is the pixie's 0.4 x 0.8 box at 0.94.
        let _ = r.modify_entity_attributes(creature::pixie::TYPE, vec![("minecraft:scale".to_owned(), Some(0.8 / 0.85))]);
        let _ = r.declare_entity_attributes(
            "iceandfire:deathworm",
            "minecraft:wolf",
            vec![
                ("minecraft:max_health".to_owned(), 10.0),
                ("minecraft:movement_speed".to_owned(), 0.15),
                ("minecraft:attack_damage".to_owned(), 3.0),
                ("minecraft:follow_range".to_owned(), 64.0),
            ],
        );
        let _ = r.modify_entity_attributes(
            creature::deathworm::TYPE,
            vec![
                ("minecraft:armor".to_owned(), Some(3.0)),
                ("minecraft:step_height".to_owned(), Some(1.0)),
                ("minecraft:scale".to_owned(), Some(1.0)),
            ],
        );
        let _ = r.declare_entity_attributes(
            "iceandfire:stone_statue",
            "minecraft:parrot",
            vec![
                ("minecraft:max_health".to_owned(), 20.0),
                ("minecraft:movement_speed".to_owned(), 0.0),
                ("minecraft:flying_speed".to_owned(), 0.0),
            ],
        );
        let _ = r.modify_entity_attributes(creature::statue::TYPE, vec![("minecraft:scale".to_owned(), Some(1.0))]);
        // The skulls set out as trophies (`EntityMobSkull`, `EntityDragonSkull`): 10 health, still.
        for name in ["mob_skull", "dragon_skull"] {
            let _ = r.declare_entity_attributes(
                &format!("iceandfire:{name}"),
                "minecraft:parrot",
                vec![
                    ("minecraft:max_health".to_owned(), 10.0),
                    ("minecraft:movement_speed".to_owned(), 0.0),
                    ("minecraft:flying_speed".to_owned(), 0.0),
                ],
            );
        }
        // A beast's and a scuttler's size is their scale (`getScale`, saved as `DreadScale`).
        for id in [dread::BEAST, dread::SCUTTLER] {
            let _ = r.modify_entity_attributes(id, vec![("minecraft:scale".to_owned(), Some(1.0))]);
        }
        let _ = dread::PARTICLES.set([r.particle_key("minecraft:block"), r.particle_key("minecraft:snowflake")]);
        // Liches spawn on the ground (`SpawnPlacements` of `EntityDreadLich`, whose rule asks no
        // light of its own: the monster's walk target keeps it to the dark), one try in 30
        // (`mob_spawn_placement_check`).
        let _ = r.declare_spawn_placement("iceandfire:dread_lich", mod_api::SpawnPlacementRule {
            placement: mod_api::SpawnPlacementType::OnGround,
            heightmap: mod_api::Heightmap::MotionBlockingNoLeaves,
            spawnable_on: None,
            light: mod_api::SpawnLight::Any,
            biome_tag: None,
        });
        // The dragonforge's core: its block entity, container, menu and screen.
        world::dragonforge::register(r);
        world::pixie_home::register(r);
        world::graveyard::register(r);
        // The dread spawner is a spawner, with the vanilla spawner's block entity.
        let _ = SPAWNER.set((r.block_entity_type_key("minecraft:mob_spawner"), r.block_key("iceandfire:dread_spawner")));
        // The mausoleum's dreadwood door opens to a dread key.
        let lock = r.block_key("iceandfire:dreadwood_planks_lock");
        r.attach_block_part(lock, "dread_lock", std::sync::Arc::new(world::mausoleum::LockPart));
        // A thrall's chainmail helmet keeps the sun off and takes no wear for it.
        let helmet = r.item_key("minecraft:chainmail_helmet");
        r.attach_item_part(helmet, "dread_helmet", std::sync::Arc::new(dread::HelmetPart));
        // The dread lich's skull trails snowflakes (`Dread_Torch`); the lich staff shoots skulls.
        let _ = dread::skull::PARTICLE.set(r.particle_key("minecraft:snowflake"));
        let staff = r.item_key(dread::skull::STAFF);
        r.attach_item_part(staff, "lich_staff", std::sync::Arc::new(dread::skull::StaffPart));
        let wand = r.item_key(creature::pixie_wand::WAND);
        r.attach_item_part(wand, "pixie_wand", std::sync::Arc::new(creature::pixie_wand::WandPart));
        let bundle = r.item_key(creature::stymphalian::BUNDLE);
        r.attach_item_part(bundle, "stymphalian_feather_bundle", std::sync::Arc::new(creature::stymphalian::BundlePart));
        let _ = creature::deathworm::PARTICLES.set([r.particle_key("minecraft:block"), r.particle_key("minecraft:happy_villager"), r.particle_key("minecraft:item")]);
        for (egg, giant) in [(creature::deathworm::EGG, false), (creature::deathworm::EGG_GIANT, true)] {
            let key = r.item_key(egg);
            r.attach_item_part(key, "deathworm_egg", std::sync::Arc::new(hippogryph::WormEggPart(giant)));
        }
        creature::deathworm_gauntlet::register(r);
    }

    /// A player joined: say the mod is loaded.
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        let line = format!("Ice and Fire (Horizon port) is loaded. Welcome, {}!", event.name);
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(host, Text::literal(line));
        }
    }

    /// Without this the game tells no entity's tick.
    fn entity_tick_listened(&self, _host: &mut dyn ServerHost, event: &mut EntityTickListenedEvent) {
        event.listened = true;
    }

    /// Dragons grow, fly and breathe; eggs incubate. Their template's tick still runs.
    fn entity_tick_pre(&self, host: &mut dyn ServerHost, event: &mut EntityTickPreEvent<'_>) -> Flow {
        if !event.kind.starts_with("iceandfire:") {
            if event.kind == "minecraft:chicken" {
                cockatrice::chicken_tick(host, event.entity);
            }
            return Flow::Continue;
        }
        creature::goals::ticked(event.entity);
        if let Some(kind) = DragonKind::of_type(event.kind) {
            server::tick(host, event.entity, kind);
        } else if event.kind == egg::EGG_TYPE {
            egg::tick(host, event.entity);
        } else if skull::is_type(event.kind) {
            skull::tick(host, event.entity, event.kind);
        } else if event.kind == creature::troll::TYPE {
            let age = host.entity(event.entity).and_then(|e| e.tick_count(&*host)).unwrap_or(0).max(0) as u64;
            creature::troll::tick(host, event.entity, age);
        } else if event.kind == hippogryph::TYPE {
            hippogryph::tick(host, event.entity);
        } else if event.kind == cockatrice::TYPE {
            cockatrice::tick(host, event.entity);
        } else if event.kind == amphithere::TYPE {
            amphithere::tick(host, event.entity);
        } else if dread::is_dread(event.kind) {
            dread::tick(host, event.entity, event.kind);
        } else if event.kind == creature::gorgon::TYPE {
            creature::gorgon::tick(host, event.entity);
        } else if event.kind == creature::statue::TYPE {
            creature::statue::tick(host, event.entity);
        } else if event.kind == creature::cyclops::TYPE {
            creature::cyclops::tick(host, event.entity);
        } else if event.kind == creature::pixie::TYPE {
            creature::pixie::tick(host, event.entity);
        } else if event.kind == creature::ghost::TYPE {
            creature::ghost::tick(host, event.entity);
        } else if event.kind == creature::stymphalian::TYPE {
            creature::stymphalian::tick(host, event.entity);
        } else if event.kind == creature::deathworm::TYPE {
            creature::deathworm::tick(host, event.entity);
        } else if event.kind == creature::hippocampus::TYPE {
            creature::hippocampus::tick(host, event.entity);
        } else if event.kind == creature::siren::TYPE {
            creature::siren::tick(host, event.entity);
        } else if event.kind == creature::sea_serpent::TYPE {
            creature::sea_serpent::tick(host, event.entity);
        } else if event.kind == creature::hydra::TYPE {
            creature::hydra::tick(host, event.entity);
        } else if creature::myrmex::Caste::of(event.kind).is_some() {
            creature::myrmex::tick(host, event.entity);
        } else if event.kind == creature::myrmex::egg::TYPE {
            creature::myrmex::egg::tick(host, event.entity);
        } else if event.kind == creature::myrmex::swarmer::TYPE {
            creature::myrmex::swarmer::tick(host, event.entity);
        }
        Flow::Continue
    }

    /// The owner mounts, orders and feeds their dragon; nobody tames a wild one with a bone.
    fn entity_interact(&self, host: HostSide, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
        // Everything here is the server's.
        let HostSide::Server(host) = host else { return None };
        // The game tells one click twice (its `interact_at` and `interact`): the first answer
        // stands for the second, or a meal would be eaten and a chain put on twice.
        let key = events::click_key(host, event.entity as u32, event.hand);
        if let Some(answer) = events::repeated_click(key) {
            return Some(answer);
        }
        let answer = interact_once(host, event);
        if let Some(answer) = answer {
            events::note_click(key, answer);
        }
        answer
    }

    fn register_select_item_model_property(
        &self,
        _context: &RegistrationContext,
        event: &mut mod_api::RegisterSelectItemModelPropertyEvent<'_>,
    ) {
        event.properties.push(dragon::tools::BINDING_PROPERTY.into());
    }

    fn item_model_select_property(&self, _host: &dyn ClientHost, event: &mut mod_api::ItemModelSelectPropertyEvent<'_>) {
        if event.property == dragon::tools::BINDING_PROPERTY {
            *event.value = dragon::tools::custom_data_ref(event.stack).and_then(dragon::tools::binding_model).map(str::to_owned);
        }
    }

    fn edit_creative_mode_tab_contents(&self, host: &dyn mod_api::Host, event: &mut mod_api::EditCreativeModeTabContentsEvent<'_>) {
        creature::hide_legacy_eggs(host, event);
    }

    /// A dragon egg item places its egg; Ice and Fire's spawn eggs spawn their mobs.
    fn use_item_on_block(&self, host: HostSide, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        if event.phase != UsePhase::ItemAfterBlock {
            return Flow::Continue;
        }
        let HostSide::Server(host) = host else { return Flow::Continue };
        if egg::place(host, event.click) || creature::myrmex::egg::place(host, event.click) || creature::spawn_egg(host, event.click) {
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// A hit breaks a dragon egg back into its item.
    fn attack_entity(&self, host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        // A troll weapon strikes only at full swing (`ItemTrollWeapon.onLeftClickEntity`).
        if weapons::troll_blow_refused(host) {
            return Flow::Cancel;
        }
        if event.kind == egg::EGG_TYPE {
            egg::break_egg(host, event.entity as u32);
            return Flow::Cancel;
        }
        // A skull set out turns back into its item (`EntityMobSkull.hurt`).
        if skull::is_type(event.kind) {
            skull::turn_into_item(host, event.entity as u32);
            return Flow::Cancel;
        }
        // A statue only cracks under a pickaxe.
        if creature::is_statue(event.entity as u32) {
            creature::statue::hit(host, event.entity as u32);
            return Flow::Cancel;
        }
        // A sheep struck: the cyclopes near the striker come for them.
        if host.entity_type_in_tag(event.kind, "iceandfire:sheep")
            && let Some(player) = host.players().acting_player()
        {
            creature::cyclops::sheep_hurt(host, player.entity());
        }
        Flow::Continue
    }

    /// Dragons never take fall damage, and each kind shrugs off its own element
    /// (`fireImmune()` for fire dragons; ice dragons don't freeze, lightning dragons aren't struck).
    fn entity_invulnerability_check(&self, _level: LevelSide, event: &mut EntityInvulnerabilityCheckEvent<'_>) {
        let t = event.source.damage_type;
        if creature::is_statue(event.entity as u32) && !t.ends_with("generic_kill") && !t.ends_with("out_of_world") {
            event.invulnerable = true;
            return;
        }
        if event.kind == creature::troll::TYPE && creature::troll::immune(t) {
            event.invulnerable = true;
            return;
        }
        // A hippogryph never takes fall damage (`checkFallDamage` does nothing), nor its rider's hits.
        if event.kind == hippogryph::TYPE
            && (t.ends_with("fall") || hippogryph::ridden_by(event.entity as u32, event.source.causing))
        {
            event.invulnerable = true;
            return;
        }
        // An amphithere never takes fall damage (`checkFallDamage` does nothing), nor its
        // owner's hits from its back.
        if event.kind == amphithere::TYPE
            && (t.ends_with("fall") || amphithere::ridden_by(event.entity as u32, event.source.causing))
        {
            event.invulnerable = true;
            return;
        }
        // A ghost shrugs off fire, walls, cacti, water, falling blocks and berry bushes.
        if event.kind == creature::ghost::TYPE && creature::ghost::immune(t) {
            event.invulnerable = true;
            return;
        }
        // A stymphalian bird takes no fall damage.
        if event.kind == creature::stymphalian::TYPE && creature::stymphalian::immune(t) {
            event.invulnerable = true;
            return;
        }
        // A death worm takes nothing from walls, falling blocks, falls or its rider.
        if event.kind == creature::deathworm::TYPE
            && (creature::deathworm::immune(t) || creature::deathworm::ridden_by(event.entity as u32, event.source.causing))
        {
            event.invulnerable = true;
            return;
        }
        // A pixie takes no fall damage, none from its owner, and none in a wall while its owner
        // is near.
        if event.kind == creature::pixie::TYPE && creature::pixie::guarded(event.entity as u32, t, event.source.causing) {
            event.invulnerable = true;
            return;
        }
        // A sea serpent takes nothing from falls, drowning, walls, lava or flames.
        if event.kind == creature::sea_serpent::TYPE && creature::sea_serpent::immune(t) {
            event.invulnerable = true;
            return;
        }
        // A cockatrice is never hurt in a wall (`hurt`: `inWall` does nothing).
        if event.kind == cockatrice::TYPE && t.ends_with("in_wall") {
            event.invulnerable = true;
            return;
        }
        let Some(kind) = DragonKind::of_type(event.kind) else { return };
        let t = event.source.damage_type.strip_prefix("minecraft:").unwrap_or(event.source.damage_type);
        // `hurt`: no dragon takes harm from a wall, a falling block or crowding (a baby on a
        // shoulder sits half in a wall when its carrier stands by one).
        let immune = t == "fall"
            || matches!(t, "in_wall" | "falling_block" | "cramming")
            || match kind {
                DragonKind::Fire => matches!(t, "in_fire" | "on_fire" | "lava" | "hot_floor" | "campfire" | "fireball" | "unattributed_fireball"),
                DragonKind::Ice => matches!(t, "freeze"),
                DragonKind::Lightning => matches!(t, "lightning_bolt"),
            };
        if immune {
            event.invulnerable = true;
        }
    }

    /// Dragons and their eggs are as big as their `minecraft:scale` (`LivingEntity.getDimensions`
    /// scales the box): the game's server keeps a mob's template box whatever its scale, so the
    /// size is given here, the wolf's 0.6 x 0.85 (eyes at 0.68) times the scale.
    fn entity_size(&self, host: &dyn Host, event: &mut EntitySizeEvent<'_>) {
        let Some(kind) = event.entity.kind(host).map(|k| k.id(host)) else { return };
        // The creatures' own sizes (`EntityType.Builder.sized`), their eyes at 0.85 of their height.
        if let Some(size) = creature::myrmex::size(event.entity.id()) {
            *event.size = size;
            return;
        }
        if kind == creature::myrmex::egg::TYPE {
            *event.size = [0.45, 0.55, 0.55 * 0.85];
            return;
        }
        if kind == creature::myrmex::swarmer::TYPE {
            let [w, h] = creature::myrmex::swarmer::SIZE;
            *event.size = [w, h, h * 0.85];
            return;
        }
        if kind == creature::troll::TYPE {
            *event.size = [1.2, 3.5, 3.5 * 0.85];
            return;
        }
        if kind == creature::gorgon::TYPE {
            *event.size = creature::gorgon::SIZE;
            return;
        }
        if kind == creature::cyclops::TYPE {
            *event.size = creature::cyclops::SIZE;
            return;
        }
        if kind == creature::pixie::TYPE {
            *event.size = creature::pixie::SIZE;
            return;
        }
        if kind == creature::ghost::TYPE {
            *event.size = creature::ghost::SIZE;
            return;
        }
        if kind == creature::stymphalian::TYPE {
            *event.size = creature::stymphalian::SIZE;
            return;
        }
        if kind == creature::deathworm::TYPE {
            *event.size = creature::deathworm::size(event.entity.id());
            return;
        }
        if kind == creature::hydra::TYPE {
            *event.size = creature::hydra::SIZE;
        }
        if kind == creature::siren::TYPE {
            *event.size = creature::siren::SIZE;
            return;
        }
        if kind == creature::sea_serpent::TYPE {
            if let Some(size) = creature::sea_serpent::size(event.entity.id()) {
                *event.size = size;
            }
            return;
        }
        if kind == creature::hippocampus::TYPE {
            let s = if host.living(event.entity).and_then(|l| l.baby(host)).unwrap_or(false) { 0.5 } else { 1.0 };
            let [w, h, e] = creature::hippocampus::SIZE;
            *event.size = [w * s, h * s, e * s];
            return;
        }
        if kind == creature::pixie_wand::CHARGE {
            *event.size = creature::pixie_wand::SIZE;
            return;
        }
        if kind == creature::ghost_sword::TYPE {
            *event.size = creature::ghost_sword::SIZE;
            return;
        }
        if kind == creature::statue::TYPE {
            *event.size = creature::statue::size(event.entity.id());
            return;
        }
        if kind == skull::MOB_TYPE {
            *event.size = [0.85, 0.85, 0.85 * 0.85];
            return;
        }
        if kind == skull::DRAGON_TYPE {
            *event.size = [0.9, 0.65, 0.65 * 0.85];
            return;
        }
        if kind == hippogryph::TYPE {
            let s = if host.living(event.entity).and_then(|l| l.baby(host)).unwrap_or(false) { 0.5 } else { 1.0 };
            *event.size = [1.7 * s, 1.6 * s, 1.6 * 0.85 * s];
            return;
        }
        if kind == cockatrice::TYPE {
            *event.size = cockatrice::size(host.living(event.entity).and_then(|l| l.baby(host)).unwrap_or(false));
            return;
        }
        if kind == amphithere::TYPE {
            *event.size = amphithere::size(host.living(event.entity).and_then(|l| l.baby(host)).unwrap_or(false));
            return;
        }
        // The lich, the thrall and the ghoul stand as a player does (`sized(0.6F, 1.8F)`), the
        // beast and the scuttler as big as their size makes them; eyes at 0.85 of their height.
        if kind == dread::LICH || kind == dread::THRALL || kind == dread::GHOUL || kind == dread::KNIGHT {
            *event.size = [0.6, 1.8, 1.8 * 0.85];
            return;
        }
        // The dread horse is a skeleton horse's size, its eyes at 0.95 of its height.
        if kind == dread::HORSE {
            *event.size = [1.3964844, 1.6, 1.52];
            return;
        }
        if kind == dread::BEAST || kind == dread::SCUTTLER {
            let s = host.living(event.entity).and_then(|l| l.attribute_value(host, "minecraft:scale")).unwrap_or(1.0) as f32;
            let (w, h) = if kind == dread::BEAST { (1.2, 0.9) } else { (1.5, 1.3) };
            *event.size = [w * s, h * s, h * s * 0.85];
            return;
        }
        if DragonKind::of_type(&kind).is_none() && kind != egg::EGG_TYPE {
            return;
        }
        let Some(scale) = host.living(event.entity).and_then(|l| l.attribute_value(host, "minecraft:scale")) else { return };
        let s = scale as f32;
        *event.size = [0.6 * s, 0.85 * s, 0.68 * s];
    }

    /// A creature joins its level, spawned or loaded: Ice and Fire's goals and the rest of what
    /// it is beyond its template.
    fn entity_join_level(&self, host: &mut dyn ServerHost, event: &mut EntityJoinLevelEvent<'_>) -> Flow {
        creature::fear::join(host, event.entity, event.kind, event.pos, event.loaded_from_disk);
        creature::sheep::join(event.entity, event.kind, event.pos, event.loaded_from_disk);
        if dragon::DragonKind::of_type(event.kind).is_some() {
            dragon::server::join(host, event.entity);
            if event.loaded_from_disk {
                dragon::shoulder::join(host, event.entity);
            }
        }
        if event.kind == "minecraft:item" && !event.loaded_from_disk {
            weapons::item_joined(host, event.entity, event.pos);
        }
        if event.loaded_from_disk {
            if let Some(e) = host.entity(event.entity) {
                dragon::melee::join(host, e);
            }
            frozen::join(host, event.entity);
            chains::join(host, event.entity);
            creature::siren_charm::join(host, event.entity);
            if event.kind == "minecraft:arrow" {
                creature::stymphalian::adopt_feather(host, event.entity);
            }
            if event.kind == "minecraft:trident" {
                tide_trident::adopt(host, event.entity);
            }
        }
        if event.kind == creature::troll::TYPE {
            creature::troll::join(host, event.entity);
        } else if event.kind == hippogryph::TYPE {
            hippogryph::join(host, event.entity);
        } else if event.kind == cockatrice::TYPE {
            cockatrice::join(host, event.entity);
        } else if event.kind == amphithere::TYPE {
            amphithere::join(host, event.entity);
        } else if dread::is_dread(event.kind) {
            dread::join(host, event.entity, event.kind);
        } else if event.kind == dread::skull::TYPE {
            dread::skull::adopt(host, event.entity);
        } else if let Some(kind) = dragon::charge::kind_of_type(event.kind) {
            if event.loaded_from_disk {
                dragon::charge::adopt(host, event.entity, kind);
            }
        } else if event.kind == creature::gorgon::TYPE {
            creature::gorgon::join(host, event.entity);
        } else if event.kind == creature::statue::TYPE {
            creature::statue::join(host, event.entity);
        } else if skull::is_type(event.kind) {
            skull::join(host, event.entity);
        } else if event.kind == creature::cyclops::TYPE {
            creature::cyclops::join(host, event.entity);
        } else if event.kind == creature::ghost::TYPE {
            creature::ghost::join(host, event.entity);
        } else if event.kind == creature::stymphalian::TYPE {
            creature::stymphalian::join(host, event.entity);
        } else if event.kind == creature::deathworm::TYPE {
            creature::deathworm::join(host, event.entity);
        } else if event.kind == creature::hippocampus::TYPE {
            creature::hippocampus::join(host, event.entity);
        } else if event.kind == creature::siren::TYPE {
            creature::siren::join(host, event.entity);
        } else if event.kind == creature::sea_serpent::TYPE {
            creature::sea_serpent::join(host, event.entity, event.loaded_from_disk);
        } else if event.kind == creature::hydra::TYPE {
            creature::hydra::join(host, event.entity, event.loaded_from_disk);
        } else if creature::myrmex::Caste::of(event.kind).is_some() {
            creature::myrmex::join(host, event.entity, event.loaded_from_disk);
        } else if event.kind == creature::myrmex::egg::TYPE {
            creature::myrmex::egg::join(host, event.entity, event.loaded_from_disk);
        } else if event.kind == creature::myrmex::swarmer::TYPE {
            creature::myrmex::swarmer::join(host, event.entity);
        } else if event.kind == creature::pixie::TYPE {
            creature::pixie::join(host, event.entity);
        } else if event.kind == creature::pixie_wand::CHARGE && event.loaded_from_disk {
            creature::pixie_wand::adopt(host, event.entity);
        } else if event.kind == creature::ghost_sword::TYPE {
            creature::ghost_sword::adopt(host, event.entity, event.loaded_from_disk);
        }
        Flow::Continue
    }

    /// The server keeps its flying projectiles for [`Self::projectile_impact`].
    fn hears_projectile_impacts(&self, _host: &dyn Host, event: &mut HearsProjectileImpactsEvent) {
        event.hears = true;
    }

    /// A thrown hippogryph egg hatches where it lands; a lich's skull passes its allies by.
    fn projectile_impact(&self, host: &mut dyn ServerHost, event: &mut ProjectileImpactEvent<'_>) -> Flow {
        // Arrows and every other projectile go through a ghost (`ServerEvents.onArrowCollide`).
        if let Some(hit) = event.entity
            && host.entity(hit as u32).and_then(|e| e.kind(&*host)).map(|k| k.id(&*host)).as_deref() == Some(creature::ghost::TYPE)
        {
            return Flow::Cancel;
        }
        if events::arrow_spares(host, event.kind, event.owner, event.entity) {
            return Flow::Cancel;
        }
        // An arrow in a cyclops's eye; a blind eye takes it without harm.
        if let Some(hit) = event.entity
            && matches!(event.kind, "minecraft:arrow" | "minecraft:spectral_arrow")
            && host.entity(hit as u32).and_then(|e| e.kind(&*host)).map(|k| k.id(&*host)).as_deref() == Some(creature::cyclops::TYPE)
            && creature::cyclops::arrow_in_eye(host, hit as u32, event.projectile as u32, event.at)
        {
            return Flow::Cancel;
        }
        // A stymphalian bird's feather goes through birds.
        if event.kind == "minecraft:arrow" && creature::stymphalian::feather_passes(&*host, event.projectile, event.entity) {
            return Flow::Cancel;
        }
        if event.kind == "minecraft:arrow" {
            arrows::impact(host, event.projectile, event.owner, event.entity);
        }
        // A tide trident flies on through what it hits before its last (`EntityTideTrident`).
        if event.kind == "minecraft:trident" && tide_trident::impact(event.projectile, event.owner, event.entity) {
            return Flow::Cancel;
        }
        if event.kind == dread::skull::TYPE {
            return if dread::skull::impact(host, event) { Flow::Cancel } else { Flow::Continue };
        }
        if dragon::charge::kind_of_type(event.kind).is_some() {
            return if dragon::charge::impact(host, event) { Flow::Cancel } else { Flow::Continue };
        }
        if event.kind == creature::pixie_wand::CHARGE {
            return if creature::pixie_wand::impact(event) { Flow::Cancel } else { Flow::Continue };
        }
        if event.kind == creature::ghost_sword::TYPE {
            return if creature::ghost_sword::impact(event) { Flow::Cancel } else { Flow::Continue };
        }
        if event.kind == "minecraft:snowball" && hippogryph::hatch_on_impact(host, event.projectile, event.at) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// An arrow entered the level: Ice and Fire's arrows get their damage and their ways.
    fn projectile_launch(&self, host: &mut dyn ServerHost, event: &mut mod_api::ProjectileLaunchEvent<'_>) {
        if event.kind == "minecraft:arrow" {
            arrows::launched(host, event.entity);
        }
    }

    /// Each server tick: hippogryph eggs in flight.
    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, mod_api::ServerTickPhase::ServerTickEnd { .. }) {
            creature::goals::tick_end(host);
            skull::server_tick(host);
            hippogryph::track_eggs(host);
            cockatrice::sound_alarms(host);
            amphithere::sound_alarms(host);
            dread::skull::steer(host);
            dragon::charge::steer(host);
            creature::fear::tick_end();
            creature::sheep::tick_end(host);
            dragon::shoulder::tick_end(host);
            egg_in_ice::tick_end(host);
            enchant_bonus::tick_end(host);
            ice_spikes::tick_end(host);
            weapons::tick_end(host);
            album::tick(host);
            world::dragonforge::tick_end(host);
            menu::tick(host);
            frozen::tick(host);
            events::tick(host);
            chains::tick(host);
            weapons::tick();
            items::tick(host);
            arrows::tick(host);
            creature::gorgon::apply_goals(host);
            creature::cyclops::tick_end();
            world::pixie_home::tick_end(host);
            world::graveyard::tick_end(host);
            creature::pixie_wand::steer(host);
            creature::ghost_sword::tick_end(host);
            creature::stymphalian::tick_end(host);
            creature::siren_charm::tick(host);
            creature::siren_charm::love_tick(host);
            creature::sea_serpent::tick_end(host);
            creature::hydra::tick_end(host);
            creature::myrmex::tick_end(host);
            creature::myrmex::blocks::tick_end(host);
            creature::siren::play_queued_sounds(host);
            tide_trident::tick_end(host);
        }
    }

    /// A chicken under attack: the cockatrices near it hear of it.
    fn living_incoming_damage(&self, _level: &mut dyn LevelRandomHost, event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
        // A dread mob's strike swings its arm as it begins, whatever stops the blow after.
        dread::struck(event.source.damage_type, event.source.causing);
        // Any harm turns a skull set out back into its item (`hurt` → `turnIntoItem`), at the
        // tick's end: no world can be written here.
        if skull::is_type(event.kind) {
            skull::struck(event.entity as u32);
            return Flow::Cancel;
        }
        // A dead dragon's body takes no harm but the void's (`hurt` while `isModelDead`), nor a
        // creative player's (whom the game's invulnerability lets through); the port lets `/kill` in.
        if dragon::corpse::is_corpse(event.entity as u32)
            && !matches!(event.source.damage_type, "minecraft:out_of_world" | "minecraft:generic_kill")
        {
            return Flow::Cancel;
        }
        // A gorgon's body takes no harm but the void's.
        if event.kind == creature::gorgon::TYPE
            && creature::gorgon::is_body(event.entity as u32)
            && !matches!(event.source.damage_type, "minecraft:out_of_world" | "minecraft:generic_kill")
        {
            return Flow::Cancel;
        }
        // A dragon on its owner's shoulder takes no arrow and nothing from him.
        if dragon::shoulder::refuses(event.entity as u32, event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        // A dragon's template strike: its animations hurt instead (its `doHurtTarget` hurts nothing).
        if dragon::melee::template_strike(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        // A creature in love (a siren flute's) hurts nothing (`onLivingAttacked`).
        if event.source.causing > 0 && creature::siren_charm::in_love(event.source.causing as u32) {
            return Flow::Cancel;
        }
        events::scale_damage(event.entity, event.source.damage_type, event.container);
        // What scares cockatrices hurts them five times as much (`hurt`, `doesScareCockatrice` of
        // the attacker).
        if event.kind == cockatrice::TYPE && event.source.causing > 0 && cockatrice::is_scarer(event.source.causing as u32) {
            let d = event.container.new_damage();
            event.container.set_new_damage(d * 5.0);
        }
        // A tide trident hits for 12, the thrown trident for 8.
        if let Some(extra) = tide_trident::extra_damage(event.source.damage_type, event.source.direct) {
            let d = event.container.new_damage();
            event.container.set_new_damage(d + extra);
        }
        // Smite, Bane of Arthropods and Impaling against Ice and Fire's creatures, which the game
        // doesn't give them (see `enchant_bonus`).
        let (extra, slow) = enchant_bonus::bonus(event.kind, event.source.damage_type, event.weapon);
        if extra > 0.0 {
            let d = event.container.new_damage();
            event.container.set_new_damage(d + extra);
            if slow > 0 {
                enchant_bonus::slow(event.entity as u32, slow);
            }
        }
        if event.kind == creature::cyclops::TYPE
            && let Some(d) = creature::cyclops::eye_damage(event.entity as u32, event.source.damage_type, event.source.direct, event.container.new_damage())
        {
            event.container.set_new_damage(d);
        }
        // A pixie that holds something lets it fall instead, one time in three.
        if event.kind == creature::pixie::TYPE && creature::pixie::shakes_off(event.entity as u32) {
            return Flow::Cancel;
        }
        // A cyclops's template strike: its animations hurt instead.
        if creature::cyclops::incoming(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        // A troll's template strike starts its swing, whose blow lands later.
        if creature::troll::template_strike(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        // A hydra's template strike: its heads bite instead. A blow on a hydra is counted on a head,
        // and while it has more than one head none can kill it.
        if creature::hydra::template_strike(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        if event.kind == creature::hydra::TYPE
            && let Some(d) = creature::hydra::incoming(event.entity as u32, event.source.damage_type, event.source.causing, event.container.new_damage())
        {
            event.container.set_new_damage(d);
        }
        // A myrmex larva or pupa takes nothing from a wall; an egg nothing from a wall or a fall,
        // and any other blow turns it into its item.
        if (creature::myrmex::Caste::of(event.kind).is_some() || event.kind == creature::myrmex::egg::TYPE)
            && creature::myrmex::incoming(event.entity as u32, event.source.damage_type, event.source.causing, event.container.new_damage())
        {
            return Flow::Cancel;
        }
        // A swarmer takes no fall damage and remembers who hit it.
        if event.kind == creature::myrmex::swarmer::TYPE
            && creature::myrmex::swarmer::incoming(event.entity as u32, event.source.damage_type, event.source.causing)
        {
            return Flow::Cancel;
        }
        // A stymphalian bird's template strike: only its peck hurts.
        if creature::stymphalian::incoming(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        if event.kind == "minecraft:chicken" && event.source.causing > 0 {
            cockatrice::alarm(event.entity as u32, event.source.causing as u32);
        } else if amphithere::VILLAGERS.contains(&event.kind) && event.source.causing > 0 {
            amphithere::alarm(event.entity as u32, event.source.causing as u32);
        }
        if event.kind == amphithere::TYPE {
            amphithere::hurt(event.entity as u32, event.source.damage_type, event.source.causing);
        }
        // A ghoul's, beast's or scuttler's template strike: its animation hurts instead.
        if dread::incoming(event.source.damage_type, event.source.causing) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// A mob going for a chicken: the cockatrices near it hear of it.
    fn living_change_target(&self, host: &dyn Host, event: &mut LivingChangeTargetEvent<'_>) -> Flow {
        // Zombies and illagers hunt the wandering trader, not the myrmex that copy it.
        if let Some(t) = *event.new_target
            && !creature::myrmex::may_target(host, event.mob, t.entity())
        {
            return Flow::Cancel;
        }
        if let Some(t) = event.original_target {
            let kind = t.entity().kind(host).map(|k| k.id(host)).unwrap_or_default();
            if kind == "minecraft:chicken" {
                cockatrice::alarm(t.entity().id(), event.mob.entity().id());
            } else if amphithere::VILLAGERS.contains(&kind.as_str()) {
                amphithere::alarm(t.entity().id(), event.mob.entity().id());
            }
        }
        Flow::Continue
    }

    /// A hippogryph that hurt something plays its strike.
    fn living_damage_post(&self, _level: &mut dyn LevelRandomHost, event: &mut LivingDamagePostEvent<'_>) {
        if event.source.damage_type == "minecraft:trident" && event.container.new_damage() > 0.0 {
            tide_trident::damaged(event.source.direct, event.source.causing);
        }
        // A blow that landed on a myrmex: its hive's bookkeeping (`setLastHurtByMob`).
        creature::myrmex::landed(event.entity as u32, event.source.causing, event.container.new_damage());
        // A blow may rear a dread horse.
        dread::hurt(event.entity as u32);
        if event.source.causing > 0 {
            // Who hurt whom, for the swarmers of a summoner (`getLastHurtByMob`, `getLastHurtMob`).
            creature::myrmex::swarmer::struck(event.entity as u32, event.source.causing as u32);
            hippogryph::struck(event.source.causing as u32);
            creature::gorgon::struck(event.source.causing as u32, event.entity as u32, event.source.damage_type);
            creature::deathworm::hurt_by(event.entity as u32, event.source.causing);
            creature::siren::hurt_by(event.entity as u32, event.source.causing);
            creature::sea_serpent::hurt_by(event.entity as u32, event.source.causing);
        }
    }

    /// A troll is no zombie: it doesn't drown into a drowned.
    fn living_conversion_pre(&self, _host: &mut dyn ServerHost, event: &mut LivingConversionPreEvent<'_>) -> Flow {
        if event.kind == creature::troll::TYPE
            || event.kind == creature::gorgon::TYPE
            || event.kind == creature::cyclops::TYPE
            || event.kind == creature::ghost::TYPE
            || event.kind == creature::stymphalian::TYPE
            || dread::is_dread(event.kind)
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// A ghost takes neither poison nor wither (`EntityGhost.canBeAffected`).
    fn mob_effect_applicable(&self, host: &mut dyn ServerHost, event: &mut mod_api::MobEffectApplicableEvent) -> Option<mod_api::EffectApplicable> {
        let kind = event.entity.entity().kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        let effect = event.effect.id(&*host);
        ((kind == creature::ghost::TYPE && creature::ghost::refuses_effect(&effect))
            || (kind == creature::hydra::TYPE && creature::hydra::refuses_effect(&effect)))
            .then_some(mod_api::EffectApplicable::Deny)
    }

    /// The dread spawner holds a spawner's block entity, as `TileEntityDreadSpawner` is one.
    fn block_entity_type_add_blocks(&self, _context: &RegistrationContext, event: &mut mod_api::BlockEntityTypeAddBlocksEvent<'_>) {
        if let Some(&(kind, block)) = SPAWNER.get() {
            event.modify(kind, &[block]);
        }
    }

    /// `EntityDreadLich.canLichSpawnOn`: a lich spawns naturally one time in 30
    /// (`lichSpawnChance`), a spawner's always. The chance is the position's, so that the check
    /// is a pure function of what it is told. The other dread mobs have no placement rules in
    /// Ice and Fire, so a spawner's skip the zombie's (which asks for no block light at all);
    /// the spawner's own check that the spot suits a monster (`checkSpawnRules`, its walk
    /// target, darkish) is left to the game, as in the original.
    fn mob_spawn_placement_check(&self, _host: &dyn Host, event: &mut MobSpawnPlacementCheckEvent<'_>) {
        if event.spawner.is_some() && dread::is_dread(event.kind) && event.kind != dread::LICH {
            *event.result = mod_api::SpawnCheck::Succeed;
            return;
        }
        if event.kind == dread::LICH && event.default_result && event.spawner.is_none() {
            let p = event.pos;
            let mut h = (p.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (p.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                ^ (p.z as i64 as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
            h ^= h >> 31;
            if h % 30 != 0 {
                *event.result = mod_api::SpawnCheck::Fail;
            }
        }
    }

    /// A dread mob is set up as Ice and Fire sets it up, at its first join: the zombie's
    /// finalization (its gear, babies, reinforcements and bonuses) is skipped. A villager or an
    /// animal spawned now will fear Ice and Fire's creatures once it joins.
    fn finalize_spawn(&self, host: &dyn Host, event: &mut FinalizeSpawnEvent<'_>) -> Flow {
        creature::fear::finalize(host, event.kind, event.pos);
        creature::sheep::finalize(host, event.kind, event.pos);
        // The troll and the gorgon copy the zombie but are set up as Ice and Fire sets them up,
        // at their first join: the zombie's finalization (reinforcement chance, bonuses, gear,
        // babies and jockeys) is skipped.
        if dread::is_dread(event.kind)
            || event.kind == creature::gorgon::TYPE
            || event.kind == creature::troll::TYPE
            || event.kind == creature::cyclops::TYPE
            || event.kind == creature::ghost::TYPE
            || event.kind == creature::stymphalian::TYPE
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// Ice and Fire's creatures give the experience their classes do (`getExperienceReward`), not
    /// their templates'.
    fn living_experience_drop(&self, host: &mut dyn ServerHost, event: &mut mod_api::LivingExperienceDropEvent<'_>) -> Flow {
        if let Some(xp) = creature::experience(host, event.entity, event.kind) {
            event.amount = xp;
        }
        // A gorgon's body gives its experience when it goes, 200 ticks on (`tickDeath`).
        if event.kind == creature::gorgon::TYPE {
            event.amount = 0;
        }
        // What a tamed death worm ate leaves no experience.
        if creature::deathworm::eaten(event.entity, true) {
            event.amount = 0;
        }
        Flow::Continue
    }

    /// A dragon's death drops its scales, bones, flesh and more.
    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        // A skull put to death another way (`kill`) still leaves its item, once.
        if skull::is_type(event.kind) {
            skull::turn_into_item(host, event.entity as u32);
        }
        chains::died(host, event.entity);
        creature::deathworm::killed(host, event.entity, event.source.causing);
        // A sea serpent that killed chooses its next attack at random (`killedEntity`).
        if event.source.causing > 0 {
            creature::sea_serpent::killed(event.source.causing as u32);
        }
        if let Some(kind) = DragonKind::of_type(event.kind) {
            server::on_death(host, event.entity, kind);
        } else if event.kind == creature::troll::TYPE {
            creature::troll::on_death(host, event.entity);
        } else if event.kind == hippogryph::TYPE {
            hippogryph::on_death(host, event.entity);
        } else if event.kind == cockatrice::TYPE {
            cockatrice::on_death(event.entity);
        } else if event.kind == amphithere::TYPE {
            amphithere::on_death(event.entity);
        } else if dread::is_dread(event.kind) {
            dread::on_death(host, event.entity, event.kind);
        } else if event.kind == creature::gorgon::TYPE {
            creature::gorgon::forget(event.entity);
            // Ice and Fire's gorgon dies over 200 ticks: a body lies through them, and gives the
            // experience at the end if a player killed it.
            let by_player = event.source.causing > 0
                && host.entity(event.source.causing as u32).and_then(|e| e.kind(&*host)).map(|k| k.id(&*host)).as_deref()
                    == Some("minecraft:player");
            creature::gorgon::lie_down(host, event.entity, by_player);
        } else if event.kind == creature::cyclops::TYPE {
            creature::cyclops::forget(event.entity);
        } else if event.kind == creature::pixie::TYPE {
            creature::pixie::forget(event.entity);
        } else if event.kind == creature::ghost::TYPE {
            creature::ghost::forget(event.entity);
        } else if event.kind == creature::stymphalian::TYPE {
            creature::stymphalian::died(host, event.entity, event.source.causing);
        } else if event.kind == creature::deathworm::TYPE {
            creature::deathworm::forget(event.entity);
        } else if event.kind == creature::hippocampus::TYPE {
            creature::hippocampus::on_death(host, event.entity);
        } else if event.kind == creature::siren::TYPE {
            creature::siren::forget(event.entity);
        } else if event.kind == creature::sea_serpent::TYPE {
            creature::sea_serpent::forget(event.entity);
        } else if event.kind == creature::hydra::TYPE {
            creature::hydra::forget(event.entity);
        } else if creature::myrmex::Caste::of(event.kind).is_some() {
            creature::myrmex::died(host, event.entity, event.source.causing);
        } else if event.kind == "minecraft:player" {
            creature::ghost::player_died(host, event.entity, event.source.damage_type);
            creature::siren_charm::forget(event.entity);
        }
        Flow::Continue
    }

    /// A mob's armour changed: troll, scale and dragonsteel armour are read again.
    fn living_equipment_change(&self, host: &mut dyn ServerHost, event: &mut mod_api::LivingEquipmentChangeEvent<'_>) {
        events::equipment_changed(host, event.entity, event.slot);
    }

    /// A wither skeleton's witherbone, Alex's album.
    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut mod_api::LivingDropsEvent<'_>) -> Flow {
        // What a tamed death worm killed it ate.
        if creature::deathworm::eaten(event.entity, false) {
            event.drops.clear();
            return Flow::Continue;
        }
        if event.kind == creature::sea_serpent::TYPE {
            creature::sea_serpent::drops(host, event.entity, event.drops);
        }
        events::drops(host, event.entity, event.kind, event.drops);
        // Last (`EventPriority.LOWEST`): drops that won't burn.
        weapons::drops(host, event.entity, event.source, event.drops);
        Flow::Continue
    }

    /// Something walks on a mod block: the ice spikes hurt.
    fn block_step_on(&self, event: &mut mod_api::BlockStepOnEvent<'_>) {
        ice_spikes::stepped(event.entity, event.kind, event.state);
    }

    /// A chest opened near wild dragons rouses them.
    fn right_click_block(&self, host: HostSide, event: &mut mod_api::RightClickBlockEvent<'_>) -> Flow {
        if let HostSide::Server(host) = host {
            events::block_clicked(host, event.click.player, event.click.pos);
            if chains::block_clicked(host, event.click.player, event.click.pos, event.click.hand) {
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    /// A chest or a hoard broken near wild dragons rouses them.
    fn break_block(&self, host: &mut dyn ServerHost, event: &mut mod_api::BreakBlockEvent<'_>) -> Flow {
        events::block_broken(host, event.state);
        chains::block_broken(host, event.pos);
        Flow::Continue
    }

    /// The lightning a weapon calls spares its swinger and the loot on the ground.
    fn entity_struck_by_lightning(&self, host: &mut dyn ServerHost, event: &mut mod_api::EntityStruckByLightningEvent) -> Flow {
        if weapons::spare_from_lightning(host, event.bolt.id(), event.entity.id()) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// Dragon flesh: fire flesh burns its eater, lightning flesh calls a bolt on them.
    fn living_entity_use_item_finish(&self, host: HostSide<'_>, event: &mut mod_api::LivingEntityUseItemFinishEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        let item = event.stack.item().id(&*host);
        if !item.ends_with("_dragon_flesh") {
            return;
        }
        let eater = match event.entity {
            Some(id) => host.entity(id as u32),
            None => host.players().acting_player().map(|p| p.entity()),
        };
        if let Some(e) = eater {
            items::eaten(host, e, &item);
        }
    }

    fn client_player_logging_out(&self, _host: &mut dyn ClientHost, _event: &mut mod_api::ClientPlayerLoggingOutEvent) {
        dragon::controls::disconnect();
        creature::siren_charm::client_forget();
    }

    /// A leaving player's passengers get off.
    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut mod_api::PlayerLoggedOutEvent<'_>) {
        ride::logged_out(event.player);
        creature::myrmex::staff::logged_out(event.player);
        events::logged_out(host, event.player);
        // A trade left open ends with its trader.
        creature::myrmex::menu_closed(event.player, "minecraft:merchant");
    }

    /// Getting on and off dragons: the rider's camera, and no fall damage after sneaking off.
    fn entity_mount(&self, host: &mut dyn ServerHost, event: &mut mod_api::EntityMountEvent<'_>) -> Flow {
        events::mount(host, event.entity, event.kind, event.vehicle, event.vehicle_kind, event.mounting);
        Flow::Continue
    }

    /// The landing after sneaking off a dragon hurts nothing.
    fn living_fall(&self, context: &dyn mod_api::LoopContext, event: &mut mod_api::LivingFallEvent<'_>) -> Flow {
        let server = context.side() == mod_api::LoopSide::Server;
        events::fall(event.entity, event.kind, server, &mut event.multiplier);
        Flow::Continue
    }

    /// The wolf template's shake after a swim is neither a hippocampus's nor a siren's (Ice and
    /// Fire's have none); an angered siren's voice is a naga's, a calm one's a mermaid's.
    fn play_level_sound_at_position(&self, host: HostSide, event: &mut mod_api::PlayLevelSoundAtPositionEvent<'_>) -> Flow {
        let sound = event.sound.to_string();
        // The client plays the wolf's shake itself (its event 8), so it is stopped there too.
        let host = match host {
            HostSide::Server(host) => host,
            HostSide::Client(host) => {
                if sound == "minecraft:entity.wolf.shake" && creature::client_creature_at(&*host, event.position) {
                    return Flow::Cancel;
                }
                // A dragon speaks when it makes a sound, and its voice is its stage's (the type plays a
                // teen's).
                if let Some(d) = dragon::life::client_speaker_at(&*host, event.position, &sound) {
                    dragon::client::speak(d);
                }
                if let Some(voice) = dragon::life::client_voice_at(&*host, event.position, &sound) {
                    *event.sound = voice;
                    return Flow::Continue;
                }
                if let Some(cry) = sound.strip_prefix("iceandfire:mermaid_")
                    && creature::siren::client_angered_at(&*host, event.position)
                    && let Ok(naga) = mod_api::Identifier::parse(&format!("iceandfire:naga_{cry}"))
                {
                    *event.sound = naga;
                }
                return Flow::Continue;
            }
        };
        if sound == "minecraft:entity.wolf.shake"
            && (creature::hippocampus::stands_at(&*host, event.level, event.position)
                || creature::sea_serpent::stands_at(&*host, event.level, event.position)
                || creature::hydra::stands_at(&*host, event.level, event.position)
                || creature::siren::angered_at(host, event.level, event.position).is_some())
        {
            return Flow::Cancel;
        }
        // A dragon's voice by its stage (the type plays a teen's): played by name at the tick's end.
        let mut voice = event.sound.clone();
        if dragon::life::voice_of(host, None, Some(event.level), event.position, &mut voice) {
            creature::siren::queue_sound(event.level.dimension_id().to_string(), event.position, voice.to_string(), *event.source, event.volume, event.pitch);
            return Flow::Cancel;
        }
        if let Some(cry) = sound.strip_prefix("iceandfire:mermaid_")
            && creature::siren::angered_at(host, event.level, event.position) == Some(true)
        {
            // Played in its place by name at the tick's end (a sound renamed here reaches no client
            // as one bound to its emitter). A death cry comes only from a fresh hit, as vanilla's:
            // none within the 10 ticks after the last hurt.
            let naga = format!("iceandfire:naga_{cry}");
            creature::siren::queue_sound(event.level.dimension_id().to_string(), event.position, naga, *event.source, event.volume, event.pitch);
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// The same for a sound bound to its emitter, as a mob's own sounds are: no shake for a
    /// hippocampus or a siren, a naga's voice for an angered siren, played at its place.
    fn play_level_sound_at_entity(&self, host: HostSide, event: &mut mod_api::PlayLevelSoundAtEntityEvent<'_>) -> Flow {
        let sound = event.sound.to_string();
        let id = event.entity.id();
        let host = match host {
            HostSide::Server(host) => host,
            HostSide::Client(_) => {
                // The client's kinds are the templates': a creature of the port is known by its
                // synced data, and only a siren has a mermaid's voice.
                if sound == "minecraft:entity.wolf.shake" && creature::seen(id).is_some() {
                    return Flow::Cancel;
                }
                // A creature that speaks opens its mouth (`playAmbientSound`).
                creature::heard(id, &sound);
                // A dragon speaks when it makes a sound, and its voice is its stage's (the type plays a
                // teen's), from its synced data.
                if dragon::life::speaks(&sound) {
                    dragon::client::speak(id);
                }
                if let Some(voice) = dragon::life::client_voice(id, &sound) {
                    *event.sound = voice;
                    return Flow::Continue;
                }
                if let Some(cry) = sound.strip_prefix("iceandfire:mermaid_")
                    && creature::siren::client_angered(id)
                    && let Ok(naga) = mod_api::Identifier::parse(&format!("iceandfire:naga_{cry}"))
                {
                    *event.sound = naga;
                }
                return Flow::Continue;
            }
        };
        let kind = event.entity.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        if sound == "minecraft:entity.wolf.shake"
            && (kind == creature::hippocampus::TYPE
                || kind == creature::siren::TYPE
                || kind == creature::sea_serpent::TYPE
                || kind == creature::hydra::TYPE)
        {
            return Flow::Cancel;
        }
        // A dragon's voice by its stage, played by name at its place at the tick's end.
        let mut voice = event.sound.clone();
        if dragon::DragonKind::of_type(&kind).is_some()
            && let (Some(level), Some(at)) = (event.entity.level(&*host), event.entity.position(&*host))
            && dragon::life::voice_of(host, Some(event.entity), Some(level), at, &mut voice)
        {
            creature::siren::queue_sound(level.dimension_id().to_string(), at, voice.to_string(), *event.source, event.volume, event.pitch);
            return Flow::Cancel;
        }
        // A sea serpent's voice or cry opens its jaws (`playAmbientSound`, `playHurtSound`).
        if kind == creature::sea_serpent::TYPE && (sound == "iceandfire:sea_serpent_idle" || sound == "iceandfire:sea_serpent_hurt") {
            creature::sea_serpent::heard(id);
        }
        // A hydra's cry opens one of its heads' jaws (`playHurtSound`).
        if kind == creature::hydra::TYPE && sound == "iceandfire:hydra_hurt" {
            creature::hydra::heard(id);
        }
        if kind == creature::siren::TYPE
            && let Some(cry) = sound.strip_prefix("iceandfire:mermaid_")
            && creature::siren::angered(host, id)
            && let (Some(level), Some(at)) = (event.entity.level(&*host), event.entity.position(&*host))
        {
            let naga = format!("iceandfire:naga_{cry}");
            creature::siren::queue_sound(level.dimension_id().to_string(), at, naga, *event.source, event.volume, event.pitch);
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// Hippocampi never drown (`canDrownInFluidType` false): Horizon's air logic goes by their wolf
    /// template, so they are told they breathe, and their air fills as on land.
    fn living_breathe(&self, host: &mut dyn ServerHost, event: &mut mod_api::LivingBreatheEvent) {
        if event.can_breathe && event.refill >= 4 {
            return;
        }
        let Some(kind) = event.entity.entity().kind(&*host).map(|k| k.id(&*host)) else { return };
        if kind == creature::hippocampus::TYPE
            || kind == creature::siren::TYPE
            || kind == creature::sea_serpent::TYPE
            || skull::is_type(&kind)
        {
            event.can_breathe = true;
            event.refill = event.refill.max(4);
        }
    }

    /// A rider looking straight down uses what they hold on their dragon.
    fn right_click_item(&self, host: HostSide, event: &mut mod_api::RightClickItemEvent<'_>) -> Flow {
        if let HostSide::Server(host) = host {
            events::rider_used_item(host, event.click.player, event.click.stack, event.click.hand);
        }
        Flow::Continue
    }

    /// A trade with a myrmex raises its colony's opinion (`onVillagerTrade`).
    fn trade_with_villager(&self, host: &mut dyn ServerHost, event: &mut mod_api::TradeWithVillagerEvent<'_>) {
        if creature::myrmex::Caste::of(event.kind).is_some() {
            creature::myrmex::traded(host, event.merchant);
        }
    }

    /// A level saved: its myrmex colonies go to the world's mod data (`MyrmexWorldData`).
    fn level_save(&self, host: &mut dyn ServerHost, event: &mut mod_api::LevelSaveEvent<'_>) {
        creature::myrmex::hive::save(host, event.dimension);
    }

    /// The server stops: every colony register is written before the worlds close.
    fn server_stopping(&self, host: &mut dyn ServerHost, _event: &mut mod_api::ServerStoppingEvent) {
        creature::myrmex::hive::save_all(host);
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        creature::goals::forget_all();
        server::forget_all();
        creature::troll::forget_all();
        ride::forget_all();
        hippogryph::forget_all();
        cockatrice::forget_all();
        amphithere::forget_all();
        dread::forget_all();
        creature::forget_all();
        world::dragonforge::forget_all();
        world::pixie_home::forget_all();
        world::graveyard::forget_all();
        menu::forget_all();
        frozen::forget_all();
        events::forget_all();
        chains::forget_all();
        items::forget_all();
        weapons::forget_all();
        scepter::forget_all();
        arrows::forget_all();
        creature::gorgon::forget_all();
        creature::statue::forget_all();
        skull::forget_all();
        egg_in_ice::forget_all();
        ice_spikes::forget_all();
        creature::sheep::forget_all();
        album::forget_all();
        dragon::shoulder::forget_all();
        dragon::melee::forget_all();
        dragon::charge::forget_all();
        dragon::corpse::forget_all();
        armour3d::forget_all();
        creature::cyclops::forget_all();
        creature::pixie::forget_all();
        creature::ghost::forget_all();
        creature::pixie_wand::forget_all();
        creature::ghost_sword::forget_all();
        creature::stymphalian::forget_all();
        creature::deathworm::forget_all();
        creature::hippocampus::forget_all();
        creature::siren::forget_all();
        creature::siren_charm::forget_all();
        creature::sea_serpent::forget_all();
        creature::hydra::forget_all();
        creature::myrmex::forget_all();
        tide_trident::forget_all();
        creature::deathworm_gauntlet::forget_all();
    }

    /// A player opened a container: a ghost chest lets its ghost out (`TileEntityGhostChest.startOpen`).
    fn player_container_open(&self, host: &mut dyn ServerHost, event: &mut mod_api::PlayerContainerOpenEvent<'_>) {
        if event.menu == world::graveyard::CHEST_MENU
            && let Some(pos) = event.pos
        {
            world::graveyard::chest_opened(host, event.player, event.dimension, pos);
        }
        creature::myrmex::menu_opened(event.player, event.menu);
    }

    /// A player closed a container: a ghost chest's lid shuts.
    fn player_container_close(&self, host: &mut dyn ServerHost, event: &mut mod_api::PlayerContainerCloseEvent<'_>) {
        if event.menu == world::graveyard::CHEST_MENU
            && let Some(pos) = event.pos
        {
            world::graveyard::chest_closed(host, event.dimension, pos);
        }
        creature::myrmex::menu_closed(event.player, event.menu);
    }

    fn menu_closed(&self, _host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        menu::closed(event.uuid, event.window);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        menu::screen_render_post(host, event);
        creature::myrmex::staff::render(host, event);
        bestiary::screen::render(host, event);
        bestiary::lectern::mouse(event.screen.mouse);
    }

    /// The scribe (`IafVillagerRegistry`).
    fn register_villager_professions(&self, _context: &mod_api::RegistrationContext, event: &mut mod_api::RegisterVillagerProfessionsEvent<'_>) {
        bestiary::scribe(event);
    }

    fn screen_closing(&self, host: &dyn ClientHost, event: &mut ScreenClosingEvent<'_>) {
        menu::screen_closing();
        creature::myrmex::staff::closing(host, event);
        bestiary::screen::closing(host, event);
    }

    /// The myrmex staff's screens and the bestiary take their clicks.
    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        match creature::myrmex::staff::click(host, event) {
            Flow::Continue => bestiary::screen::click(host, event),
            flow => flow,
        }
    }

    /// The local player swung at nothing: the ghost sword hears of it on the server.
    fn left_click_empty(&self, host: &mut dyn ClientHost, _event: &mut mod_api::LeftClickEmptyEvent) {
        creature::ghost_sword::left_click_empty(host);
    }

    /// Read the dragons and eggs the client sees and advance their animations; send the
    /// rider's keys.
    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        dragon::client::client_tick(host);
        dragon::controls::client_tick(host);
        creature::client_tick(host);
        creature::client_tick_after();
        creature::statue::client_tick(host);
        skull::client_tick(host);
        armour3d::client_tick(host);
        dread_torch::client_tick(host);
        album::client_tick(host);
        dragon::shoulder::client_tick(host);
        creature::pixie::client_tick(host);
        creature::ghost_sword::client_tick(host);
        creature::stymphalian::client_tick(host);
        creature::deathworm::client_tick(host);
        creature::hippocampus::client_tick(host);
        creature::siren::client_tick(host);
        creature::siren_charm::client_tick(host);
        creature::sea_serpent::client_tick(host);
        creature::hydra::client_tick(host);
        creature::myrmex::render::client_tick(host);
        creature::myrmex::staff::client_tick(host);
        bestiary::screen::client_tick();
        cockatrice::client_tick(host);
        amphithere::client_tick(host);
        dread::render::client_tick(host);
        frozen::client_tick(host);
        dragon::camera::client_tick(host);
        chains::client_tick(host);
    }

    /// On a dragon's back the third-person camera sits further back.
    fn camera_distance(&self, _host: &dyn ClientHost, event: &mut mod_api::CameraDistanceEvent<'_>) {
        dragon::camera::distance(event.entity, &mut event.distance);
    }

    /// A frozen creature sits in its ice.
    fn render_living_post(&self, host: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
        frozen::render(host, event);
        chains::render(host, event);
        armour3d::render(host, event);
        album::render(host, event);
        dragon::shoulder::note_body(event);
    }

    /// Dragons and their eggs draw with Ice and Fire's own models.
    /// The siren's song notes: their colour moves through the note's rainbow as they age.
    fn register_particle_providers(&self, _context: &RegistrationContext, event: &mut mod_api::RegisterParticleProvidersEvent<'_>) {
        event.providers.register("iceandfire:siren_music".to_string(), std::sync::Arc::new(creature::siren::MusicProvider));
        event.providers.register("iceandfire:serpent_bubble".to_string(), std::sync::Arc::new(creature::sea_serpent::BubbleProvider));
        event.providers.register("iceandfire:hydra_breath".to_string(), std::sync::Arc::new(creature::hydra::BreathProvider));
        event.providers.register("iceandfire:blood".to_string(), std::sync::Arc::new(creature::hydra::BloodProvider));
        event.providers.register("iceandfire:dread_torch".to_string(), std::sync::Arc::new(dread_torch::Provider));
    }

    /// A world saved with this port under its former id `iceandfire` (2.1.13-horizon.0 and .1):
    /// its blocks, items and creatures are this mod's namespace still, so nothing is lost and the
    /// "missing mods" question isn't asked for it. A world saved with another mod of that id
    /// (any other version) is still asked about.
    fn mod_mismatch(&self, _host: mod_api::HostSide, event: &mut mod_api::ModMismatchEvent<'_>) {
        for m in event.mismatches {
            if m.mod_id == "iceandfire" && m.current_version.is_none() && m.saved_version.starts_with("2.1.13-horizon.") {
                event.resolved.push(m.mod_id.clone().into());
            }
        }
    }

    /// The charmed player's pink sight, under every HUD layer.
    fn register_gui_layers(&self, _context: &RegistrationContext, event: &mut mod_api::RegisterGuiLayersEvent<'_>) {
        event.layers.push(mod_api::GuiLayer { id: creature::siren_charm::LAYER.to_string(), placement: mod_api::GuiLayerPlacement::BelowAll });
    }

    fn gui_layer_draw(&self, _host: &dyn ClientHost, event: &mut mod_api::GuiLayerDrawEvent<'_>) {
        creature::siren_charm::draw_sight(event.layer, event.draw);
    }

    fn register_entity_renderers(&self, _context: &RegistrationContext, event: &mut RegisterEntityRenderersEvent<'_>) {
        for (id, renderer) in dragon::client::renderers() {
            event.renderers.register(id.to_string(), renderer);
        }
        event.renderers.register(creature::troll::TYPE.to_string(), std::sync::Arc::new(creature::troll::TrollRenderer::new()));
        event.renderers.register(creature::gorgon::TYPE.to_string(), std::sync::Arc::new(creature::gorgon::GorgonRenderer::new()));
        event.renderers.register(creature::cyclops::TYPE.to_string(), std::sync::Arc::new(creature::cyclops::CyclopsRenderer::new()));
        event.renderers.register(creature::pixie::TYPE.to_string(), std::sync::Arc::new(creature::pixie::PixieRenderer::new()));
        event.renderers.register(creature::ghost::TYPE.to_string(), std::sync::Arc::new(creature::ghost::GhostRenderer::new()));
        event.renderers.register(creature::pixie_wand::CHARGE.to_string(), std::sync::Arc::new(creature::pixie_wand::ChargeRenderer));
        event.renderers.register(creature::ghost_sword::TYPE.to_string(), std::sync::Arc::new(creature::ghost_sword::BladeRenderer));
        event.renderers.register(creature::stymphalian::TYPE.to_string(), std::sync::Arc::new(creature::stymphalian::BirdRenderer::new()));
        event.renderers.register(creature::deathworm::TYPE.to_string(), std::sync::Arc::new(creature::deathworm::WormRenderer::new()));
        event.renderers.register(creature::hippocampus::TYPE.to_string(), std::sync::Arc::new(creature::hippocampus::HippocampusRenderer::new()));
        event.renderers.register(creature::siren::TYPE.to_string(), std::sync::Arc::new(creature::siren::SirenRenderer::new()));
        event.renderers.register(creature::sea_serpent::TYPE.to_string(), std::sync::Arc::new(creature::sea_serpent::SeaSerpentRenderer::new()));
        event.renderers.register(creature::hydra::TYPE.to_string(), std::sync::Arc::new(creature::hydra::HydraRenderer::new()));
        for caste in creature::myrmex::Caste::ALL {
            event.renderers.register(caste.id().to_string(), std::sync::Arc::new(creature::myrmex::render::MyrmexRenderer::new(caste)));
        }
        event.renderers.register(creature::myrmex::egg::TYPE.to_string(), std::sync::Arc::new(creature::myrmex::render::EggRenderer::new()));
        event.renderers.register(creature::myrmex::swarmer::TYPE.to_string(), std::sync::Arc::new(creature::myrmex::render::MyrmexRenderer::swarmer()));
        event.renderers.register(creature::statue::TYPE.to_string(), std::sync::Arc::new(creature::statue::StatueRenderer::new()));
        event.renderers.register(skull::MOB_TYPE.to_string(), std::sync::Arc::new(skull::SkullRenderer::new(false)));
        event.renderers.register(skull::DRAGON_TYPE.to_string(), std::sync::Arc::new(skull::SkullRenderer::new(true)));
        event.renderers.register(hippogryph::TYPE.to_string(), std::sync::Arc::new(hippogryph::HippogryphRenderer::new()));
        event.renderers.register(cockatrice::TYPE.to_string(), std::sync::Arc::new(cockatrice::CockatriceRenderer::new()));
        event.renderers.register(amphithere::TYPE.to_string(), std::sync::Arc::new(amphithere::AmphithereRenderer::new()));
        event.renderers.register(dread::skull::TYPE.to_string(), std::sync::Arc::new(dread::skull::SkullRenderer::new()));
        for kind in dragon::DragonKind::ALL {
            event.renderers.register(dragon::charge::type_of(kind).to_string(), std::sync::Arc::new(dragon::charge::ChargeRenderer::new(kind)));
        }
        event.renderers.register(dread::LICH.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::lich()));
        event.renderers.register(dread::THRALL.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::thrall()));
        event.renderers.register(dread::GHOUL.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::ghoul()));
        event.renderers.register(dread::KNIGHT.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::knight()));
        event.renderers.register(dread::HORSE.to_string(), std::sync::Arc::new(dread::render::HorseRenderer));
        event.renderers.register(dread::BEAST.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::beast()));
        event.renderers.register(dread::SCUTTLER.to_string(), std::sync::Arc::new(dread::render::DreadRenderer::scuttler()));
    }
}

/// One click on an entity: chains first, as `ServerEvents` hears a click before the creature
/// does; then the creature's own. The owner mounts, orders and feeds their dragon; nobody tames
/// a wild one with a bone.
fn interact_once(host: &mut dyn ServerHost, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
    if let Some(result) = chains::interact(host, event.entity as u32, event.stack, event.hand) {
        return Some(result);
    }
    // A statue is no parrot: no taming, feeding or leash takes on it.
    if creature::statue::refuses(&*host, event.kind, event.stack) {
        return Some(InteractionResult::Consume);
    }
    // The other hand's click: the client sends it too, since it can't foresee the main hand's (the
    // mod's) answer. Ice and Fire's creatures answer the main hand here; a lead or a name tag in the
    // other hand is the game's, and nothing else reaches the template (an off-hand bone tamed the
    // wolf a siren copies, build141).
    if event.hand != Hand::Main {
        let item = event.stack.map(|s| s.item().id(&*host)).unwrap_or_default();
        if event.kind.starts_with("iceandfire:") && item != "minecraft:lead" && item != "minecraft:name_tag" {
            return Some(InteractionResult::Consume);
        }
        // A monster takes no lead (`canBeLeashed`), nor does a myrmex egg (no mob).
        if (event.kind == creature::hydra::TYPE || event.kind == creature::myrmex::egg::TYPE) && item == "minecraft:lead" {
            return Some(InteractionResult::Consume);
        }
        return None;
    }
    // A skull set out: a sneaking click turns it to face the clicker, and it is no parrot to tame
    // or feed (`EntityMobSkull.mobInteract`).
    if skull::is_type(event.kind) {
        skull::turn_to(host, event.entity as u32, event.kind);
        return skull::refuses(&*host, event.kind, event.stack).then_some(InteractionResult::Consume);
    }
    if event.kind == hippogryph::TYPE {
        return hippogryph::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == cockatrice::TYPE {
        return cockatrice::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == amphithere::TYPE {
        return amphithere::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::pixie::TYPE {
        return creature::pixie::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::ghost::TYPE {
        return creature::ghost::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::deathworm::TYPE {
        return creature::deathworm::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::hippocampus::TYPE {
        return creature::hippocampus::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::siren::TYPE {
        return creature::siren::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::hydra::TYPE {
        return creature::hydra::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if event.kind == creature::sea_serpent::TYPE {
        return creature::sea_serpent::interact(host, event.entity as u32, event.stack, event.hand);
    }
    if creature::myrmex::Caste::of(event.kind).is_some() {
        return creature::myrmex::interact(host, event.entity as u32, event.stack, event.hand);
    }
    // A swarmer answers nothing (`shouldHaveNormalAI` false: no trade).
    if event.kind == creature::myrmex::swarmer::TYPE {
        return Some(InteractionResult::Consume);
    }
    // A myrmex egg answers nothing but a name tag (`LivingEntity.interact`).
    if event.kind == creature::myrmex::egg::TYPE {
        let item = event.stack.map(|s| s.item().id(&*host)).unwrap_or_default();
        return (item != "minecraft:name_tag").then_some(InteractionResult::Consume);
    }
    if DragonKind::of_type(event.kind).is_none() {
        return None;
    }
    server::interact(host, event.entity as u32, event.stack, event.hand).then_some(InteractionResult::Success)
}
