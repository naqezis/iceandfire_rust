//! Ice and Fire's armour in 3D (`ArmorModelBase` and its eleven models, drawn by
//! `HumanoidArmorLayer`): the horns, spikes, teeth, crests and robes each model adds to the humanoid
//! armour mesh, drawn on the posed humanoid parts after the game's own armour layer, which draws the
//! plain armour from the top half of the same textures.
//!
//! A piece shows the parts its slot shows (`setPartVisibility`): a helmet the head's, a chestplate the
//! body's and the arms', leggings the body's and the legs' (in the `_legs` texture), boots the legs'.
//! Which armour a living thing wears is the server's to know: a client reads equipment only for its
//! own player. The worn pieces that have a 3D model go to the clients in a synced attachment, set when
//! they change.
use crate::models::armour::{self as defs, ArmourPart};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, ClientHost, Compound,
    CubeDeformation, CubeListBuilder, EntityRef, Holder, HumanoidPart, LayerDefinition, MeshDefinition, ModelPart,
    PartPose, RenderLivingPostEvent, ServerHost, Tag,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    FireScale,
    IceScale,
    LightningScale,
    SteelFire,
    SteelIce,
    SteelLightning,
    Deathworm,
    SeaSerpent,
    Troll,
    Silver,
}

fn parts_of(m: Model) -> &'static [ArmourPart] {
    match m {
        Model::FireScale => &defs::FIRE_SCALE,
        Model::IceScale => &defs::ICE_SCALE,
        Model::LightningScale => &defs::LIGHTNING_SCALE,
        Model::SteelFire => &defs::STEEL_FIRE,
        Model::SteelIce => &defs::STEEL_ICE,
        Model::SteelLightning => &defs::STEEL_LIGHTNING,
        Model::Deathworm => &defs::DEATHWORM,
        Model::SeaSerpent => &defs::SEA_SERPENT,
        Model::Troll => &defs::TROLL,
        Model::Silver => &defs::SILVER,
    }
}

/// `EnumDragonArmor`: each scale colour's dragon.
const SCALES: [(&str, Model); 12] = [
    ("red", Model::FireScale),
    ("bronze", Model::FireScale),
    ("green", Model::FireScale),
    ("gray", Model::FireScale),
    ("blue", Model::IceScale),
    ("white", Model::IceScale),
    ("sapphire", Model::IceScale),
    ("silver", Model::IceScale),
    ("electric", Model::LightningScale),
    ("amythest", Model::LightningScale),
    ("copper", Model::LightningScale),
    ("black", Model::LightningScale),
];

/// The 3D model armour item `id` takes (`getArmorModel`) and its texture's name
/// (`getArmorTexture`: the `_legs` one, or layer 2, for leggings).
pub fn piece(id: &str, legs: bool) -> Option<(Model, String)> {
    let path = id.strip_prefix("iceandfire:")?;
    let (name, part) = path.rsplit_once('_')?;
    if !matches!(part, "helmet" | "chestplate" | "leggings" | "boots") {
        return None;
    }
    let suffix = if legs { "_legs" } else { "" };
    let layer = if legs { 2 } else { 1 };
    if let Some(colour) = name.strip_prefix("armor_") {
        if let Some((_, m)) = SCALES.iter().find(|(c, _)| *c == colour) {
            return Some((*m, format!("armor_{colour}{suffix}")));
        }
        return match colour {
            "silver_metal" => Some((Model::Silver, format!("armor_silver_metal_layer_{layer}"))),
            _ => None,
        };
    }
    if let Some(kind) = name.strip_prefix("dragonsteel_") {
        let m = match kind {
            "fire" => Model::SteelFire,
            "ice" => Model::SteelIce,
            "lightning" => Model::SteelLightning,
            _ => return None,
        };
        return Some((m, format!("armor_dragonsteel_{kind}{suffix}")));
    }
    if let Some(colour) = name.strip_prefix("deathworm_") {
        return Some((Model::Deathworm, format!("armor_deathworm_{colour}{suffix}")));
    }
    if let Some(colour) = name.strip_prefix("tide_") {
        return Some((Model::SeaSerpent, format!("armor_tide_{colour}{suffix}")));
    }
    if let Some(kind) = name.strip_suffix("_troll_leather") {
        return Some((Model::Troll, format!("armor_troll_{kind}{suffix}")));
    }
    None
}

// ---- what is worn, from the server --------------------------------------------------------------

const KEYS: [&str; 4] = ["Head", "Chest", "Legs", "Feet"];

