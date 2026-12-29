//! Clean-room SCP Foundation entity and item model posing & render parts.
//!
//! Bridges [`horizon_assets::scp_assets::ScpAssetRegistry`] into
//! `horizon-client-render` so SCP anomalies (`173`, `096`, `049`, `106`, `939`,
//! `049-2`) and SCP equipment (`keycard`, `medkit`, `radio`, `micro_hid`, etc.)
//! render with distinct silhouettes, textures, and keyframe animations without
//! Mojang copyrighted assets.

use horizon_assets::scp_assets::{SampledPartPose, ScpAssetRegistry};
use horizon_protocol::scp::{ScpItemKind, ScpKind};

#[derive(Clone, Debug, PartialEq)]
pub struct ScpRenderPart {
    pub name: &'static str,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub pivot: [f32; 3],
    pub rot_deg: [f32; 3],
    pub offset: [f32; 3],
    pub rgba: [u8; 4],
}

pub const fn scp_kind_asset_id(kind: ScpKind) -> &'static str {
    kind.asset_id()
}

pub const fn scp_item_asset_id(kind: ScpItemKind) -> &'static str {
    kind.asset_id()
}

/// Map a wire `anim_id` and `ScpKind` onto an animation clip name in `ScpAssetRegistry`.
pub const fn scp_anim_name(kind: ScpKind, anim_id: u8) -> &'static str {
    match (kind, anim_id) {
        (ScpKind::Scp096, 4) => "enrage",
        (ScpKind::Scp173, 4) => "blink_snap",
        (_, 1) => "walk",
        (_, 2) => "sprint",
        (_, 3) => "attack",
        _ => "idle",
    }
}

/// Map an item identifier (`"scp:keycard"`, `"minecraft:..."`, etc.) to a known [`ScpItemKind`].
pub fn scp_item_kind_from_id(id: &str) -> Option<ScpItemKind> {
    let lower = id.to_ascii_lowercase();
    let path = lower.rsplit(':').next().unwrap_or(&lower);
    match path {
        "keycard" => return Some(ScpItemKind::Keycard),
        "medkit" => return Some(ScpItemKind::Medkit),
        "painkillers" => return Some(ScpItemKind::Painkillers),
        "adrenaline" => return Some(ScpItemKind::Adrenaline),
        "scp500" | "scp_500" => return Some(ScpItemKind::Scp500),
        "flashlight" => return Some(ScpItemKind::Flashlight),
        "radio" => return Some(ScpItemKind::Radio),
        "com15" => return Some(ScpItemKind::Com15),
        "fsp9" => return Some(ScpItemKind::Fsp9),
        "crossvec" => return Some(ScpItemKind::Crossvec),
        "e11sr" => return Some(ScpItemKind::E11Sr),
        "logicer" => return Some(ScpItemKind::Logicer),
        "scp018" | "scp_018" => return Some(ScpItemKind::Scp018),
        "scp268" | "scp_268" => return Some(ScpItemKind::Scp268),
        "scp207" | "scp_207" => return Some(ScpItemKind::Scp207),
        "micro_hid" | "microhid" => return Some(ScpItemKind::MicroHid),
        _ => {}
    }
    if lower.contains("keycard") {
        Some(ScpItemKind::Keycard)
    } else if lower.contains("medkit") {
        Some(ScpItemKind::Medkit)
    } else if lower.contains("painkiller") {
        Some(ScpItemKind::Painkillers)
    } else if lower.contains("adrenaline") {
        Some(ScpItemKind::Adrenaline)
    } else if lower.contains("scp500") || lower.contains("scp_500") {
        Some(ScpItemKind::Scp500)
    } else if lower.contains("flashlight") {
        Some(ScpItemKind::Flashlight)
    } else if lower.contains("radio") {
        Some(ScpItemKind::Radio)
    } else if lower.contains("micro_hid") || lower.contains("microhid") {
        Some(ScpItemKind::MicroHid)
    } else {
        None
    }
}

/// Pose an SCP anomaly entity from live `ScpEntityState` fields (`kind`, `anim_id`, `rage_pct`).
pub fn pose_scp_entity_state(
    registry: &ScpAssetRegistry,
    kind: ScpKind,
    anim_id: u8,
    rage_pct: f32,
    time_secs: f32,
) -> Vec<ScpRenderPart> {
    let anim_name = if kind == ScpKind::Scp096 && anim_id == 0 && rage_pct > 0.5 {
        "enrage"
    } else {
        scp_anim_name(kind, anim_id)
    };
    pose_scp_entity(registry, scp_kind_asset_id(kind), anim_name, time_secs)
}

/// Pose an SCP anomaly entity (`"scp:scp173"`, `"scp:scp096"`, etc.) for
/// animation `anim_name` at `time_secs`.
pub fn pose_scp_entity(
    registry: &ScpAssetRegistry,
    entity_id: &str,
    anim_name: &str,
    time_secs: f32,
) -> Vec<ScpRenderPart> {
    let Some(asset) = registry.entity(entity_id) else {
        return Vec::new();
    };
    let sampled: Vec<SampledPartPose> = asset
        .animation(anim_name)
        .or_else(|| asset.animation("idle"))
        .map(|clip| clip.sample_pose(time_secs))
        .unwrap_or_default();

    asset
        .fallback_parts
        .iter()
        .map(|part| {
            let pose = sampled.iter().find(|p| p.part == part.name);
            ScpRenderPart {
                name: part.name,
                min: part.from,
                max: part.to,
                pivot: part.pivot,
                rot_deg: pose.map_or([0.0; 3], |p| p.rot_deg),
                offset: pose.map_or([0.0; 3], |p| p.offset),
                rgba: part.rgba,
            }
        })
        .collect()
}

