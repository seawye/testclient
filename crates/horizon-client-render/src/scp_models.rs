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
}
