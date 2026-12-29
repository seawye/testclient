//! SCP: Am I Alive? custom asset registry, `manifest.toml` loader,
//! procedural clean-room fallback geometry/textures/audio cues, and keyframe
//! animation clips.
//!
//! All assets are clean-room and self-contained so SCP anomalies (`173`, `096`,
//! `049`, `106`, `939`, `049-2`) and SCP equipment (`keycard`, `medkit`,
//! `radio`, `micro_hid`, firearms, anomalies) render distinctly out of the box
//! without external Mojang copyrighted assets, while still permitting resource
//! pack and `scp:assets/v1` `AssetSync` overrides.

use crate::obj::{ParsedObj, parse_obj};
use crate::resource_source::ResourceSource;
use std::collections::{BTreeMap, HashMap};

pub const MANIFEST_PATH: &str = "assets/scp/manifest.toml";
pub const DEFAULT_MANIFEST_TOML: &str =
    include_str!("../../horizon-client/assets/scp/manifest.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct ScpPartSpec {
    pub name: &'static str,
    /// `[min_x, min_y, min_z]` in block/meter units centered on X/Z, Y from feet=0.
    pub from: [f32; 3],
    /// `[max_x, max_y, max_z]`
    pub to: [f32; 3],
    /// Pivot point `[x, y, z]` for animation rotations.
    pub pivot: [f32; 3],
    /// Fallback RGBA colour when no external PNG texture is loaded.
    pub rgba: [u8; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpKeyframe {
    pub time_secs: f32,
    pub part: &'static str,
    pub rot_deg: [f32; 3],
    pub offset: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpAnimationClip {
    pub name: &'static str,
    pub duration_secs: f32,
    pub looping: bool,
    pub keyframes: Vec<ScpKeyframe>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampledPartPose {
    pub part: &'static str,
    pub rot_deg: [f32; 3],
    pub offset: [f32; 3],
}

impl ScpAnimationClip {
    /// Sample interpolated `[rot_deg, offset]` for each animated part at `time_secs`.
    pub fn sample_pose(&self, time_secs: f32) -> Vec<SampledPartPose> {
        let t = if self.duration_secs <= 0.0 {
            0.0
        } else if self.looping {
            time_secs.rem_euclid(self.duration_secs)
        } else {
            time_secs.clamp(0.0, self.duration_secs)
        };
        let mut by_part: BTreeMap<&'static str, Vec<&ScpKeyframe>> = BTreeMap::new();
        for kf in &self.keyframes {
            by_part.entry(kf.part).or_default().push(kf);
        }
        let mut poses = Vec::with_capacity(by_part.len());
        for (part, mut frames) in by_part {
            frames.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
            let first = frames[0];
            let last = frames[frames.len() - 1];
            if t <= first.time_secs || frames.len() == 1 {
                poses.push(SampledPartPose {
                    part,
                    rot_deg: first.rot_deg,
                    offset: first.offset,
                });
                continue;
            }
            if t >= last.time_secs {
                poses.push(SampledPartPose {
                    part,
                    rot_deg: last.rot_deg,
                    offset: last.offset,
                });
                continue;
            }
            let idx = frames
                .windows(2)
                .position(|w| t >= w[0].time_secs && t <= w[1].time_secs)
                .unwrap_or(0);
            let a = frames[idx];
            let b = frames[idx + 1];
            let span = (b.time_secs - a.time_secs).max(1e-5);
            let alpha = ((t - a.time_secs) / span).clamp(0.0, 1.0);
            poses.push(SampledPartPose {
                part,
                rot_deg: lerp3(a.rot_deg, b.rot_deg, alpha),
                offset: lerp3(a.offset, b.offset, alpha),
            });
        }
        poses
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpEntityAsset {
    pub id: String,
    pub display_name: String,
    pub model_path: String,
    pub texture_path: String,
    pub width: f32,
    pub height: f32,
    pub fallback_parts: Vec<ScpPartSpec>,
    pub animations: Vec<ScpAnimationClip>,
}

impl ScpEntityAsset {
    pub fn animation(&self, name: &str) -> Option<&ScpAnimationClip> {
        self.animations.iter().find(|a| a.name == name)
    }

    pub fn procedural_obj(&self) -> String {
        parts_to_obj(&self.id, &self.fallback_parts)
    }

    /// Deterministic 16x16 RGBA texture derived cleanly from the entity's parts palette.
    pub fn procedural_texture_rgba(&self) -> (u32, u32, Vec<u8>) {
        procedural_texture_from_parts(&self.id, &self.fallback_parts)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpItemAsset {
    pub id: String,
    pub display_name: String,
    pub model_path: String,
    pub texture_path: String,
    pub fallback_parts: Vec<ScpPartSpec>,
}

impl ScpItemAsset {
    pub fn procedural_obj(&self) -> String {
        parts_to_obj(&self.id, &self.fallback_parts)
    }

    pub fn procedural_texture_rgba(&self) -> (u32, u32, Vec<u8>) {
        procedural_texture_from_parts(&self.id, &self.fallback_parts)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpSoundCue {
    pub id: String,
    pub ogg_path: String,
    pub volume: f32,
    pub pitch: f32,
    pub attenuation_blocks: f32,
    pub cue_hz: f32,
}

impl ScpSoundCue {
    /// Clean-room synthesized 22050 Hz PCM mono fallback audio cue (120 ms).
    pub fn procedural_tone_pcm(&self) -> (u32, Vec<i16>) {
        const SAMPLE_RATE: u32 = 22_050;
        let len = (SAMPLE_RATE as f32 * 0.12) as usize;
        let mut out = Vec::with_capacity(len);
        let freq = (self.cue_hz * self.pitch).clamp(40.0, 4000.0);
        for i in 0..len {
            let t = i as f32 / SAMPLE_RATE as f32;
            let env = (1.0 - (i as f32 / len as f32)).powf(1.5);
            let sample = (t * freq * std::f32::consts::TAU).sin() * env * self.volume * 12000.0;
            out.push(sample.clamp(-32767.0, 32767.0) as i16);
        }
        (SAMPLE_RATE, out)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScpAssetRegistry {
    pub schema_version: u32,
    pub pack_id: String,
    entities: BTreeMap<String, ScpEntityAsset>,
    items: BTreeMap<String, ScpItemAsset>,
    sounds: BTreeMap<String, ScpSoundCue>,
    overrides: HashMap<String, String>,
}

impl ScpAssetRegistry {
    /// Load manifest from `ResourceSource` (`assets/scp/manifest.toml`), falling back
    /// to the embedded clean-room `DEFAULT_MANIFEST_TOML`.
    pub fn load_from_source(source: Option<&ResourceSource>) -> Self {
        let text = source
            .and_then(|src| src.read(MANIFEST_PATH).ok())
            .and_then(|bytes| String::from_utf8(bytes).ok());
        match text.as_deref().and_then(|t| Self::parse_toml(t).ok()) {
            Some(reg) => reg,
            None => Self::parse_toml(DEFAULT_MANIFEST_TOML).expect("embedded manifest valid"),
        }
    }

    pub fn builtin() -> Self {
        Self::load_from_source(None)
    }

    /// Parse manifest TOML (`schema_version`, `pack_id`, `[[entities]]`, `[[items]]`, `[[sounds]]`).
    pub fn parse_toml(toml_text: &str) -> Result<Self, String> {
        let mut reg = Self {
            schema_version: 1,
            pack_id: "scp-core-assets".into(),
            ..Default::default()
        };
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Table {
            Root,
            Entity,
            Item,
            Sound,
        }
        let mut table = Table::Root;
        let mut cur: BTreeMap<String, String> = BTreeMap::new();

        let flush = |table: Table,
                     cur: &mut BTreeMap<String, String>,
                     reg: &mut Self|
         -> Result<(), String> {
            if cur.is_empty() {
                return Ok(());
            }
            match table {
                Table::Root => {}
                Table::Entity => {
                    let id = cur.remove("id").ok_or("[[entities]] missing id")?;
                    let display_name = cur.remove("display_name").unwrap_or_else(|| id.clone());
                    let model_path = cur.remove("model").unwrap_or_default();
                    let texture_path = cur.remove("texture").unwrap_or_default();
                    let width = cur
                        .remove("width")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(0.65);
                    let height = cur
                        .remove("height")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(1.85);
                    let fallback_parts = builtin_entity_parts(&id);
                    let animations = builtin_entity_animations(&id);
                    reg.entities.insert(
                        id.clone(),
                        ScpEntityAsset {
                            id,
                            display_name,
                            model_path,
                            texture_path,
                            width,
                            height,
                            fallback_parts,
                            animations,
                        },
                    );
                }
                Table::Item => {
                    let id = cur.remove("id").ok_or("[[items]] missing id")?;
                    let display_name = cur.remove("display_name").unwrap_or_else(|| id.clone());
                    let model_path = cur.remove("model").unwrap_or_default();
                    let texture_path = cur.remove("texture").unwrap_or_default();
                    let fallback_parts = builtin_item_parts(&id);
                    reg.items.insert(
                        id.clone(),
                        ScpItemAsset {
                            id,
                            display_name,
                            model_path,
                            texture_path,
                            fallback_parts,
                        },
                    );
                }
                Table::Sound => {
                    let id = cur.remove("id").ok_or("[[sounds]] missing id")?;
                    let ogg_path = cur.remove("ogg").unwrap_or_default();
                    let volume = cur
                        .remove("volume")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(1.0);
                    let pitch = cur
                        .remove("pitch")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(1.0);
                    let attenuation_blocks = cur
                        .remove("attenuation_blocks")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(16.0);
                    let cue_hz = cur
                        .remove("cue_hz")
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(220.0);
                    reg.sounds.insert(
                        id.clone(),
                        ScpSoundCue {
                            id,
                            ogg_path,
                            volume,
                            pitch,
                            attenuation_blocks,
                            cue_hz,
                        },
                    );
                }
            }
            cur.clear();
            Ok(())
        };

        for raw in toml_text.lines() {
            let line = strip_toml_comment(raw).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with("[[") && line.ends_with("]]") {
                flush(table, &mut cur, &mut reg)?;
                let name = line[2..line.len() - 2].trim();
                table = match name {
                    "entities" => Table::Entity,
                    "items" => Table::Item,
                    "sounds" => Table::Sound,
                    other => return Err(format!("unknown manifest table [[{other}]]")),
                };
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                return Err(format!("invalid manifest line: {line}"));
            };
            let key = k.trim();
            let val = unquote_toml(v.trim());
            if table == Table::Root {
                match key {
                    "schema_version" => {
                        reg.schema_version = val.parse().map_err(|_| "bad schema_version")?;
                    }
                    "pack_id" => reg.pack_id = val,
                    _ => {}
                }
            } else {
                cur.insert(key.to_owned(), val);
            }
        }
        flush(table, &mut cur, &mut reg)?;
        Ok(reg)
    }

    /// Apply server `scp:assets/v1` `AssetSync` overrides (`id -> path`).
    pub fn apply_sync(&mut self, pack_id: &str, overrides: &[(String, String)]) {
        if !pack_id.is_empty() {
            self.pack_id = pack_id.to_owned();
        }
        for (id, path) in overrides {
            self.overrides.insert(id.clone(), path.clone());
            if let Some(ent) = self.entities.get_mut(id) {
                if path.ends_with(".obj") {
                    ent.model_path = path.clone();
                } else if path.ends_with(".png") {
                    ent.texture_path = path.clone();
                }
            } else if let Some(item) = self.items.get_mut(id) {
                if path.ends_with(".obj") {
                    item.model_path = path.clone();
                } else if path.ends_with(".png") {
                    item.texture_path = path.clone();
                }
            } else if let Some(sound) = self.sounds.get_mut(id)
                && path.ends_with(".ogg")
            {
                sound.ogg_path = path.clone();
            }
        }
    }

    /// Reload manifest from `source` while preserving any server-synced `scp:assets/v1` overrides.
    pub fn reload_from_source(&mut self, source: Option<&ResourceSource>) {
        let mut next = Self::load_from_source(source);
        if !self.overrides.is_empty() {
            let pairs: Vec<(String, String)> = self
                .overrides
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            next.apply_sync(&self.pack_id, &pairs);
        }
        *self = next;
    }

    pub fn entity(&self, id: &str) -> Option<&ScpEntityAsset> {
        self.entities.get(id)
    }

    pub fn item(&self, id: &str) -> Option<&ScpItemAsset> {
        self.items.get(id)
    }

    pub fn sound(&self, id: &str) -> Option<&ScpSoundCue> {
        self.sounds.get(id)
    }

    pub fn entities(&self) -> impl Iterator<Item = &ScpEntityAsset> {
        self.entities.values()
    }

    pub fn items(&self) -> impl Iterator<Item = &ScpItemAsset> {
        self.items.values()
    }

    pub fn sounds(&self) -> impl Iterator<Item = &ScpSoundCue> {
        self.sounds.values()
    }

    pub fn override_for(&self, id: &str) -> Option<&str> {
        self.overrides.get(id).map(String::as_str)
    }

    /// Resolve a parsed OBJ model for `id` (`scp:scp173`, `scp:keycard`, etc.):
    /// loads from `source` if present, otherwise uses the procedural clean-room fallback.
    pub fn resolve_model_obj(
        &self,
        id: &str,
        source: Option<&ResourceSource>,
    ) -> Result<ParsedObj, String> {
        let model_path = self
            .entities
            .get(id)
            .map(|e| e.model_path.as_str())
            .or_else(|| self.items.get(id).map(|i| i.model_path.as_str()))
            .ok_or_else(|| format!("unknown scp asset {id}"))?;
        if let Some(src) = source
            && !model_path.is_empty()
            && let Ok(bytes) = src.read(model_path)
            && let Ok(text) = std::str::from_utf8(&bytes)
        {
            return parse_obj(text);
        }
        if let Some(ent) = self.entities.get(id) {
            return parse_obj(&ent.procedural_obj());
        }
        if let Some(item) = self.items.get(id) {
            return parse_obj(&item.procedural_obj());
        }
        Err(format!("unknown scp asset {id}"))
    }
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote_toml(val: &str) -> String {
    if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') {
        val[1..val.len() - 1].to_owned()
    } else {
        val.to_owned()
    }
}

fn part(
    name: &'static str,
    from: [f32; 3],
    to: [f32; 3],
    pivot: [f32; 3],
    rgba: [u8; 4],
) -> ScpPartSpec {
    ScpPartSpec {
        name,
        from,
        to,
        pivot,
        rgba,
    }
}

/// Clean-room distinct silhouettes for each SCP anomaly.
fn builtin_entity_parts(id: &str) -> Vec<ScpPartSpec> {
    match id {
        // SCP-173: concrete peanut/pillar torso, stubby limbs, rebar neck, painted face plate
        "scp:scp173" => vec![
            part(
                "legs",
                [-0.20, 0.0, -0.14],
                [0.20, 0.65, 0.14],
                [0.0, 0.65, 0.0],
                [168, 160, 148, 255],
            ),
            part(
                "torso",
                [-0.26, 0.65, -0.18],
                [0.26, 1.48, 0.18],
                [0.0, 1.0, 0.0],
                [182, 174, 160, 255],
            ),
            part(
                "arm_l",
                [-0.42, 0.95, -0.07],
                [-0.26, 1.38, 0.15],
                [-0.26, 1.34, 0.0],
                [170, 162, 148, 255],
            ),
            part(
                "arm_r",
                [0.26, 0.95, -0.07],
                [0.42, 1.38, 0.15],
                [0.26, 1.34, 0.0],
                [170, 162, 148, 255],
            ),
            part(
                "head",
                [-0.22, 1.48, -0.19],
                [0.22, 2.02, 0.19],
                [0.0, 1.48, 0.0],
                [190, 182, 168, 255],
            ),
            part(
                "face_mark",
                [-0.14, 1.62, 0.19],
                [0.14, 1.92, 0.205],
                [0.0, 1.48, 0.0],
                [148, 42, 32, 255],
            ),
        ],
        // SCP-096: tall gaunt pale humanoid with elongated arms and jaw
        "scp:scp096" => vec![
            part(
                "leg_l",
                [-0.16, 0.0, -0.09],
                [-0.03, 1.05, 0.09],
                [-0.09, 1.05, 0.0],
                [218, 212, 208, 255],
            ),
            part(
                "leg_r",
                [0.03, 0.0, -0.09],
                [0.16, 1.05, 0.09],
                [0.09, 1.05, 0.0],
                [218, 212, 208, 255],
            ),
            part(
                "torso",
                [-0.17, 1.05, -0.11],
                [0.17, 1.88, 0.11],
                [0.0, 1.45, 0.0],
                [224, 218, 214, 255],
            ),
            part(
                "arm_l",
                [-0.29, 0.62, -0.06],
                [-0.17, 1.85, 0.06],
                [-0.23, 1.82, 0.0],
                [214, 206, 202, 255],
            ),
            part(
                "arm_r",
                [0.17, 0.62, -0.06],
                [0.29, 1.85, 0.06],
                [0.23, 1.82, 0.0],
                [214, 206, 202, 255],
            ),
            part(
                "head",
                [-0.14, 1.88, -0.14],
                [0.14, 2.36, 0.14],
                [0.0, 1.88, 0.0],
                [230, 222, 218, 255],
            ),
            part(
                "jaw",
                [-0.10, 1.78, 0.04],
                [0.10, 1.94, 0.15],
                [0.0, 1.88, 0.0],
                [160, 46, 46, 255],
            ),
        ],
        // SCP-049: dark robed Plague Doctor with ivory beak mask
        "scp:scp049" => vec![
            part(
                "robe_lower",
                [-0.24, 0.0, -0.18],
                [0.24, 0.88, 0.18],
                [0.0, 0.88, 0.0],
                [24, 26, 30, 255],
            ),
            part(
                "torso",
                [-0.23, 0.88, -0.16],
                [0.23, 1.52, 0.16],
                [0.0, 1.2, 0.0],
                [32, 35, 40, 255],
            ),
            part(
                "arm_l",
                [-0.36, 0.84, -0.08],
                [-0.23, 1.48, 0.08],
                [-0.23, 1.44, 0.0],
                [28, 30, 35, 255],
            ),
            part(
                "arm_r",
                [0.23, 0.84, -0.08],
                [0.36, 1.48, 0.08],
                [0.23, 1.44, 0.0],
                [28, 30, 35, 255],
            ),
            part(
                "hood",
                [-0.19, 1.52, -0.19],
                [0.19, 1.92, 0.19],
                [0.0, 1.52, 0.0],
                [22, 24, 28, 255],
            ),
            part(
                "beak_mask",
                [-0.10, 1.58, 0.17],
                [0.10, 1.78, 0.36],
                [0.0, 1.52, 0.0],
                [228, 224, 212, 255],
            ),
        ],
        // SCP-106: corroded dark tar humanoid
        "scp:scp106" => vec![
            part(
                "leg_l",
                [-0.17, 0.0, -0.10],
                [-0.03, 0.86, 0.10],
                [-0.10, 0.86, 0.0],
                [26, 22, 20, 255],
            ),
            part(
                "leg_r",
                [0.03, 0.0, -0.10],
                [0.17, 0.86, 0.10],
                [0.10, 0.86, 0.0],
                [26, 22, 20, 255],
            ),
            part(
                "torso",
                [-0.22, 0.86, -0.14],
                [0.22, 1.50, 0.14],
                [0.0, 1.18, 0.0],
                [34, 28, 24, 255],
            ),
            part(
                "arm_l",
                [-0.34, 0.78, -0.08],
                [-0.22, 1.46, 0.08],
                [-0.22, 1.42, 0.0],
                [28, 24, 22, 255],
            ),
            part(
                "arm_r",
                [0.22, 0.78, -0.08],
                [0.34, 1.46, 0.08],
                [0.22, 1.42, 0.0],
                [28, 24, 22, 255],
            ),
            part(
                "head",
                [-0.16, 1.50, -0.16],
                [0.16, 1.86, 0.16],
                [0.0, 1.50, 0.0],
                [44, 38, 34, 255],
            ),
        ],
        // SCP-939: quadrupedal crimson-skinned eyeless predator
        "scp:scp939" => vec![
            part(
                "body",
                [-0.32, 0.48, -0.58],
                [0.32, 0.98, 0.44],
                [0.0, 0.72, 0.0],
                [156, 44, 42, 255],
            ),
            part(
                "leg_fl",
                [-0.34, 0.0, 0.22],
                [-0.18, 0.52, 0.38],
                [-0.26, 0.52, 0.30],
                [136, 36, 34, 255],
            ),
            part(
                "leg_fr",
                [0.18, 0.0, 0.22],
                [0.34, 0.52, 0.38],
                [0.26, 0.52, 0.30],
                [136, 36, 34, 255],
            ),
            part(
                "leg_bl",
                [-0.34, 0.0, -0.54],
                [-0.18, 0.52, -0.38],
                [-0.26, 0.52, -0.46],
                [136, 36, 34, 255],
            ),
            part(
                "leg_br",
                [0.18, 0.0, -0.54],
                [0.34, 0.52, -0.38],
                [0.26, 0.52, -0.46],
                [136, 36, 34, 255],
            ),
            part(
                "head",
                [-0.22, 0.58, 0.44],
                [0.22, 1.02, 0.88],
                [0.0, 0.76, 0.44],
                [174, 52, 48, 255],
            ),
            part(
                "spines",
                [-0.06, 0.98, -0.46],
                [0.06, 1.16, 0.36],
                [0.0, 0.98, 0.0],
                [198, 90, 74, 255],
            ),
        ],
        // SCP-049-2: hunched cured zombie instance
        _ => vec![
            part(
                "leg_l",
                [-0.16, 0.0, -0.09],
                [-0.02, 0.80, 0.09],
                [-0.09, 0.80, 0.0],
                [72, 82, 74, 255],
            ),
            part(
                "leg_r",
                [0.02, 0.0, -0.09],
                [0.16, 0.80, 0.09],
                [0.09, 0.80, 0.0],
                [72, 82, 74, 255],
            ),
            part(
                "torso",
                [-0.20, 0.80, -0.13],
                [0.20, 1.44, 0.13],
                [0.0, 1.12, 0.0],
                [88, 96, 86, 255],
            ),
            part(
                "arm_l",
                [-0.32, 0.86, 0.0],
                [-0.20, 1.40, 0.28],
                [-0.26, 1.38, 0.0],
                [96, 108, 94, 255],
            ),
            part(
                "arm_r",
                [0.20, 0.86, 0.0],
                [0.32, 1.40, 0.28],
                [0.26, 1.38, 0.0],
                [96, 108, 94, 255],
            ),
            part(
                "head",
                [-0.16, 1.44, -0.14],
                [0.16, 1.80, 0.18],
                [0.0, 1.44, 0.0],
                [108, 122, 104, 255],
            ),
        ],
    }
}

fn builtin_item_parts(id: &str) -> Vec<ScpPartSpec> {
    match id {
        "scp:keycard" => vec![
            part(
                "card",
                [-0.22, 0.02, -0.14],
                [0.22, 0.06, 0.14],
                [0.0, 0.04, 0.0],
                [56, 189, 248, 255],
            ),
            part(
                "stripe",
                [-0.22, 0.06, -0.08],
                [0.22, 0.065, -0.02],
                [0.0, 0.04, 0.0],
                [217, 119, 6, 255],
            ),
        ],
        "scp:medkit" => vec![
            part(
                "case",
                [-0.26, 0.0, -0.18],
                [0.26, 0.24, 0.18],
                [0.0, 0.12, 0.0],
                [228, 233, 240, 255],
            ),
            part(
                "cross_v",
                [-0.04, 0.24, -0.10],
                [0.04, 0.25, 0.10],
                [0.0, 0.12, 0.0],
                [220, 38, 38, 255],
            ),
            part(
                "cross_h",
                [-0.10, 0.24, -0.04],
                [0.10, 0.25, 0.04],
                [0.0, 0.12, 0.0],
                [220, 38, 38, 255],
            ),
        ],
        "scp:radio" => vec![
            part(
                "body",
                [-0.10, 0.0, -0.06],
                [0.10, 0.28, 0.06],
                [0.0, 0.14, 0.0],
                [38, 48, 61, 255],
            ),
            part(
                "antenna",
                [0.05, 0.28, -0.02],
                [0.08, 0.48, 0.02],
                [0.06, 0.28, 0.0],
                [140, 153, 170, 255],
            ),
        ],
        "scp:micro_hid" => vec![
            part(
                "chassis",
                [-0.14, 0.06, -0.44],
                [0.14, 0.30, 0.36],
                [0.0, 0.18, 0.0],
                [23, 29, 38, 255],
            ),
            part(
                "coil",
                [-0.11, 0.09, 0.36],
                [0.11, 0.27, 0.64],
                [0.0, 0.18, 0.36],
                [56, 189, 248, 255],
            ),
        ],
        _ => vec![part(
            "item_body",
            [-0.14, 0.0, -0.14],
            [0.14, 0.22, 0.14],
            [0.0, 0.11, 0.0],
            [140, 153, 170, 255],
        )],
    }
}

fn builtin_entity_animations(id: &str) -> Vec<ScpAnimationClip> {
    let mut clips = vec![
        ScpAnimationClip {
            name: "idle",
            duration_secs: 2.0,
            looping: true,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "torso",
                    rot_deg: [0.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 1.0,
                    part: "torso",
                    rot_deg: [1.5, 0.0, 0.0],
                    offset: [0.0, 0.015, 0.0],
                },
                ScpKeyframe {
                    time_secs: 2.0,
                    part: "torso",
                    rot_deg: [0.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
            ],
        },
        ScpAnimationClip {
            name: "walk",
            duration_secs: 0.8,
            looping: true,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "leg_l",
                    rot_deg: [22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.4,
                    part: "leg_l",
                    rot_deg: [-22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.8,
                    part: "leg_l",
                    rot_deg: [22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "leg_r",
                    rot_deg: [-22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.4,
                    part: "leg_r",
                    rot_deg: [22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.8,
                    part: "leg_r",
                    rot_deg: [-22.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
            ],
        },
        ScpAnimationClip {
            name: "sprint",
            duration_secs: 0.45,
            looping: true,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "torso",
                    rot_deg: [14.0, 0.0, 0.0],
                    offset: [0.0, 0.04, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.225,
                    part: "torso",
                    rot_deg: [18.0, 0.0, 0.0],
                    offset: [0.0, -0.02, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.45,
                    part: "torso",
                    rot_deg: [14.0, 0.0, 0.0],
                    offset: [0.0, 0.04, 0.0],
                },
            ],
        },
        ScpAnimationClip {
            name: "attack",
            duration_secs: 0.35,
            looping: false,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "arm_r",
                    rot_deg: [-20.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.14,
                    part: "arm_r",
                    rot_deg: [-95.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.08],
                },
                ScpKeyframe {
                    time_secs: 0.35,
                    part: "arm_r",
                    rot_deg: [0.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.0],
                },
            ],
        },
    ];
    if id == "scp:scp096" {
        clips.push(ScpAnimationClip {
            name: "enrage",
            duration_secs: 0.6,
            looping: true,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "arm_l",
                    rot_deg: [-120.0, 0.0, -18.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.3,
                    part: "arm_l",
                    rot_deg: [-145.0, 0.0, -8.0],
                    offset: [0.0, 0.03, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.6,
                    part: "arm_l",
                    rot_deg: [-120.0, 0.0, -18.0],
                    offset: [0.0, 0.0, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "jaw",
                    rot_deg: [28.0, 0.0, 0.0],
                    offset: [0.0, -0.05, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.3,
                    part: "jaw",
                    rot_deg: [36.0, 0.0, 0.0],
                    offset: [0.0, -0.07, 0.0],
                },
                ScpKeyframe {
                    time_secs: 0.6,
                    part: "jaw",
                    rot_deg: [28.0, 0.0, 0.0],
                    offset: [0.0, -0.05, 0.0],
                },
            ],
        });
    }
    if id == "scp:scp173" {
        clips.push(ScpAnimationClip {
            name: "blink_snap",
            duration_secs: 0.25,
            looping: false,
            keyframes: vec![
                ScpKeyframe {
                    time_secs: 0.0,
                    part: "arm_l",
                    rot_deg: [-85.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.12],
                },
                ScpKeyframe {
                    time_secs: 0.1,
                    part: "arm_l",
                    rot_deg: [-110.0, -20.0, 0.0],
                    offset: [0.0, 0.0, 0.18],
                },
                ScpKeyframe {
                    time_secs: 0.25,
                    part: "arm_l",
                    rot_deg: [-85.0, 0.0, 0.0],
                    offset: [0.0, 0.0, 0.12],
                },
            ],
        });
    }
    clips
}

fn parts_to_obj(id: &str, parts: &[ScpPartSpec]) -> String {
    use std::fmt::Write as _;
    let mut out = format!("# Clean-room SCP fallback OBJ for {id}\n");
    out.push_str("vt 0.0 0.0\nvt 1.0 0.0\nvt 1.0 1.0\nvt 0.0 1.0\n");
    let mut v_base = 1usize;
    for part in parts {
        let _ = writeln!(out, "o {}", part.name);
        let [x0, y0, z0] = part.from;
        let [x1, y1, z1] = part.to;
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
        for [x, y, z] in corners {
            let _ = writeln!(out, "v {x:.4} {y:.4} {z:.4}");
        }
        let faces = [
            [0, 3, 2, 1], // -Z
            [4, 5, 6, 7], // +Z
            [0, 4, 7, 3], // -X
            [1, 2, 6, 5], // +X
            [0, 1, 5, 4], // -Y
            [3, 7, 6, 2], // +Y
        ];
        for [a, b, c, d] in faces {
            let _ = writeln!(
                out,
                "f {}/1 {}/2 {}/3 {}/4",
                v_base + a,
                v_base + b,
                v_base + c,
                v_base + d
            );
        }
        v_base += 8;
    }
    out
}

fn procedural_texture_from_parts(id: &str, parts: &[ScpPartSpec]) -> (u32, u32, Vec<u8>) {
    const W: u32 = 16;
    const H: u32 = 16;
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    let primary = parts.first().map_or([128, 128, 128, 255], |p| p.rgba);
    let accent = parts.last().map_or(primary, |p| p.rgba);
    let seed = id.bytes().fold(0x811C_9DC5u32, |h, b| {
        h.wrapping_mul(0x0100_0193) ^ u32::from(b)
    });
    for y in 0..H {
        for x in 0..W {
            let idx = ((y * W + x) * 4) as usize;
            let use_accent = (x >= 4 && x < 12 && y >= 4 && y < 10) && accent != primary;
            let base = if use_accent { accent } else { primary };
            let jitter = (((x * 17 + y * 31 + seed) % 15) as i16) - 7;
            rgba[idx] = (i16::from(base[0]) + jitter).clamp(0, 255) as u8;
            rgba[idx + 1] = (i16::from(base[1]) + jitter).clamp(0, 255) as u8;
            rgba[idx + 2] = (i16::from(base[2]) + jitter).clamp(0, 255) as u8;
            rgba[idx + 3] = base[3];
        }
    }
    (W, H, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_loads_all_scp_entities_items_and_sounds() {
        let reg = ScpAssetRegistry::builtin();
        assert_eq!(reg.schema_version, 1);
        assert_eq!(reg.pack_id, "scp-core-assets");
        assert_eq!(reg.entities().count(), 6);
        assert_eq!(reg.items().count(), 16);
        assert_eq!(reg.sounds().count(), 12);
        for ent in reg.entities() {
            let parsed = reg.resolve_model_obj(&ent.id, None).unwrap();
            assert!(!parsed.faces.is_empty(), "{} must have OBJ faces", ent.id);
            let (w, h, tex) = ent.procedural_texture_rgba();
            assert_eq!(tex.len(), (w * h * 4) as usize);
            assert!(ent.animation("idle").is_some());
        }
        for item in reg.items() {
            let parsed = reg.resolve_model_obj(&item.id, None).unwrap();
            assert!(!parsed.faces.is_empty(), "{} must have OBJ faces", item.id);
            let (w, h, tex) = item.procedural_texture_rgba();
            assert_eq!(tex.len(), (w * h * 4) as usize);
        }
        for cue in reg.sounds() {
            assert!(cue.ogg_path.ends_with(".ogg"), "{}", cue.id);
            let (rate, pcm) = cue.procedural_tone_pcm();
            assert_eq!(rate, 22_050);
            assert!(!pcm.is_empty(), "{}", cue.id);
        }
    }

    #[test]
    fn animation_clip_interpolates_and_loops() {
        let reg = ScpAssetRegistry::builtin();
        let scp096 = reg.entity("scp:scp096").unwrap();
        let enrage = scp096.animation("enrage").unwrap();
        let pose0 = enrage.sample_pose(0.0);
        let pose_mid = enrage.sample_pose(0.15);
        let arm0 = pose0.iter().find(|p| p.part == "arm_l").unwrap();
        let arm_mid = pose_mid.iter().find(|p| p.part == "arm_l").unwrap();
        assert!(arm_mid.rot_deg[0] < arm0.rot_deg[0]);
        // Looping wrap-around matches t=0.
        let pose_wrap = enrage.sample_pose(0.6);
        assert_eq!(pose0, pose_wrap);
    }

    #[test]
    fn asset_sync_overrides_paths() {
        let mut reg = ScpAssetRegistry::builtin();
        reg.apply_sync(
            "custom-site19",
            &[
                ("scp:scp173".into(), "assets/custom/173.obj".into()),
                (
                    "scp:radio.squelch".into(),
                    "assets/custom/squelch.ogg".into(),
                ),
            ],
        );
        assert_eq!(reg.pack_id, "custom-site19");
        assert_eq!(
            reg.entity("scp:scp173").unwrap().model_path,
            "assets/custom/173.obj"
        );
        assert_eq!(
            reg.sound("scp:radio.squelch").unwrap().ogg_path,
            "assets/custom/squelch.ogg"
        );
    }
}
