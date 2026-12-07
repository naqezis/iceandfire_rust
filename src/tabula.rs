//! Ice and Fire's Tabula models as Horizon model parts.
//!
//! `tools/gen_tabula.py` turns each creature's `.tbl` files into a table of parts (one box per
//! part, in pre-order) and one transform per part for every pose. [`build`] bakes the canonical
//! pose into a [`ModelPart`] tree with the same pre-order, so [`apply`] can pose the whole tree
//! from a flat slice without looking parts up by name.
use mod_api::{CubeDeformation, CubeListBuilder, LayerDefinition, MeshDefinition, ModelPart, PartPose};

/// One Tabula cube: a part holding one box.
pub struct PartDef {
    pub name: &'static str,
    /// Index of the parent part in the table, -1 for a root part.
    pub parent: i16,
    pub tex: [i32; 2],
    pub mirror: bool,
    pub inflate: f32,
    /// The box's corner, in texels from the part's pivot.
    pub origin: [f32; 3],
    pub size: [f32; 3],
}

/// A part's pose: pivot `[x, y, z]` in texels and rotation `[x, y, z]` in radians.
pub type Pose = [f32; 6];

/// Bakes `parts` (posed as `pose`) into a model on a `tex_w` x `tex_h` texture.
pub fn build(parts: &[PartDef], pose: &[Pose], tex_w: u32, tex_h: u32) -> ModelPart {
    let mut mesh = MeshDefinition::new();
    let mut ids = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let parent = if part.parent < 0 {
            mesh.root()
        } else {
            ids[part.parent as usize]
        };
        let cubes = CubeListBuilder::create()
            .tex_offs(part.tex[0], part.tex[1])
            .set_mirror(part.mirror)
            .add_box_with(part.origin, part.size, CubeDeformation::new(part.inflate));
        let p = pose[i];
        let at = PartPose::offset_and_rotation(p[0], p[1], p[2], p[3], p[4], p[5]);
        ids.push(mesh.add_or_replace_child(parent, part.name, cubes, at));
    }
    LayerDefinition::create(mesh, tex_w, tex_h).bake_root()
}

/// Puts every part of `root` (built by [`build`]) at `pose`, walking the tree in pre-order.
pub fn apply(root: &mut ModelPart, pose: &[Pose]) {
    let mut next = 0usize;
    for (_, child) in root.children_mut() {
        apply_part(child, pose, &mut next);
    }
}

fn apply_part(part: &mut ModelPart, pose: &[Pose], next: &mut usize) {
    if let Some(p) = pose.get(*next) {
        part.x = p[0];
        part.y = p[1];
        part.z = p[2];
        part.x_rot = p[3];
        part.y_rot = p[4];
        part.z_rot = p[5];
    }
    *next += 1;
    for (_, child) in part.children_mut() {
        apply_part(child, pose, next);
    }
}

/// Moves every value of `into` towards `target` by `amount` (0 keeps `into`, 1 is `target`).
/// [`blend`], but only for the parts whose rotation in `target` differs from `rest` (Ice and Fire's
/// `transitionTo` behind `!isRotationEqual(cube, pose)`): a part the pose leaves at rest keeps what
/// the animations gave it.
pub fn blend_changed(into: &mut [Pose], target: &[Pose], rest: &[Pose], amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let t = amount.min(1.0);
    for ((a, b), r) in into.iter_mut().zip(target).zip(rest) {
        if b[3..6] == r[3..6] {
            continue;
        }
        for k in 0..6 {
            a[k] += (b[k] - a[k]) * t;
        }
    }
}

pub fn blend(into: &mut [Pose], target: &[Pose], amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let t = amount.min(1.0);
    for (a, b) in into.iter_mut().zip(target) {
        for k in 0..6 {
            a[k] += (b[k] - a[k]) * t;
        }
    }
}

/// Adds `t` of the difference between poses `from` and `to` to `into`: an animation cycle on
/// top of a base pose, as Citadel's `ModelAnimator` moves a part by a keyframe's offset.
pub fn add_delta(into: &mut [Pose], from: &[Pose], to: &[Pose], t: f32) {
    if t == 0.0 {
        return;
    }
    for ((a, f), g) in into.iter_mut().zip(from).zip(to) {
        for k in 0..6 {
            a[k] += (g[k] - f[k]) * t;
        }
    }
}