/// Extract clean-room render parts for an SCP item (`"scp:keycard"`, etc.).
pub fn scp_item_parts(registry: &ScpAssetRegistry, item_id: &str) -> Vec<ScpRenderPart> {
    let Some(asset) = registry.item(item_id) else {
        return Vec::new();
    };
    asset
        .fallback_parts
        .iter()
        .map(|part| ScpRenderPart {
            name: part.name,
            min: part.from,
            max: part.to,
            pivot: part.pivot,
            rot_deg: [0.0; 3],
            offset: [0.0; 3],
            rgba: part.rgba,
        })
        .collect()
}

fn pack_normal(normal: glam::Vec3) -> [i8; 4] {
    let c = |v: f32| -> i8 {
        let x = v.clamp(-1.0, 1.0) * 127.0;
        let a = x.abs();
        let i = a as i32;
        let rounded = i + i32::from(a - i as f32 >= 0.5);
        (if x < 0.0 { -rounded } else { rounded }) as i8
    };
    [c(normal.x), c(normal.y), c(normal.z), 127]
}

/// Emit posed clean-room [`ScpRenderPart`] cuboids as world/hand [`crate::mesher::Vertex`] quads.
pub fn emit_scp_parts(
    parts: &[ScpRenderPart],
    world_pose: glam::Mat4,
    white_sprite: crate::hud::Rect,
    light: u32,
    out: &mut Vec<crate::mesher::Vertex>,
) {
    if parts.is_empty() {
        return;
    }
    let uv = [
        (white_sprite.u0 + white_sprite.u1) * 0.5,
        (white_sprite.v0 + white_sprite.v1) * 0.5,
    ];
    out.reserve(parts.len() * 24);
    for part in parts {
        let pivot = glam::Vec3::from_array(part.pivot);
        let offset = glam::Vec3::from_array(part.offset);
        let rot = glam::Quat::from_euler(
            glam::EulerRot::ZYX,
            part.rot_deg[2].to_radians(),
            part.rot_deg[1].to_radians(),
            part.rot_deg[0].to_radians(),
        );
        let m = world_pose
            * glam::Mat4::from_translation(pivot + offset)
            * glam::Mat4::from_quat(rot)
            * glam::Mat4::from_translation(-pivot);
        let [x0, y0, z0] = part.min;
        let [x1, y1, z1] = part.max;
        let corners = [
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        let color = crate::hud::rgba(part.rgba[0], part.rgba[1], part.rgba[2], part.rgba[3]);
        const FACES: [[usize; 4]; 6] = [
            [0, 3, 2, 1], // -Z
            [4, 5, 6, 7], // +Z
            [0, 4, 7, 3], // -X
            [1, 2, 6, 5], // +X
            [0, 1, 5, 4], // -Y
            [3, 7, 6, 2], // +Y
        ];
        for face in FACES {
            let p = face.map(|idx| m.transform_point3(glam::Vec3::from_array(corners[idx])));
            let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(glam::Vec3::Y);
            let packed_normal = pack_normal(normal);
            for pos in p {
                out.push(crate::mesher::Vertex {
                    pos: pos.to_array(),
                    uv,
                    layer: 0,
                    color,
                    light,
                    normal: packed_normal,
                    glint_uv: [0.0, 0.0],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_scp_kinds_pose_distinct_parts() {
        let reg = ScpAssetRegistry::builtin();
        for kind in [
            ScpKind::Scp173,
            ScpKind::Scp096,
            ScpKind::Scp049,
            ScpKind::Scp106,
            ScpKind::Scp939,
            ScpKind::Scp0492,
        ] {
            let parts = pose_scp_entity(&reg, scp_kind_asset_id(kind), "walk", 0.2);
            assert!(
                parts.len() >= 5,
                "{kind:?} should have multi-part silhouette"
            );
        }
        let enrage = pose_scp_entity(&reg, "scp:scp096", "enrage", 0.15);
        let arm = enrage.iter().find(|p| p.name == "arm_l").unwrap();
        assert!(arm.rot_deg[0] < -100.0);
    }

    #[test]
    fn key_scp_items_resolve_parts() {
        let reg = ScpAssetRegistry::builtin();
        for kind in [
            ScpItemKind::Keycard,
            ScpItemKind::Medkit,
            ScpItemKind::Radio,
            ScpItemKind::MicroHid,
        ] {
            let parts = scp_item_parts(&reg, scp_item_asset_id(kind));
            assert!(!parts.is_empty(), "{kind:?} must have fallback geometry");
        }
    }

    #[test]
    fn entity_state_and_held_items_emit_valid_quads() {
        let reg = ScpAssetRegistry::builtin();
        let enraged = pose_scp_entity_state(&reg, ScpKind::Scp096, 0, 0.9, 0.15);
        let arm = enraged.iter().find(|p| p.name == "arm_l").unwrap();
        assert!(arm.rot_deg[0] < -100.0);

        assert_eq!(
            scp_item_kind_from_id("scp:keycard"),
            Some(ScpItemKind::Keycard)
        );
        assert_eq!(
            scp_item_kind_from_id("scp:micro_hid"),
            Some(ScpItemKind::MicroHid)
        );
        assert_eq!(scp_item_kind_from_id("minecraft:stick"), None);

        let white = crate::hud::Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 1,
            h: 1,
        };
        let mut verts = Vec::new();
        emit_scp_parts(
            &enraged,
            glam::Mat4::IDENTITY,
            white,
            240 | (240 << 8),
            &mut verts,
        );
        assert_eq!(verts.len(), enraged.len() * 24);
        assert!(verts.iter().all(|v| v.pos.iter().all(|c| c.is_finite())));
    }
}
