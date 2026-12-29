//! Client-side SCP Foundation network session state, handshake negotiation,
//! and rate-limited (`<= 5 Hz`) input report coalescing.
//!
//! All `scp:*` channels bypass `horizon:payloads` gating while preserving
//! vanilla compatibility (when a server never sends `scp:handshake/v1`,
//! [`ScpSessionState::active`] remains `false`).

use horizon_client_render::scp_hud::{ScpHudAcousticBlip, ScpHudSnapshot};
use horizon_protocol::scp::{
    ALL_FEATURES, AcousticBlip, AlertBanner, AssetSync, AssetsMessage, BlinkReport, CHANNEL_ASSETS,
    CHANNEL_COMMS, CHANNEL_ENTITY, CHANNEL_FACILITY, CHANNEL_HANDSHAKE, CHANNEL_HUD, CHANNEL_ITEMS,
    CHANNEL_ROLE, ClientHello, CommsMessage, DoorInteract, DoorState, ElevatorState, EntityMessage,
    FacilityMessage, Faction, HandshakeMessage, HudMessage, HudState, IntercomAction,
    IntercomBroadcast, ItemActionResult, ItemsMessage, LookAtReport, PROTOCOL_MAJOR,
    PROTOCOL_MINOR, RadioChannel, RadioControl, RadioState, RoleAssign, RoleId, RoleMessage,
    RoundPhase, RoundState, ScpEntitySpawn, ScpEntityState, ScpItemKind, ScpKind, ScreenEffect,
    ScreenEffectKind, ServerHello, TeslaState, UseScpItem, WarheadAction, WarheadState,
    WarheadStatus, WarheadSwitch, ZoneId, ZoneSync, check_handshake_compatibility,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Disconnect translation key used when client/server SCP protocols are incompatible.
/// Registered in `reconnect.rs` so auto-reconnect never retries a protocol mismatch.
pub const INCOMPATIBLE_KEY: &str = "scp.multiplayer.incompatible";

/// Minimum interval between coalesced `BlinkReport` / `LookAtReport` packets (`<= 5 Hz`).
pub const REPORT_COALESCE_INTERVAL: Duration = Duration::from_millis(200);

/// Maximum acoustic blips retained from SCP-939.
const MAX_ACOUSTIC_BLIPS: usize = 32;

/// Lifetime of an SCP-939 acoustic blip on the HUD before fading out completely.
pub const ACOUSTIC_BLIP_TTL: Duration = Duration::from_secs(4);

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum ScpHandshakePhase {
    #[default]
    Inactive,
    HelloReceived,
    Accepted,
    Rejected(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScpIncompatibleReason {
    pub server_version: String,
    pub client_version: String,
    pub detail: String,
}

impl ScpIncompatibleReason {
    pub fn format_disconnect_reason(&self) -> String {
        format!(
            "Incompatible SCP: Am I Alive? server (server={}, client={}): {}",
            self.server_version, self.client_version, self.detail
        )
    }
}

/// Evaluate a received `scp:handshake/v1` packet on the network thread.
///
/// Returns:
/// - `Ok(Some(bytes))` -> encoded `ClientHello` reply to send immediately.
/// - `Ok(None)` -> `ServerAccept` accepted, no reply needed.
/// - `Err(reason)` -> incompatible / rejected; caller should disconnect with [`INCOMPATIBLE_KEY`].
pub fn handle_clientbound_handshake(data: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let (_, msg) =
        HandshakeMessage::decode(data).map_err(|e| format!("Malformed SCP handshake: {e}"))?;
    match msg {
        HandshakeMessage::ServerHello(hello) => {
            let client_version = crate::build_mismatch::this_build();
            if let Err(detail) =
                check_handshake_compatibility(&hello, PROTOCOL_MAJOR, PROTOCOL_MINOR, ALL_FEATURES)
            {
                let reason = ScpIncompatibleReason {
                    server_version: hello.server_version,
                    client_version,
                    detail,
                };
                return Err(reason.format_disconnect_reason());
            }
            let reply = HandshakeMessage::ClientHello(ClientHello {
                protocol_major: PROTOCOL_MAJOR,
                protocol_minor: PROTOCOL_MINOR,
                client_version,
                supported_features: ALL_FEATURES,
                asset_manifest_sha256: [0u8; 32],
            });
            let bytes = reply
                .encode(1)
                .map_err(|e| format!("Failed to encode SCP ClientHello: {e}"))?;
            Ok(Some(bytes))
        }
        HandshakeMessage::ServerAccept(_) => Ok(None),
        HandshakeMessage::ProtocolReject(reject) => Err(format!(
            "SCP server rejected client ({}): {}",
            reject.code, reject.reason
        )),
        HandshakeMessage::ClientHello(_) => Err("Unexpected ClientHello from server".into()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackedScpEntity {
    pub uuid: [u8; 16],
    pub kind: ScpKind,
    pub state: u8,
    pub anim_id: u8,
    pub rage_pct: f32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveAlert {
    pub severity: u8,
    pub title: String,
    pub subtitle: String,
    pub expires_at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveScreenEffect {
    pub kind: ScreenEffectKind,
    pub intensity: f32,
    pub expires_at: Instant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimedIntercom {
    pub speaker_name: String,
    pub expires_at: Instant,
}

#[derive(Clone, Debug)]
pub struct ScpSessionState {
    pub active: bool,
    pub hud_visible: bool,
    pub handshake_phase: ScpHandshakePhase,
    pub server_version: String,
    pub negotiated_features: u64,
    pub session_id: u64,
    pub server_tick_rate: u16,
    pub role: Option<RoleAssign>,
    pub round: Option<RoundState>,
    pub hud: Option<HudState>,
    pub alert: Option<ActiveAlert>,
    pub screen_effect: Option<ActiveScreenEffect>,
    pub radio: Option<RadioState>,
    pub radio_ptt_active: bool,
    pub intercom: Option<TimedIntercom>,
    pub warhead: Option<WarheadState>,
    pub zones: HashMap<u8, ZoneSync>,
    pub doors: HashMap<[i32; 3], DoorState>,
    pub teslas: HashMap<u32, TeslaState>,
    pub elevators: HashMap<u16, ElevatorState>,
    pub entities: HashMap<[u8; 16], TrackedScpEntity>,
    pub acoustic_blips: Vec<(AcousticBlip, Instant)>,
    pub item_cooldowns: HashMap<u8, ItemActionResult>,
    pub assets: Option<AssetSync>,
    next_seq: u32,
    last_blink_sent: Option<(Instant, bool)>,
    last_look_sent: Option<(Instant, [u8; 16])>,
}

impl Default for ScpSessionState {
    fn default() -> Self {
        Self {
            active: false,
            hud_visible: true,
            handshake_phase: ScpHandshakePhase::Inactive,
            server_version: String::new(),
            negotiated_features: 0,
            session_id: 0,
            server_tick_rate: 20,
            role: None,
            round: None,
            hud: None,
            alert: None,
            screen_effect: None,
            radio: None,
            radio_ptt_active: false,
            intercom: None,
            warhead: None,
            zones: HashMap::new(),
            doors: HashMap::new(),
            teslas: HashMap::new(),
            elevators: HashMap::new(),
            entities: HashMap::new(),
            acoustic_blips: Vec::new(),
            item_cooldowns: HashMap::new(),
            assets: None,
            next_seq: 1,
            last_blink_sent: None,
            last_look_sent: None,
        }
    }
}

impl ScpSessionState {
    pub fn reset(&mut self) {
        let hud_visible = self.hud_visible;
        *self = Self::default();
        self.hud_visible = hud_visible;
    }

    pub fn reset_for_reconfigure(&mut self) {
        self.reset();
    }

    pub fn toggle_hud_panel(&mut self) {
        self.hud_visible = !self.hud_visible;
    }

    /// Drop expired alerts, screen effects, intercom banners, and acoustic blips.
    pub fn prune_expired(&mut self, now: Instant) {
        self.acoustic_blips
            .retain(|(_, at)| now.saturating_duration_since(*at) < ACOUSTIC_BLIP_TTL);
        if self.alert.as_ref().is_some_and(|a| a.expires_at <= now) {
            self.alert = None;
        }
        if self
            .screen_effect
            .as_ref()
            .is_some_and(|e| e.expires_at <= now)
        {
            self.screen_effect = None;
        }
        if self.intercom.as_ref().is_some_and(|i| i.expires_at <= now) {
            self.intercom = None;
        }
    }

    fn alloc_seq(&mut self) -> u32 {
        let s = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        s
    }

    /// Apply a clientbound `scp:*` payload at `now`, updating session/HUD state.
    pub fn apply_payload_at(
        &mut self,
        channel: &str,
        data: &[u8],
        now: Instant,
    ) -> Result<bool, String> {
        match channel {
            CHANNEL_HANDSHAKE => {
                let (_, msg) = HandshakeMessage::decode(data).map_err(|e| e.to_string())?;
                match msg {
                    HandshakeMessage::ServerHello(hello) => {
                        self.active = true;
                        self.server_version = hello.server_version;
                        self.handshake_phase = ScpHandshakePhase::HelloReceived;
                    }
                    HandshakeMessage::ServerAccept(accept) => {
                        self.active = true;
                        self.negotiated_features = accept.negotiated_features;
                        self.session_id = accept.session_id;
                        self.server_tick_rate = accept.server_tick_rate;
                        self.handshake_phase = ScpHandshakePhase::Accepted;
                    }
                    HandshakeMessage::ProtocolReject(reject) => {
                        self.handshake_phase = ScpHandshakePhase::Rejected(reject.reason);
                    }
                    HandshakeMessage::ClientHello(_) => {}
                }
                Ok(true)
            }
            CHANNEL_ROLE => {
                let (_, msg) = RoleMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                match msg {
                    RoleMessage::RoleAssign(r) => self.role = Some(r),
                    RoleMessage::RoundState(r) => self.round = Some(r),
                }
                Ok(true)
            }
            CHANNEL_ENTITY => {
                let (_, msg) = EntityMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                match msg {
                    EntityMessage::Spawn(ScpEntitySpawn {
                        entity_uuid,
                        scp_kind,
                        x,
                        y,
                        z,
                        yaw,
                        pitch,
                    }) => {
                        self.entities.insert(
                            entity_uuid,
                            TrackedScpEntity {
                                uuid: entity_uuid,
                                kind: scp_kind,
                                state: 0,
                                anim_id: 0,
                                rage_pct: 0.0,
                                x,
                                y,
                                z,
                                yaw,
                                pitch,
                            },
                        );
                    }
                    EntityMessage::State(ScpEntityState {
                        entity_uuid,
                        state,
                        anim_id,
                        rage_pct,
                        x,
                        y,
                        z,
                        yaw,
                    }) => {
                        if let Some(ent) = self.entities.get_mut(&entity_uuid) {
                            ent.state = state;
                            ent.anim_id = anim_id;
                            ent.rage_pct = rage_pct;
                            ent.x = x;
                            ent.y = y;
                            ent.z = z;
                            ent.yaw = yaw;
                        }
                    }
                    EntityMessage::Despawn(d) => {
                        self.entities.remove(&d.entity_uuid);
                    }
                    EntityMessage::AcousticBlip(blip) => {
                        if self.acoustic_blips.len() >= MAX_ACOUSTIC_BLIPS {
                            self.acoustic_blips.remove(0);
                        }
                        self.acoustic_blips.push((blip, now));
                    }
                    EntityMessage::BlinkReport(_) | EntityMessage::LookAtReport(_) => {}
                }
                Ok(true)
            }
            CHANNEL_HUD => {
                let (_, msg) = HudMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                match msg {
                    HudMessage::HudState(h) => self.hud = Some(h),
                    HudMessage::AlertBanner(AlertBanner {
                        severity,
                        duration_ms,
                        title,
                        subtitle,
                    }) => {
                        self.alert = Some(ActiveAlert {
                            severity,
                            title,
                            subtitle,
                            expires_at: now + Duration::from_millis(u64::from(duration_ms)),
                        });
                    }
                    HudMessage::ScreenEffect(ScreenEffect {
                        kind,
                        intensity,
                        duration_ms,
                    }) => {
                        self.screen_effect = if kind == ScreenEffectKind::None || duration_ms == 0 {
                            None
                        } else {
                            Some(ActiveScreenEffect {
                                kind,
                                intensity,
                                expires_at: now + Duration::from_millis(u64::from(duration_ms)),
                            })
                        };
                    }
                }
                Ok(true)
            }
            CHANNEL_FACILITY => {
                let (_, msg) = FacilityMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                match msg {
                    FacilityMessage::ZoneSync(z) => {
                        self.zones.insert(z.zone_id as u8, z);
                    }
                    FacilityMessage::DoorState(d) => {
                        self.doors.insert([d.x, d.y, d.z], d);
                    }
                    FacilityMessage::TeslaState(t) => {
                        self.teslas.insert(t.id, t);
                    }
                    FacilityMessage::ElevatorState(e) => {
                        self.elevators.insert(e.id, e);
                    }
                    FacilityMessage::WarheadState(w) => {
                        self.warhead = Some(w);
                    }
                    FacilityMessage::DoorInteract(_)
                    | FacilityMessage::IntercomAction(_)
                    | FacilityMessage::WarheadSwitch(_) => {}
                }
                Ok(true)
            }
            CHANNEL_COMMS => {
                let (_, msg) = CommsMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                match msg {
                    CommsMessage::RadioState(r) => self.radio = Some(r),
                    CommsMessage::IntercomBroadcast(IntercomBroadcast {
                        speaker_name,
                        remaining_ms,
                    }) => {
                        self.intercom = if remaining_ms == 0 {
                            None
                        } else {
                            Some(TimedIntercom {
                                speaker_name,
                                expires_at: now + Duration::from_millis(u64::from(remaining_ms)),
                            })
                        };
                    }
                    CommsMessage::RadioControl(_) => {}
                }
                Ok(true)
            }
            CHANNEL_ITEMS => {
                let (_, msg) = ItemsMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                if let ItemsMessage::ItemActionResult(res) = msg {
                    self.item_cooldowns.insert(res.item_kind as u8, res);
                }
                Ok(true)
            }
            CHANNEL_ASSETS => {
                let (_, msg) = AssetsMessage::decode(data).map_err(|e| e.to_string())?;
                self.active = true;
                let AssetsMessage::AssetSync(sync) = msg;
                self.assets = Some(sync);
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub fn apply_payload(&mut self, channel: &str, data: &[u8]) -> Result<bool, String> {
        self.apply_payload_at(channel, data, Instant::now())
    }

    /// Coalesced / edge-triggered `BlinkReport` (`<= 5 Hz`, max 1 packet per 200ms).
    pub fn next_blink_report(
        &mut self,
        now: Instant,
        blinking: bool,
        blink_remaining_ms: u16,
    ) -> Option<Vec<u8>> {
        if !self.active {
            return None;
        }
        let allow = match self.last_blink_sent {
            None => true,
            Some((last_at, prev_blinking)) => {
                let elapsed = now.saturating_duration_since(last_at);
                elapsed >= REPORT_COALESCE_INTERVAL
                    || (prev_blinking != blinking && elapsed >= Duration::from_millis(100))
            }
        };
        if !allow {
            return None;
        }
        self.last_blink_sent = Some((now, blinking));
        let seq = self.alloc_seq();
        EntityMessage::BlinkReport(BlinkReport {
            blinking,
            blink_remaining_ms,
        })
        .encode(seq)
        .ok()
    }

    /// Coalesced `LookAtReport` (`<= 5 Hz`, max 1 packet per 200ms).
    pub fn next_look_at_report(
        &mut self,
        now: Instant,
        target_entity: [u8; 16],
        angle_cos: f32,
    ) -> Option<Vec<u8>> {
        if !self.active {
            return None;
        }
        let allow = match self.last_look_sent {
            None => true,
            Some((last_at, _)) => {
                now.saturating_duration_since(last_at) >= REPORT_COALESCE_INTERVAL
            }
        };
        if !allow {
            return None;
        }
        self.last_look_sent = Some((now, target_entity));
        let seq = self.alloc_seq();
        EntityMessage::LookAtReport(LookAtReport {
            target_entity,
            angle_cos,
        })
        .encode(seq)
        .ok()
    }

    pub fn encode_radio_control(
        &mut self,
        power: bool,
        channel: RadioChannel,
        ptt_mode: u8,
    ) -> Option<Vec<u8>> {
        self.radio_ptt_active = ptt_mode != 0;
        let seq = self.alloc_seq();
        CommsMessage::RadioControl(RadioControl {
            power,
            channel,
            ptt_mode,
        })
        .encode(seq)
        .ok()
    }

    pub fn encode_door_interact(&mut self, pos: [i32; 3], keycard_slot: u8) -> Option<Vec<u8>> {
        let seq = self.alloc_seq();
        FacilityMessage::DoorInteract(DoorInteract {
            x: pos[0],
            y: pos[1],
            z: pos[2],
            keycard_slot,
        })
        .encode(seq)
        .ok()
    }

    pub fn encode_use_scp_item(
        &mut self,
        slot: u8,
        item_kind: ScpItemKind,
        target_pos: Option<[i32; 3]>,
        target_entity: Option<[u8; 16]>,
    ) -> Option<Vec<u8>> {
        let seq = self.alloc_seq();
        ItemsMessage::UseScpItem(UseScpItem {
            slot,
            item_kind,
            target_pos,
            target_entity,
        })
        .encode(seq)
        .ok()
    }

    pub fn encode_intercom_action(&mut self, active: bool) -> Option<Vec<u8>> {
        let seq = self.alloc_seq();
        FacilityMessage::IntercomAction(IntercomAction { active })
            .encode(seq)
            .ok()
    }

    pub fn encode_warhead_switch(&mut self, action: WarheadAction) -> Option<Vec<u8>> {
        let seq = self.alloc_seq();
        FacilityMessage::WarheadSwitch(WarheadSwitch { action })
            .encode(seq)
            .ok()
    }

    /// Build an immutable HUD snapshot for `horizon_client_render::scp_hud::draw_scp_hud`.
    pub fn hud_snapshot(&self, now: Instant) -> ScpHudSnapshot {
        self.hud_snapshot_at(now, None)
    }

    /// Build an immutable HUD snapshot relative to an optional listener `(position, yaw_deg)`.
    pub fn hud_snapshot_at(
        &self,
        now: Instant,
        listener: Option<([f64; 3], f32)>,
    ) -> ScpHudSnapshot {
        if !self.active {
            return ScpHudSnapshot::default();
        }
        let ([lx, ly, lz], yaw_deg) = listener.unwrap_or(([0.0; 3], 0.0));
        let (sin_y, cos_y) = f64::from(yaw_deg).to_radians().sin_cos();
        let acoustic_blips = self
            .acoustic_blips
            .iter()
            .filter_map(|(blip, at)| {
                let age = now.saturating_duration_since(*at);
                if age >= ACOUSTIC_BLIP_TTL {
                    return None;
                }
                let fade = 1.0 - (age.as_secs_f32() / ACOUSTIC_BLIP_TTL.as_secs_f32());
                let dx = blip.x - lx;
                let dy = blip.y - ly;
                let dz = blip.z - lz;
                let distance = (dx * dx + dy * dy + dz * dz).sqrt() as f32;
                let forward = dx * -sin_y + dz * cos_y;
                let right = dx * -cos_y + dz * -sin_y;
                let bearing_rad = right.atan2(forward) as f32;
                Some(ScpHudAcousticBlip {
                    bearing_rad,
                    distance,
                    intensity: (blip.intensity.max(0.0) * fade).clamp(0.0, 2.0),
                    kind: blip.kind,
                })
            })
            .collect();
        let role = self.role.map_or(RoleId::Spectator, |r| r.role_id);
        let faction = self.role.map_or(Faction::Spectator, |r| r.faction);
        let clearance_level = self
            .hud
            .map(|h| h.clearance_level)
            .or_else(|| self.role.map(|r| r.clearance_level))
            .unwrap_or(0);
        let max_hp = self
            .hud
            .map(|h| h.max_hp)
            .or_else(|| self.role.map(|r| r.max_hp))
            .unwrap_or(100.0);
        let hp = self.hud.map_or(max_hp, |h| h.hp);
        let stamina_max = self
            .hud
            .map(|h| h.stamina_max)
            .or_else(|| self.role.map(|r| r.stamina_max))
            .unwrap_or(100.0);
        let stamina = self.hud.map_or(stamina_max, |h| h.stamina);
        let blink_ms = self.hud.map_or(3800, |h| h.blink_ms);
        let blink_max_ms = self.hud.map_or(3800, |h| h.blink_max_ms);
        let zone = self.hud.map_or(ZoneId::LightContainment, |h| h.zone_id);
        let (round_phase, round_remaining_secs, round_warhead, survivors_by_faction) = self
            .round
            .map_or((RoundPhase::Lobby, 0, WarheadStatus::Idle, [0; 5]), |r| {
                (
                    r.phase,
                    r.remaining_secs,
                    r.warhead_state,
                    r.survivors_by_faction,
                )
            });
        let (warhead_state, warhead_remaining_secs) = match self.warhead {
            Some(w) => {
                let st = if w.detonated {
                    WarheadStatus::Detonated
                } else if w.detonating {
                    WarheadStatus::Detonating
                } else if w.armed {
                    WarheadStatus::Armed
                } else {
                    WarheadStatus::Idle
                };
                (st, w.remaining_secs)
            }
            None => (round_warhead, 0),
        };
        let decontamination_secs = self
            .zones
            .get(&(zone as u8))
            .map(|z| z.decontamination_secs)
            .filter(|&s| s > 0);
        let intercom_speaker = self
            .intercom
            .as_ref()
            .filter(|i| i.expires_at > now)
            .map(|i| {
                let rem = i.expires_at.saturating_duration_since(now).as_millis() as u16;
                (i.speaker_name.clone(), rem)
            });
        let alert_banner = self
            .alert
            .as_ref()
            .filter(|a| a.expires_at > now)
            .map(|a| (a.severity, a.title.clone(), a.subtitle.clone()));
        let screen_effect = self
            .screen_effect
            .as_ref()
            .filter(|e| e.expires_at > now)
            .map(|e| (e.kind, e.intensity));
        let (radio_enabled, radio_channel, radio_battery_pct, active_speakers) = match &self.radio {
            Some(r) => (
                r.enabled,
                r.channel,
                r.battery_pct,
                r.active_speakers.clone(),
            ),
            None => (false, RadioChannel::Short, 100, Vec::new()),
        };

        ScpHudSnapshot {
            active: true,
            show_round_panel: self.hud_visible,
            role,
            faction,
            clearance_level,
            hp,
            max_hp,
            stamina,
            stamina_max,
            blink_ms,
            blink_max_ms,
            zone,
            round_phase,
            round_remaining_secs,
            respawn_wave_secs: self.role.map_or(0, |r| r.respawn_wave_secs),
            warhead_state,
            warhead_remaining_secs,
            survivors_by_faction,
            decontamination_secs,
            radio_enabled,
            radio_channel,
            radio_battery_pct,
            radio_ptt_active: self.radio_ptt_active,
            active_speakers,
            intercom_speaker,
            prompt_code: self.hud.map_or(0, |h| h.prompt_code),
            prompt_arg: self.hud.map_or(0, |h| h.prompt_arg),
            alert_banner,
            screen_effect,
            acoustic_blips,
        }
    }
}

/// Inspect `hello` directly (used by unit tests).
pub fn test_compatibility_of(hello: &ServerHello) -> Result<ClientHello, ScpIncompatibleReason> {
    let client_version = crate::build_mismatch::this_build();
    if let Err(detail) =
        check_handshake_compatibility(hello, PROTOCOL_MAJOR, PROTOCOL_MINOR, ALL_FEATURES)
    {
        return Err(ScpIncompatibleReason {
            server_version: hello.server_version.clone(),
            client_version,
            detail,
        });
    }
    Ok(ClientHello {
        protocol_major: PROTOCOL_MAJOR,
        protocol_minor: PROTOCOL_MINOR,
        client_version,
        supported_features: ALL_FEATURES,
        asset_manifest_sha256: [0u8; 32],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::scp::{FEATURE_HUD, FEATURE_ROLES, ProtocolReject, ServerAccept};

    #[test]
    fn handshake_negotiates_compatible_and_rejects_incompatible_with_key() {
        let ok_hello = HandshakeMessage::ServerHello(ServerHello {
            protocol_major: 1,
            protocol_minor: 0,
            min_client_minor: 0,
            server_version: "0.1.0-scp.1".into(),
            required_features: FEATURE_ROLES | FEATURE_HUD,
            optional_features: 0,
            asset_manifest_sha256: [0; 32],
            enforce_scp_client: true,
            allow_play_handshake_fallback: false,
        });
        let reply = handle_clientbound_handshake(&ok_hello.encode(1).unwrap())
            .unwrap()
            .expect("must emit ClientHello");
        let (_, decoded_reply) = HandshakeMessage::decode(&reply).unwrap();
        assert!(matches!(decoded_reply, HandshakeMessage::ClientHello(_)));

        let bad_hello = HandshakeMessage::ServerHello(ServerHello {
            protocol_major: 2,
            protocol_minor: 0,
            min_client_minor: 0,
            server_version: "9.9.9".into(),
            required_features: FEATURE_ROLES,
            optional_features: 0,
            asset_manifest_sha256: [0; 32],
            enforce_scp_client: true,
            allow_play_handshake_fallback: false,
        });
        let err = handle_clientbound_handshake(&bad_hello.encode(2).unwrap()).unwrap_err();
        assert!(err.contains("9.9.9"));
        assert!(!crate::reconnect::allowed(
            &err,
            Some(INCOMPATIBLE_KEY),
            true
        ));

        let reject = HandshakeMessage::ProtocolReject(ProtocolReject {
            code: 403,
            reason: "Version mismatch".into(),
        });
        assert!(handle_clientbound_handshake(&reject.encode(3).unwrap()).is_err());
    }

    #[test]
    fn session_state_applies_all_channels_and_coalesces_reports() {
        let mut s = ScpSessionState::default();
        let now = Instant::now();

        let accept = HandshakeMessage::ServerAccept(ServerAccept {
            negotiated_features: ALL_FEATURES,
            session_id: 99,
            server_tick_rate: 20,
        });
        assert!(
            s.apply_payload_at(CHANNEL_HANDSHAKE, &accept.encode(1).unwrap(), now)
                .unwrap()
        );
        assert!(s.active);
        assert_eq!(s.handshake_phase, ScpHandshakePhase::Accepted);

        let role = RoleMessage::RoleAssign(RoleAssign {
            player_uuid: [7; 16],
            role_id: RoleId::Scientist,
            faction: Faction::Scientist,
            max_hp: 100.0,
            stamina_max: 100.0,
            clearance_level: 2,
            respawn_wave_secs: 60,
        });
        assert!(
            s.apply_payload_at(CHANNEL_ROLE, &role.encode(2).unwrap(), now)
                .unwrap()
        );

        let hud = HudMessage::HudState(HudState {
            hp: 92.0,
            max_hp: 100.0,
            stamina: 80.0,
            stamina_max: 100.0,
            blink_ms: 1500,
            blink_max_ms: 3800,
            clearance_level: 2,
            zone_id: ZoneId::LightContainment,
            prompt_code: 1,
            prompt_arg: 2,
        });
        assert!(
            s.apply_payload_at(CHANNEL_HUD, &hud.encode(3).unwrap(), now)
                .unwrap()
        );

        let snap = s.hud_snapshot(now);
        assert_eq!(snap.role, RoleId::Scientist);
        assert_eq!(snap.hp, 92.0);
        assert_eq!(snap.clearance_level, 2);

        // Coalesced BlinkReport <= 5 Hz:
        assert!(s.next_blink_report(now, false, 1500).is_some());
        assert!(
            s.next_blink_report(now + Duration::from_millis(50), false, 1450)
                .is_none()
        );
        assert!(
            s.next_blink_report(now + Duration::from_millis(210), false, 1290)
                .is_some()
        );

        // Coalesced LookAtReport <= 5 Hz:
        let target = [3u8; 16];
        assert!(s.next_look_at_report(now, target, 0.99).is_some());
        assert!(
            s.next_look_at_report(now + Duration::from_millis(120), target, 0.99)
                .is_none()
        );
        assert!(
            s.next_look_at_report(now + Duration::from_millis(205), target, 0.99)
                .is_some()
        );

        // Acoustic blips flow into HUD snapshot relative to listener pose and expire cleanly.
        let blip = EntityMessage::AcousticBlip(AcousticBlip {
            x: -10.0,
            y: 64.0,
            z: 0.0,
            intensity: 0.9,
            kind: 1,
        });
        assert!(
            s.apply_payload_at(CHANNEL_ENTITY, &blip.encode(4).unwrap(), now)
                .unwrap()
        );
        let snap = s.hud_snapshot_at(now + Duration::from_secs(1), Some(([0.0, 64.0, 0.0], 0.0)));
        assert_eq!(snap.acoustic_blips.len(), 1);
        assert!(snap.acoustic_blips[0].bearing_rad > 1.0);
        assert!((snap.acoustic_blips[0].distance - 10.0).abs() < 0.01);
        s.prune_expired(now + ACOUSTIC_BLIP_TTL + Duration::from_millis(1));
        assert!(s.acoustic_blips.is_empty());
    }
}