/// The item ids of the worn pieces that have a 3D model, head to feet ("" for none).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worn(pub [String; 4]);

fn encode(w: &Worn) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    for (k, id) in KEYS.iter().zip(&w.0) {
        c.insert((*k).into(), Tag::String(id.as_str().into()));
    }
    Ok(c)
}

fn decode(c: &Compound) -> Result<Worn, AttachmentError> {
    let mut w = Worn::default();
    for (i, k) in KEYS.iter().enumerate() {
        if let Some(Tag::String(s)) = c.get(&(*k).into()) {
            w.0[i] = s.to_string().unwrap_or_default();
        }
    }
    Ok(w)
}

pub static WORN: AttachmentType<Worn> = AttachmentType {
    namespace: "iceandfire",
    name: "armour3d",
    default: Worn::default,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// What each entity was last sent, so the attachment is set only when it changes.
static SENT: LazyLock<Mutex<HashMap<u32, [String; 4]>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The server read `entity`'s armour (`ids`, head to feet): the 3D pieces go to clients if they
/// changed.
///
/// A spectator draws no armour (`LivingEntityRenderer` skips its layers), so it shows none. Neither
/// does a player lying in a bed, swimming, gliding or spinning: the game tips that body over
/// (`setupRotations`), but the draw the parts are drawn from only stands at the feet.
pub fn sync(host: &mut dyn ServerHost, entity: EntityRef, ids: [String; 4]) {
    let player = entity.kind(&*host).is_some_and(|k| k.id(&*host) == "minecraft:player");
    let hidden = player
        && (entity.spectator(&*host) == Some(true)
            || matches!(entity.pose(&*host), Some("sleeping" | "swimming" | "fall_flying" | "spin_attack")));
    let shown: [String; 4] =
        std::array::from_fn(|i| if !hidden && piece(&ids[i], i == 2).is_some() { ids[i].clone() } else { String::new() });
    if SENT.lock().unwrap_or_else(|p| p.into_inner()).get(&entity.id()) == Some(&shown) {
        return;
    }
    // A player holds attachments by UUID (an entity holder refuses a player).
    let holder = match (player, entity.uuid(host)) {
        (true, Some(uuid)) => Holder::Player(uuid),
        _ => Holder::Entity(entity.id()),
    };
    let had = WORN.get(host, holder).unwrap_or_default();
    // Remembered only once it holds, so a refused set is tried again.
    if had.0 == shown || WORN.set(host, holder, Worn(shown.clone())).is_ok() {
        SENT.lock().unwrap_or_else(|p| p.into_inner()).insert(entity.id(), shown);
    }
}

/// When the server stops.
pub fn forget_all() {
    SENT.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- drawing ---------------------------------------------------------------------------------------

/// Each entity the client sees wearing 3D armour: its pieces' models and textures, head to feet.
static SEEN: LazyLock<Mutex<HashMap<u32, [Option<(Model, String)>; 4]>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The models, built once: the six humanoid parts, boxless, holding what each model adds.
static TREES: LazyLock<Mutex<HashMap<Model, ModelPart>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The scale 26.3 gives a humanoid model at its root (`MeshTransformer.scaling`, in
/// `entity-models.json` the root pose of `husk#main`, `wither_skeleton#main` and `giant#main`).
fn root_scale(kind: &str) -> Option<f32> {
    match kind {
        "minecraft:husk" => Some(1.0625),
        "minecraft:wither_skeleton" => Some(1.2),
        "minecraft:giant" => Some(6.0),
        _ => None,
    }
}

/// Each client tick: what the entities wear.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&WORN) else { return };
    let mut seen = HashMap::new();
    for row in query.iter().flatten() {
        let id = match row.holder {
            AttachmentHolder::Entity(entity) => Some(entity.id()),
            AttachmentHolder::Player(player) => Some(player.entity().id()),
            _ => None,
        };
        if let Some(id) = id {
            let pieces: [Option<(Model, String)>; 4] = std::array::from_fn(|i| piece(&row.value.0[i], i == 2));
            if pieces.iter().any(Option::is_some) {
                seen.insert(id, pieces);
            }
        }
    }
    *SEEN.lock().unwrap_or_else(|p| p.into_inner()) = seen;
}

/// `createMesh`'s added parts on the humanoid parts (64 × 64 texture). The humanoid parts have no
/// boxes here: the game's armour layer draws those.
fn build(m: Model) -> ModelPart {
    let mut mesh = MeshDefinition::new();
    let root = mesh.root();
    let mut ids = HashMap::new();
    for name in ["head", "body", "right_arm", "left_arm", "right_leg", "left_leg"] {
        let id = mesh.add_or_replace_child(root, name, CubeListBuilder::create(), PartPose::offset_and_rotation(0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
        ids.insert(name.to_string(), id);
    }
    for part in parts_of(m) {
        let parent_key = part.parent.join("/");
        let Some(&parent) = ids.get(&parent_key) else { continue };
        let mut cubes = CubeListBuilder::create();
        for b in part.boxes {
            cubes = cubes.tex_offs(b.tex[0], b.tex[1]).set_mirror(b.mirror).add_box_with(b.origin, b.size, CubeDeformation::new(b.inflate));
        }
        let [x, y, z, rx, ry, rz] = part.pose;
        let id = mesh.add_or_replace_child(parent, part.name, cubes, PartPose::offset_and_rotation(x, y, z, rx, ry, rz));
        ids.insert(format!("{parent_key}/{}", part.name), id);
    }
    LayerDefinition::create(mesh, 64, 64).bake_root()
}

/// `HumanoidArmorLayer.setPartVisibility`: the humanoid parts each armour place shows.
const SHOWN: [&[(&str, HumanoidPart)]; 4] = [
    &[("head", HumanoidPart::Head)],
    &[("body", HumanoidPart::Body), ("right_arm", HumanoidPart::RightArm), ("left_arm", HumanoidPart::LeftArm)],
    &[("body", HumanoidPart::Body), ("right_leg", HumanoidPart::RightLeg), ("left_leg", HumanoidPart::LeftLeg)],
    &[("right_leg", HumanoidPart::RightLeg), ("left_leg", HumanoidPart::LeftLeg)],
];

/// After a humanoid is drawn: its 3D armour's added parts on the parts as vanilla posed them.
pub fn render(_host: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
    let Some(parts) = event.parts else { return };
    // A baby in 26.3 is a model of its own (the baby zombie's head 6.5 texels wide, its body 4 by 5),
    // not the grown one scaled down as Ice and Fire's armour model was, so its parts fit none of these:
    // it wears only the game's own armour.
    if event.entity.baby {
        return;
    }
    // A mannequin: Horizon f1bb66f draws no armour on it (its mob draw leaves an avatar's armour
    // to the player's layers, which a mannequin doesn't get), and horns on bare skin are worse than
    // none.
    if event.entity.kind == "minecraft:mannequin" {
        return;
    }
    let Some(worn) = SEEN.lock().ok().and_then(|s| s.get(&event.entity.id).cloned()) else { return };
    let mut trees = TREES.lock().unwrap_or_else(|p| p.into_inner());
    let entity = event.entity;
    let draw = &mut *event.draw;
    draw.push();
    // `LivingEntityRenderer.submit`: the model's frame, +y down, its front towards −z, its feet 24
    // texels down. The draw stands at the feet turned with the body, `rotY(−bodyRot)`, and
    // `rotY(180 − bodyRot) · rotZ(tilt) · scale(−1, −1, 1)` is `rotY(−bodyRot) · diag(1, −1, −1) · rotZ(tilt)`.
    draw.scale([1.0, -1.0, -1.0]);
    if entity.death_time > 0 {
        // `setupRotations`: a dying body tips over on its side in its first second.
        let f = ((entity.death_time as f32 + entity.partial - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
        draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
    }
    if entity.kind == "minecraft:player" {
        // `AvatarRenderer.scale`.
        draw.scale([0.9375; 3]);
    }
    draw.translate([0.0, -1.501, 0.0]);
    if let Some(s) = root_scale(entity.kind) {
        // The model's root (`MeshTransformer.scaling`): its pose moves and scales every part.
        draw.translate([0.0, 24.016 * (1.0 - s) / 16.0, 0.0]);
        draw.scale([s; 3]);
    }
    for (slot, piece) in worn.iter().enumerate() {
        let Some((model, texture)) = piece else { continue };
        let tree = trees.entry(*model).or_insert_with(|| build(*model));
        let sprite = format!("iceandfire:entity/armor3d/{texture}");
        for (name, which) in SHOWN[slot] {
            // Drawn whatever the body's part shows, as the armour layer copies every part's pose.
            let Some(posed) = parts.get(*which) else { continue };
            let Some(part) = tree.get_child_mut(name) else { continue };
            part.load_pose(posed.pose);
            let _ = draw.model_part(part, &sprite, 0xFFFFFF);
        }
    }
    draw.pop();
}
