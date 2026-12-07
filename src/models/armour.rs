//! Ice and Fire's 3D armour: the parts each model adds to the humanoid mesh, under the part
//! path that holds them (written by tools/gen_armour_models.py from the Java models; edit that,
//! not this).

/// A box of a part: texture offset, mirrored, corner and size in texels, growth.
pub struct ArmourBox {
    pub tex: [i32; 2],
    pub mirror: bool,
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub inflate: f32,
}

/// A part a model adds: its parent's path from the humanoid part (`head`, then `HornR`), its
/// boxes and its pose (pivot in texels, rotation in radians).
pub struct ArmourPart {
    pub parent: &'static [&'static str],
    pub name: &'static str,
    pub boxes: &'static [ArmourBox],
    pub pose: [f32; 6],
}

/// `ModelFireDragonScaleArmor`.
pub static FIRE_SCALE: [ArmourPart; 23] = [
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.8, 0.0, -0.8, -1.22173, 1.22173, -0.174533] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.8, 0.0, -0.8, -1.22173, -1.22173, 0.174533] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [48, 44], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [-3.6, -8.0, 1.0, 0.314159, -0.331613, -0.191986] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [48, 44], mirror: true, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [3.6, -8.0, 1.0, 0.314159, 0.331613, 0.191986] },
    ArmourPart { parent: &["head"], name: "HornR3", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [-4.0, -4.0, 0.7, -0.069813, -0.488692, -0.087266] },
    ArmourPart { parent: &["head"], name: "HornL3", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [4.0, -4.0, 0.7, -0.069813, 0.488692, 0.087266] },
    ArmourPart { parent: &["head"], name: "HeadFront", boxes: &[ArmourBox { tex: [6, 44], mirror: false, origin: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.6, 0.0, 0.045553, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "Jaw", boxes: &[ArmourBox { tex: [6, 51], mirror: false, origin: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.4, 0.0, -0.091106, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.5, -1.2, 0.0, -3.141593, 0.0, -0.174533] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.5, -1.2, 0.0, -3.141593, 0.0, 0.174533] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-1.8, -0.1, 0.0, -3.141593, 0.0, -0.261799] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [1.8, -0.1, 0.0, -3.141593, 0.0, 0.261799] },
    ArmourPart { parent: &["body"], name: "BackSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 0.9, 0.2, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 3.5, 0.6, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 6.4, 0.0, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HeadFront"], name: "Teeth1", boxes: &[ArmourBox { tex: [6, 34], mirror: false, origin: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, -1.0, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HeadFront"], name: "Teeth2", boxes: &[ArmourBox { tex: [6, 34], mirror: true, origin: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, -1.0, 0.0, 0.0, 0.0, 0.0] },
];

/// `ModelIceDragonScaleArmor`.
pub static ICE_SCALE: [ArmourPart; 25] = [
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.8, 0.0, -0.8, -1.22173, 1.22173, -0.174533] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.8, 0.0, -0.8, -1.22173, -1.22173, 0.174533] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [48, 44], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [-3.6, -8.0, 1.0, 0.314159, -0.331613, -0.191986] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [48, 44], mirror: true, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [3.6, -8.0, 1.0, 0.314159, 0.331613, 0.191986] },
    ArmourPart { parent: &["head"], name: "HornR3", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [-4.0, -4.0, 0.7, -0.069813, -0.488692, -0.087266] },
    ArmourPart { parent: &["head"], name: "HornL3", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [4.0, -4.0, 0.7, -0.069813, 0.488692, 0.087266] },
    ArmourPart { parent: &["head"], name: "HornR4", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [-1.0, -7.5, 1.9, 0.453786, -0.314159, -0.034907] },
    ArmourPart { parent: &["head"], name: "HornL4", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [1.0, -7.5, 1.9, 0.453786, 0.314159, 0.034907] },
    ArmourPart { parent: &["head"], name: "HeadFront", boxes: &[ArmourBox { tex: [6, 44], mirror: false, origin: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.6, 0.0, 0.045553, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "Jaw", boxes: &[ArmourBox { tex: [6, 51], mirror: false, origin: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.4, 0.0, -0.091106, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.5, -1.2, 0.0, -3.141593, 0.0, -0.174533] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.5, -1.2, 0.0, -3.141593, 0.0, 0.174533] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-1.8, -0.1, 0.0, -3.141593, 0.0, -0.261799] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [1.8, -0.1, 0.0, -3.141593, 0.0, 0.261799] },
    ArmourPart { parent: &["body"], name: "BackSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 0.9, 0.2, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 3.5, 0.6, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 6.4, 0.0, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, 0.0, 0.0] },
    ArmourPart { parent: &["head", "Jaw"], name: "Teeth1", boxes: &[ArmourBox { tex: [6, 34], mirror: false, origin: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, 3.0, 1.4, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "Jaw"], name: "Teeth2", boxes: &[ArmourBox { tex: [6, 34], mirror: true, origin: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, 3.0, 1.4, 0.0, 0.0, 0.0] },
];

/// `ModelLightningDragonScaleArmor`.
pub static LIGHTNING_SCALE: [ArmourPart; 27] = [
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.8, 0.0, -0.8, -1.22173, 1.22173, -0.174533] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["right_leg"], name: "RightLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.8, 0.0, -0.8, -1.22173, -1.22173, 0.174533] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.7, 3.6, -0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "LeftLegSpike", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, 0.0], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 5.0, 0.4, -1.411448, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [48, 44], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [-3.6, -8.0, 0.0, 0.436332, -0.331613, -0.191986] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [48, 44], mirror: true, origin: [-1.0, -0.5, 0.0], size: [2.0, 3.0, 5.0], inflate: 0.0 }], pose: [3.6, -8.0, 0.0, 0.436332, 0.331613, 0.191986] },
    ArmourPart { parent: &["head"], name: "HornR3", boxes: &[ArmourBox { tex: [47, 37], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0 }], pose: [-4.0, -3.0, 0.7, -0.069813, -0.488692, -0.087266] },
    ArmourPart { parent: &["head"], name: "HornL3", boxes: &[ArmourBox { tex: [47, 37], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 4.0], inflate: 0.0 }], pose: [4.0, -3.0, 0.7, -0.069813, 0.488692, 0.087266] },
    ArmourPart { parent: &["head"], name: "HeadFront", boxes: &[ArmourBox { tex: [6, 44], mirror: false, origin: [-3.5, -2.8, -8.8], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.6, 0.0, 0.045553, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "Jaw", boxes: &[ArmourBox { tex: [6, 51], mirror: false, origin: [-3.5, 4.0, -7.4], size: [7.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, -5.4, 0.0, -0.091106, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR4", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [-4.0, -5.1, 0.1, 0.122173, -0.314159, -0.034907] },
    ArmourPart { parent: &["head"], name: "HornL4", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [4.0, -5.1, -0.1, 0.122173, 0.314159, 0.034907] },
    ArmourPart { parent: &["head"], name: "Teeth1", boxes: &[ArmourBox { tex: [6, 34], mirror: false, origin: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, -6.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-0.5, -1.2, 0.0, -3.141593, 0.0, -0.174533] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.5, -1.2, 0.0, -3.141593, 0.0, 0.174533] },
    ArmourPart { parent: &["right_arm"], name: "RightShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-1.8, -0.1, 0.0, -3.141593, 0.0, -0.261799] },
    ArmourPart { parent: &["left_arm"], name: "LeftShoulderSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [1.8, -0.1, 0.0, -3.141593, 0.0, 0.261799] },
    ArmourPart { parent: &["body"], name: "BackSpike1", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 0.9, 0.2, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike2", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 3.5, 0.6, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "BackSpike3", boxes: &[ArmourBox { tex: [0, 34], mirror: false, origin: [-0.5, 0.0, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, 6.4, 0.0, 1.183857, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, 0.500909, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2", boxes: &[ArmourBox { tex: [46, 36], mirror: true, origin: [-0.5, -0.8, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 4.5, -0.075049, -0.500909, 0.0] },
    ArmourPart { parent: &["head", "HeadFront"], name: "Teeth2", boxes: &[ArmourBox { tex: [6, 34], mirror: true, origin: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, -1.0, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "Jaw"], name: "Teeth3", boxes: &[ArmourBox { tex: [6, 34], mirror: false, origin: [-3.6, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, 3.0, 1.4, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "Jaw"], name: "Teeth4", boxes: &[ArmourBox { tex: [6, 34], mirror: true, origin: [-0.4, 0.1, -8.9], size: [4.0, 1.0, 5.0], inflate: 0.0 }], pose: [0.0, 3.0, 1.4, 0.0, 0.0, 0.0] },
];

/// `ModelDragonsteelFireArmor`.
pub static STEEL_FIRE: [ArmourPart; 16] = [
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [9, 39], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [-2.5, -7.9, -4.2, 0.430224, -0.15708, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [9, 39], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [2.5, -7.9, -4.2, 0.430224, 0.15708, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [3.2, -7.4, -3.0, -0.147131, 0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [-3.2, -7.4, -3.0, -0.147131, -0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "visor1", boxes: &[ArmourBox { tex: [27, 50], mirror: false, origin: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [0.0, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "visor2", boxes: &[ArmourBox { tex: [27, 50], mirror: true, origin: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [-0.1, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "sleeveRight", boxes: &[ArmourBox { tex: [36, 33], mirror: false, origin: [-4.5, -2.1, -2.4], size: [5.0, 6.0, 5.0], inflate: 0.0 }], pose: [0.3, -0.3, 0.0, 0.0, 0.0, -0.122173] },
    ArmourPart { parent: &["left_arm"], name: "sleeveLeft", boxes: &[ArmourBox { tex: [36, 33], mirror: true, origin: [-0.5, -2.1, -2.4], size: [5.0, 6.0, 5.0], inflate: 0.0 }], pose: [-0.7, -0.3, 0.0, 0.0, 0.0, 0.122173] },
    ArmourPart { parent: &["right_leg"], name: "robeLowerRight", boxes: &[ArmourBox { tex: [4, 51], mirror: true, origin: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "robeLowerLeft", boxes: &[ArmourBox { tex: [4, 51], mirror: false, origin: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.339117, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.339117, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR", "HornR2"], name: "HornR3", boxes: &[ArmourBox { tex: [24, 44], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, -0.1, 4.3, 0.591841, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL", "HornL2"], name: "HornL3", boxes: &[ArmourBox { tex: [24, 44], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, -0.1, 4.3, 0.591841, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR4"], name: "HornR5", boxes: &[ArmourBox { tex: [25, 45], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, -0.1, 4.3, 0.364948, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL4"], name: "HornL5", boxes: &[ArmourBox { tex: [25, 45], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, -0.1, 4.3, 0.364948, 0.0, 0.0] },
];

/// `ModelDragonsteelIceArmor`.
pub static STEEL_ICE: [ArmourPart; 20] = [
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [9, 39], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [-2.8, -7.9, -4.2, 0.273144, -0.244346, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [9, 39], mirror: true, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [2.8, -7.9, -4.2, 0.273144, 0.244346, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [-3.2, -6.4, -3.0, -0.147131, -0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [3.2, -6.4, -3.0, -0.147131, 0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR6", boxes: &[ArmourBox { tex: [9, 38], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [-1.1, -7.6, -4.0, 0.512603, -0.139626, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL6", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [1.1, -7.6, -4.0, 0.512603, 0.139626, 0.0] },
    ArmourPart { parent: &["head"], name: "visor1", boxes: &[ArmourBox { tex: [27, 50], mirror: false, origin: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [0.0, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "visor2", boxes: &[ArmourBox { tex: [27, 50], mirror: true, origin: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [-0.1, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "sleeveRight", boxes: &[ArmourBox { tex: [36, 33], mirror: false, origin: [-4.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0 }], pose: [0.3, -0.3, 0.0, 0.0, 0.0, -0.122173] },
    ArmourPart { parent: &["left_arm"], name: "sleeveLeft", boxes: &[ArmourBox { tex: [36, 33], mirror: true, origin: [-0.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0 }], pose: [-0.7, -0.3, 0.0, 0.0, 0.0, 0.122173] },
    ArmourPart { parent: &["right_leg"], name: "robeLowerRight", boxes: &[ArmourBox { tex: [4, 51], mirror: true, origin: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "robeLowerLeft", boxes: &[ArmourBox { tex: [4, 51], mirror: false, origin: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2", boxes: &[ArmourBox { tex: [9, 38], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.087266, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.087266, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR", "HornR2"], name: "HornR3", boxes: &[ArmourBox { tex: [24, 44], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.174533, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL", "HornL2"], name: "HornL3", boxes: &[ArmourBox { tex: [24, 44], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.174533, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR4"], name: "HornR5", boxes: &[ArmourBox { tex: [25, 45], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL4"], name: "HornL5", boxes: &[ArmourBox { tex: [25, 45], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR6"], name: "HornR7", boxes: &[ArmourBox { tex: [25, 45], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.122173, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL6"], name: "HornL7", boxes: &[ArmourBox { tex: [25, 45], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.122173, 0.0, 0.0] },
];

/// `ModelDragonsteelLightningArmor`.
pub static STEEL_LIGHTNING: [ArmourPart; 20] = [
    ArmourPart { parent: &["head"], name: "HornR", boxes: &[ArmourBox { tex: [9, 39], mirror: false, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [-2.8, -7.9, -4.2, 0.273144, -0.244346, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL", boxes: &[ArmourBox { tex: [9, 39], mirror: true, origin: [-1.0, -0.5, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [2.8, -7.9, -4.2, 0.273144, 0.244346, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR2", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [-3.2, -5.4, -4.0, -0.251851, -0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL2", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [3.2, -5.4, -4.0, -0.251851, 0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornR4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [-3.2, -6.4, -3.0, 0.0, -0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "HornL4", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [3.2, -6.4, -3.0, 0.0, 0.296706, 0.0] },
    ArmourPart { parent: &["head"], name: "visor1", boxes: &[ArmourBox { tex: [27, 50], mirror: false, origin: [-4.7, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [0.0, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "visor2", boxes: &[ArmourBox { tex: [27, 50], mirror: true, origin: [0.8, -13.3, -4.9], size: [4.0, 5.0, 8.0], inflate: 0.0 }], pose: [-0.1, 9.0, 0.2, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "sleeveRight", boxes: &[ArmourBox { tex: [36, 33], mirror: false, origin: [-4.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0 }], pose: [0.3, -0.3, 0.0, 0.0, 0.0, -0.122173] },
    ArmourPart { parent: &["left_arm"], name: "sleeveLeft", boxes: &[ArmourBox { tex: [36, 33], mirror: true, origin: [-0.5, -2.1, -2.4], size: [5.0, 4.0, 5.0], inflate: 0.0 }], pose: [-0.7, -0.3, 0.0, 0.0, 0.0, 0.122173] },
    ArmourPart { parent: &["right_leg"], name: "robeLowerRight", boxes: &[ArmourBox { tex: [4, 51], mirror: true, origin: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "robeLowerLeft", boxes: &[ArmourBox { tex: [4, 51], mirror: false, origin: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.2, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR"], name: "HornR2_1", boxes: &[ArmourBox { tex: [9, 38], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.087266, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL"], name: "HornL2_1", boxes: &[ArmourBox { tex: [9, 38], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 5.0], inflate: 0.0 }], pose: [0.0, 0.3, 3.6, -0.087266, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR", "HornR2_1"], name: "HornR3", boxes: &[ArmourBox { tex: [24, 44], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.174533, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL", "HornL2_1"], name: "HornL3", boxes: &[ArmourBox { tex: [24, 44], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 4.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.174533, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR2"], name: "HornR3_1", boxes: &[ArmourBox { tex: [25, 45], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL2"], name: "HornL3_1", boxes: &[ArmourBox { tex: [25, 45], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornR4"], name: "HornR5", boxes: &[ArmourBox { tex: [25, 45], mirror: true, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
    ArmourPart { parent: &["head", "HornL4"], name: "HornL5", boxes: &[ArmourBox { tex: [25, 45], mirror: false, origin: [-1.0, -0.8, 0.0], size: [2.0, 2.0, 3.0], inflate: 0.0 }], pose: [0.0, 0.0, 4.3, 0.139626, 0.0, 0.0] },
];

/// `ModelDeathWormArmor`.
pub static DEATHWORM: [ArmourPart; 11] = [
    ArmourPart { parent: &["right_arm"], name: "spineR1", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [-1.0, -2.7, 0.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["left_arm"], name: "spineL1", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [1.0, -2.7, 0.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "spineR2", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.6, -1.7, -0.5], size: [1.0, 2.0, 1.0], inflate: 0.0 }], pose: [-2.5, -1.6, 0.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["left_arm"], name: "spineL2", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.4, -1.7, -0.5], size: [1.0, 2.0, 1.0], inflate: 0.0 }], pose: [2.5, -1.6, 0.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH1", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, -9.0, -3.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH2", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -2.7, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0 }], pose: [0.0, -9.0, 0.0, -0.491485, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH3", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, -9.0, 3.0, -0.86516, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH4", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -2.7, -0.5], size: [1.0, 4.0, 1.0], inflate: 0.0 }], pose: [0.0, -8.0, 5.0, -1.548107, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH5", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, -6.0, 5.0, -1.821251, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH6", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -2.7, -0.5], size: [1.0, 5.0, 1.0], inflate: 0.0 }], pose: [0.0, -3.5, 5.0, -2.003289, 0.0, 0.0] },
    ArmourPart { parent: &["hat"], name: "spineH7", boxes: &[ArmourBox { tex: [32, 40], mirror: false, origin: [-0.5, -1.7, -0.5], size: [1.0, 3.0, 1.0], inflate: 0.0 }], pose: [0.0, -1.3, 4.5, -2.003289, 0.0, 0.0] },
];

/// `ModelSeaSerpentArmor`.
pub static SEA_SERPENT: [ArmourPart; 8] = [
    ArmourPart { parent: &["head"], name: "headFin", boxes: &[ArmourBox { tex: [0, 32], mirror: false, origin: [-0.5, -8.4, -7.9], size: [1.0, 16.0, 14.0], inflate: 0.0 }], pose: [-3.5, -8.8, 3.5, 3.141593, -0.523599, 0.0] },
    ArmourPart { parent: &["head"], name: "headFin2", boxes: &[ArmourBox { tex: [0, 32], mirror: true, origin: [-0.5, -8.4, -7.9], size: [1.0, 16.0, 14.0], inflate: 0.0 }], pose: [3.5, -8.8, 3.5, 3.141593, 0.523599, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "armFinR", boxes: &[ArmourBox { tex: [30, 32], mirror: false, origin: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 5.0], inflate: 0.0 }], pose: [-1.5, 4.0, -0.4, 3.141593, -1.308997, -0.003491] },
    ArmourPart { parent: &["left_arm"], name: "armFinL", boxes: &[ArmourBox { tex: [30, 32], mirror: true, origin: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 5.0], inflate: 0.0 }], pose: [1.5, 4.0, -0.4, 3.141593, 1.308997, 0.0] },
    ArmourPart { parent: &["right_leg"], name: "legFinR", boxes: &[ArmourBox { tex: [45, 31], mirror: false, origin: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 6.0], inflate: 0.0 }], pose: [-1.5, 5.2, 1.6, 3.141593, -1.308997, 0.0] },
    ArmourPart { parent: &["left_leg"], name: "legFinL", boxes: &[ArmourBox { tex: [45, 31], mirror: true, origin: [-0.5, -5.4, -6.0], size: [1.0, 7.0, 6.0], inflate: 0.0 }], pose: [1.5, 5.2, 1.6, 3.141593, 1.308997, 0.0] },
    ArmourPart { parent: &["right_arm"], name: "shoulderR", boxes: &[ArmourBox { tex: [38, 46], mirror: false, origin: [-3.5, -2.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.5, 0.0, 0.0, 0.0, 0.0] },
    ArmourPart { parent: &["left_arm"], name: "shoulderL", boxes: &[ArmourBox { tex: [38, 46], mirror: true, origin: [-1.5, -2.0, -2.5], size: [5.0, 12.0, 5.0], inflate: 0.0 }], pose: [0.0, -0.5, 0.0, 0.0, 0.0, 0.0] },
];

/// `ModelTrollArmor`.
pub static TROLL: [ArmourPart; 4] = [
    ArmourPart { parent: &["head"], name: "hornL", boxes: &[ArmourBox { tex: [3, 41], mirror: true, origin: [-1.0, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [3.0, -2.2, -3.0, -0.774054, 2.959555, -0.273144] },
    ArmourPart { parent: &["head", "hornL"], name: "hornL2", boxes: &[ArmourBox { tex: [15, 50], mirror: true, origin: [-0.51, -0.8, 0.0], size: [1.0, 2.0, 7.0], inflate: 0.0 }], pose: [-0.4, 1.3, 4.5, 1.274788, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "hornR", boxes: &[ArmourBox { tex: [4, 41], mirror: true, origin: [-0.5, -0.5, 0.0], size: [1.0, 2.0, 5.0], inflate: 0.0 }], pose: [-3.3, -2.2, -3.0, -0.774054, -2.959555, 0.273144] },
    ArmourPart { parent: &["head", "hornR"], name: "hornR2", boxes: &[ArmourBox { tex: [15, 50], mirror: true, origin: [-0.01, -0.8, 0.0], size: [1.0, 2.0, 7.0], inflate: 0.0 }], pose: [-0.6, 1.3, 4.5, 1.274788, 0.0, 0.0] },
];

/// `ModelSilverArmor`.
pub static SILVER: [ArmourPart; 6] = [
    ArmourPart { parent: &["head"], name: "faceGuard", boxes: &[ArmourBox { tex: [30, 47], mirror: false, origin: [-4.5, -3.0, -6.1], size: [9.0, 9.0, 8.0], inflate: 0.0 }], pose: [0.0, -6.6, 1.9, -0.7285, 0.0, 0.0] },
    ArmourPart { parent: &["head"], name: "helmWingR", boxes: &[ArmourBox { tex: [2, 37], mirror: false, origin: [-0.5, -1.0, 0.0], size: [1.0, 4.0, 6.0], inflate: 0.0 }], pose: [-3.0, -6.3, 1.3, 0.523599, -0.436332, -0.05236] },
    ArmourPart { parent: &["head"], name: "helmWingL", boxes: &[ArmourBox { tex: [2, 37], mirror: true, origin: [-0.5, -1.0, 0.0], size: [1.0, 4.0, 6.0], inflate: 0.0 }], pose: [3.0, -6.3, 1.3, 0.523599, 0.436332, 0.05236] },
    ArmourPart { parent: &["hat"], name: "crest", boxes: &[ArmourBox { tex: [18, 32], mirror: false, origin: [0.0, -0.5, 0.0], size: [1.0, 9.0, 9.0], inflate: 0.0 }], pose: [0.0, -7.9, -0.1, 1.229235, 0.0, 0.0] },
    ArmourPart { parent: &["body"], name: "robeLowerBack", boxes: &[ArmourBox { tex: [4, 55], mirror: true, origin: [-4.0, 0.0, -2.5], size: [8.0, 8.0, 1.0], inflate: 0.0 }], pose: [0.0, 12.0, 0.0, 0.0, 3.141593, 0.0] },
    ArmourPart { parent: &["body"], name: "robeLower", boxes: &[ArmourBox { tex: [4, 55], mirror: false, origin: [-4.0, 0.0, -2.5], size: [8.0, 8.0, 1.0], inflate: 0.0 }], pose: [0.0, 12.0, 0.0, 0.0, 0.0, 0.0] },
];

