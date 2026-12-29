//! Minimal tactical SCP Foundation HUD overlay (`GuiDraw` layout).
//!
//! Renders unobtrusive industrial-laboratory telemetry driven by the server's
//! `scp:hud/v1`, `scp:role/v1`, `scp:facility/v1`, and `scp:comms/v1` state:
//! - Bottom-left: Role & Clearance badge, Health, Stamina, Blink meter.
//! - Top-center / Top-right: Facility Zone, Round/Warhead/Intercom timer,
//!   Respawn wave status (toggleable).
//! - Bottom-right: Radio channel, battery %, PTT indicator, active speakers.
//! - Center: Keycard clearance prompts, breach alerts, and 096/106/173
//!   warning vignettes / screen effects.

use crate::{
    hud::{HudAtlas, HudBatch, HudGlyphScratch},
    hud_layout::{GuiDraw, fill, paint_with_scratch},
    text::Text,
};
use horizon_protocol::scp::{
    Faction, RadioChannel, RoleId, RoundPhase, ScreenEffectKind, WarheadStatus, ZoneId,
};

// Industrial cold SCP Foundation RGB palette (aligned with `horizon_theme::scp`).
const VOID: u32 = 0x08_0A_0D;
const PANEL: u32 = 0x10_14_1A;
const RAISED: u32 = 0x17_1D_26;
const BORDER: u32 = 0x26_30_3D;
const INK: u32 = 0xE4_E9_F0;
const INK_MUTED: u32 = 0x8C_99_AA;
const ACCENT_AMBER: u32 = 0xD9_77_06;
const ACCENT_CRIMSON: u32 = 0xE0_4F_33;
const ACCENT_CYAN: u32 = 0x38_BD_F8;
const DANGER: u32 = 0xDC_26_26;
const DANGER_TEXT: u32 = 0xF8_71_71;
const SUCCESS: u32 = 0x22_C5_5E;

#[inline]
const fn argb(alpha: u8, rgb: u32) -> u32 {
    ((alpha as u32) << 24) | (rgb & 0x00FF_FFFF)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScpHudAcousticBlip {
    /// Horizontal bearing relative to player's look direction in radians
    /// (`0.0` = straight ahead, positive = right, negative = left).
    pub bearing_rad: f32,
    /// Distance from listener in blocks/meters.
    pub distance: f32,
    /// Faded signal intensity (`0.0..=2.0`).
    pub intensity: f32,
    /// Acoustic source kind from `AcousticBlip::kind`.
    pub kind: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScpHudSnapshot {
    pub active: bool,
    pub show_round_panel: bool,
    // Role & vitals
    pub role: RoleId,
    pub faction: Faction,
    pub clearance_level: u8,
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub stamina_max: f32,
    pub blink_ms: u16,
    pub blink_max_ms: u16,
    // Facility & round
    pub zone: ZoneId,
    pub round_phase: RoundPhase,
    pub round_remaining_secs: u32,
    pub respawn_wave_secs: u16,
    pub warhead_state: WarheadStatus,
    pub warhead_remaining_secs: u16,
    pub survivors_by_faction: [u16; 5],
    pub decontamination_secs: Option<u16>,
    // Comms
    pub radio_enabled: bool,
    pub radio_channel: RadioChannel,
    pub radio_battery_pct: u8,
    pub radio_ptt_active: bool,
    pub active_speakers: Vec<String>,
    pub intercom_speaker: Option<(String, u16)>,
    // Prompts, alerts, effects, SCP-939 acoustic telemetry
    pub prompt_code: u8,
    pub prompt_arg: u8,
    pub alert_banner: Option<(u8, String, String)>,
    pub screen_effect: Option<(ScreenEffectKind, f32)>,
    pub acoustic_blips: Vec<ScpHudAcousticBlip>,
}

impl Default for ScpHudSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            show_round_panel: true,
            role: RoleId::Spectator,
            faction: Faction::Spectator,
            clearance_level: 0,
            hp: 100.0,
            max_hp: 100.0,
            stamina: 100.0,
            stamina_max: 100.0,
            blink_ms: 3800,
            blink_max_ms: 3800,
            zone: ZoneId::LightContainment,
            round_phase: RoundPhase::Lobby,
            round_remaining_secs: 0,
            respawn_wave_secs: 0,
            warhead_state: WarheadStatus::Idle,
            warhead_remaining_secs: 0,
            survivors_by_faction: [0; 5],
            decontamination_secs: None,
            radio_enabled: false,
            radio_channel: RadioChannel::Short,
            radio_battery_pct: 100,
            radio_ptt_active: false,
            active_speakers: Vec::new(),
            intercom_speaker: None,
            prompt_code: 0,
            prompt_arg: 0,
            alert_banner: None,
            screen_effect: None,
            acoustic_blips: Vec::new(),
        }
    }
}

fn label_text(out: &mut Vec<GuiDraw>, text: impl Into<String>, x: i32, y: i32, color: u32) {
    out.push(GuiDraw::Text {
        text: Text::literal(text),
        x,
        y,
        color,
        shadow: false,
    });
}

fn panel_frame(out: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, accent: u32) {
    out.push(fill(x, y, x + w, y + h, argb(214, PANEL)));
    // 1px industrial border
    out.push(fill(x, y, x + w, y + 1, argb(235, BORDER)));
    out.push(fill(x, y + h - 1, x + w, y + h, argb(235, BORDER)));
    out.push(fill(x, y, x + 1, y + h, argb(235, BORDER)));
    out.push(fill(x + w - 1, y, x + w, y + h, argb(235, BORDER)));
    // Crisp left tactical stripe
    out.push(fill(x, y, x + 2, y + h, argb(255, accent)));
}

fn bar(out: &mut Vec<GuiDraw>, x: i32, y: i32, w: i32, h: i32, fraction: f32, fill_rgb: u32) {
    let f = fraction.clamp(0.0, 1.0);
    out.push(fill(x, y, x + w, y + h, argb(220, VOID)));
    out.push(fill(x, y, x + w, y + 1, argb(180, BORDER)));
    let filled = ((w as f32) * f).round() as i32;
    if filled > 0 {
        out.push(fill(x, y, x + filled, y + h, argb(245, fill_rgb)));
    }
}

fn format_mm_ss(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn faction_accent(faction: Faction) -> u32 {
    match faction {
        Faction::Spectator => INK_MUTED,
        Faction::ClassD => ACCENT_AMBER,
        Faction::Scientist => INK,
        Faction::Mtf => ACCENT_CYAN,
        Faction::Chaos => SUCCESS,
        Faction::Scp => ACCENT_CRIMSON,
    }
}

fn prompt_label(code: u8, arg: u8) -> Option<String> {
    match code {
        0 => None,
        1 => Some(format!("[E] KEYCARD REQUIRED · CLEARANCE LVL {arg}")),
        2 => Some(format!("[E] ACCESS DENIED · REQUIRES LVL {arg}")),
        3 => Some("[E] ACCESS GRANTED".into()),
        4 => Some("[E] DOOR LOCKED".into()),
        5 => Some("[E] CALL ELEVATOR".into()),
        6 => Some("[E] INTERCOM TERMINAL".into()),
        7 => Some("[E] ALPHA WARHEAD PANEL".into()),
        _ => Some("[E] INTERACT".into()),
    }
}

/// Lay out the full tactical SCP HUD into `GuiDraw` commands.
pub fn layout_scp_hud(w: i32, h: i32, s: &ScpHudSnapshot) -> Vec<GuiDraw> {
    let mut out = Vec::with_capacity(48);
    if !s.active || w < 160 || h < 120 {
        return out;
    }

    // 1. Fullscreen warning vignette / screen effects (drawn underneath HUD widgets)
    if let Some((kind, intensity)) = s.screen_effect {
        let strength = intensity.clamp(0.0, 1.0);
        if strength > 0.01 {
            match kind {
                ScreenEffectKind::None => {}
                ScreenEffectKind::Blink => {
                    let a = (strength * 245.0).round() as u8;
                    out.push(fill(0, 0, w, h, argb(a, VOID)));
                }
                ScreenEffectKind::Scp096Panic
                | ScreenEffectKind::Scp173SnapWarning
                | ScreenEffectKind::Scp106Corrosion => {
                    let rgb = match kind {
                        ScreenEffectKind::Scp096Panic => DANGER,
                        ScreenEffectKind::Scp173SnapWarning => ACCENT_CRIMSON,
                        _ => 0x1A_14_10,
                    };
                    let edge_a = (strength * 150.0).round() as u8;
                    let border_t = (w.min(h) / 10).max(10);
                    out.push(GuiDraw::FillGradient {
                        x0: 0,
                        y0: 0,
                        x1: w,
                        y1: border_t,
                        top: argb(edge_a, rgb),
                        bottom: argb(0, rgb),
                    });
                    out.push(GuiDraw::FillGradient {
                        x0: 0,
                        y0: h - border_t,
                        x1: w,
                        y1: h,
                        top: argb(0, rgb),
                        bottom: argb(edge_a, rgb),
                    });
                }
                ScreenEffectKind::WarheadFlash | ScreenEffectKind::FlashlightGlare => {
                    let a = (strength * 180.0).round() as u8;
                    out.push(fill(0, 0, w, h, argb(a, INK)));
                }
                ScreenEffectKind::AdrenalineRush => {
                    let a = (strength * 72.0).round() as u8;
                    out.push(fill(0, 0, w, 6, argb(a, ACCENT_CYAN)));
                    out.push(fill(0, h - 6, w, h, argb(a, ACCENT_CYAN)));
                }
            }
        }
    }

    // 2. Bottom-left: Role & Clearance badge, Health, Stamina, Blink meter
    let role_accent = faction_accent(s.faction);
    let bl_w = 156;
    let bl_h = 62;
    let bl_x = 10;
    let bl_y = h - bl_h - 10;
    panel_frame(&mut out, bl_x, bl_y, bl_w, bl_h, role_accent);

    let role_line = format!("{}  CLR-{}", s.role.label(), s.clearance_level);
    label_text(&mut out, role_line, bl_x + 7, bl_y + 5, argb(255, INK));

    let hp_frac = if s.max_hp > 0.0 {
        (s.hp / s.max_hp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let hp_rgb = if hp_frac <= 0.3 { DANGER } else { SUCCESS };
    label_text(
        &mut out,
        format!("HP {:>3.0}", s.hp.max(0.0)),
        bl_x + 7,
        bl_y + 18,
        argb(
            255,
            if hp_frac <= 0.3 {
                DANGER_TEXT
            } else {
                INK_MUTED
            },
        ),
    );
    bar(
        &mut out,
        bl_x + 48,
        bl_y + 20,
        bl_w - 56,
        5,
        hp_frac,
        hp_rgb,
    );

    let stm_frac = if s.stamina_max > 0.0 {
        (s.stamina / s.stamina_max).clamp(0.0, 1.0)
    } else {
        0.0
    };
    label_text(
        &mut out,
        format!("ST {:>3.0}%", stm_frac * 100.0),
        bl_x + 7,
        bl_y + 32,
        argb(255, INK_MUTED),
    );
    bar(
        &mut out,
        bl_x + 48,
        bl_y + 34,
        bl_w - 56,
        4,
        stm_frac,
        ACCENT_CYAN,
    );

    let blink_frac = if s.blink_max_ms > 0 {
        (f32::from(s.blink_ms) / f32::from(s.blink_max_ms)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let blink_rgb = if blink_frac <= 0.2 {
        ACCENT_CRIMSON
    } else {
        ACCENT_AMBER
    };
    label_text(
        &mut out,
        format!("BL {:.1}s", f32::from(s.blink_ms) / 1000.0),
        bl_x + 7,
        bl_y + 45,
        argb(255, INK_MUTED),
    );
    bar(
        &mut out,
        bl_x + 48,
        bl_y + 47,
        bl_w - 56,
        4,
        blink_frac,
        blink_rgb,
    );

    // 3. Top-center: Compact Facility Zone + Warhead / Intercom status bar
    let zone_label = s.zone.label();
    let top_status = match s.warhead_state {
        WarheadStatus::Detonating => format!(
            "{}  |  ALPHA WARHEAD: {}s",
            zone_label, s.warhead_remaining_secs
        ),
        WarheadStatus::Armed => format!("{zone_label}  |  WARHEAD ARMED"),
        WarheadStatus::Detonated => format!("{zone_label}  |  SITE DETONATED"),
        WarheadStatus::Idle => {
            if let Some((speaker, rem_ms)) = &s.intercom_speaker {
                format!(
                    "{zone_label}  |  INTERCOM: {speaker} ({:.1}s)",
                    f32::from(*rem_ms) / 1000.0
                )
            } else if let Some(decontam) = s.decontamination_secs.filter(|&d| d > 0) {
                format!(
                    "{zone_label}  |  LCZ DECONTAM {}",
                    format_mm_ss(u32::from(decontam))
                )
            } else {
                zone_label.to_owned()
            }
        }
    };
    let tc_w = (top_status.len() as i32 * 6 + 20).clamp(132, w - 20);
    let tc_x = (w - tc_w) / 2;
    let tc_accent = match s.warhead_state {
        WarheadStatus::Detonating | WarheadStatus::Detonated => DANGER,
        WarheadStatus::Armed => ACCENT_AMBER,
        WarheadStatus::Idle => BORDER,
    };
    panel_frame(&mut out, tc_x, 8, tc_w, 18, tc_accent);
    label_text(
        &mut out,
        top_status,
        tc_x + 10,
        13,
        argb(
            255,
            if matches!(s.warhead_state, WarheadStatus::Detonating) {
                DANGER_TEXT
            } else {
                INK
            },
        ),
    );

    // 4. Top-right: Toggleable Round Timer & Respawn Wave / Survivor Telemetry
    if s.show_round_panel {
        let tr_w = 148;
        let tr_h = 42;
        let tr_x = w - tr_w - 10;
        let tr_y = 8;
        let phase_str = match s.round_phase {
            RoundPhase::Lobby => "STANDBY",
            RoundPhase::ActiveRound => "BREACH",
            RoundPhase::RoundEnding => "DEBRIEF",
        };
        panel_frame(&mut out, tr_x, tr_y, tr_w, tr_h, ACCENT_CYAN);
        label_text(
            &mut out,
            format!("{phase_str}  {}", format_mm_ss(s.round_remaining_secs)),
            tr_x + 7,
            tr_y + 5,
            argb(255, INK),
        );
        label_text(
            &mut out,
            format!("WAVE {}", format_mm_ss(u32::from(s.respawn_wave_secs))),
            tr_x + 7,
            tr_y + 17,
            argb(255, ACCENT_CYAN),
        );
        let [cd, sci, mtf, ci, scp] = s.survivors_by_faction;
        label_text(
            &mut out,
            format!("D:{cd} S:{sci} M:{mtf} C:{ci} SCP:{scp}"),
            tr_x + 7,
            tr_y + 29,
            argb(255, INK_MUTED),
        );
    }

    // 5. Bottom-right: Radio channel, battery %, PTT indicator, active speakers
    if s.radio_enabled || !s.active_speakers.is_empty() {
        let speakers_shown = s.active_speakers.len().min(3);
        let br_w = 142;
        let br_h = 28 + (speakers_shown as i32) * 11;
        let br_x = w - br_w - 10;
        let br_y = h - br_h - 10;
        let radio_accent = if s.radio_ptt_active {
            SUCCESS
        } else if s.radio_enabled {
            ACCENT_CYAN
        } else {
            BORDER
        };
        panel_frame(&mut out, br_x, br_y, br_w, br_h, radio_accent);
        let ptt = if s.radio_ptt_active { "TX" } else { "RX" };
        label_text(
            &mut out,
            format!(
                "RADIO {}  {}  {}%",
                s.radio_channel.label(),
                ptt,
                s.radio_battery_pct.min(100)
            ),
            br_x + 7,
            br_y + 5,
            argb(255, INK),
        );
        bar(
            &mut out,
            br_x + 7,
            br_y + 17,
            br_w - 14,
            4,
            f32::from(s.radio_battery_pct.min(100)) / 100.0,
            if s.radio_battery_pct <= 15 {
                ACCENT_CRIMSON
            } else {
                ACCENT_CYAN
            },
        );
        for (idx, speaker) in s.active_speakers.iter().take(3).enumerate() {
            label_text(
                &mut out,
                format!("> {speaker}"),
                br_x + 7,
                br_y + 25 + (idx as i32) * 11,
                argb(255, SUCCESS),
            );
        }
    }

    // 6. Center contextual prompts & alert banners
    if let Some((severity, title, subtitle)) = &s.alert_banner {
        let banner_accent = match severity {
            2.. => DANGER,
            1 => ACCENT_AMBER,
            _ => ACCENT_CYAN,
        };
        let bw = (title.len().max(subtitle.len()) as i32 * 6 + 28).clamp(180, w - 32);
        let bx = (w - bw) / 2;
        let by = 34;
        panel_frame(&mut out, bx, by, bw, 30, banner_accent);
        label_text(&mut out, title.as_str(), bx + 10, by + 5, argb(255, INK));
        if !subtitle.is_empty() {
            label_text(
                &mut out,
                subtitle.as_str(),
                bx + 10,
                by + 17,
                argb(255, INK_MUTED),
            );
        }
    }

    if let Some(prompt) = prompt_label(s.prompt_code, s.prompt_arg) {
        let pw = (prompt.len() as i32 * 6 + 18).clamp(120, w - 40);
        let px = (w - pw) / 2;
        let py = h / 2 + 18;
        let accent = if s.prompt_code == 2 || s.prompt_code == 4 {
            ACCENT_CRIMSON
        } else if s.prompt_code == 3 {
            SUCCESS
        } else {
            ACCENT_AMBER
        };
        out.push(fill(px, py, px + pw, py + 16, argb(215, RAISED)));
        out.push(fill(px, py, px + pw, py + 1, argb(240, accent)));
        label_text(&mut out, prompt, px + 9, py + 4, argb(255, INK));
    }

    // 7. SCP-939 / acoustic telemetry compass strip and directional reticle pips
    if !s.acoustic_blips.is_empty() {
        let strip_w = 152;
        let strip_h = 15;
        let strip_x = (w - strip_w) / 2;
        let strip_y = if s.alert_banner.is_some() { 68 } else { 30 };
        panel_frame(&mut out, strip_x, strip_y, strip_w, strip_h, ACCENT_CRIMSON);
        label_text(
            &mut out,
            "ACOUSTIC",
            strip_x + 6,
            strip_y + 4,
            argb(220, INK_MUTED),
        );
        let track_x0 = strip_x + 58;
        let track_w = strip_w - 64;
        let track_mid = track_x0 + track_w / 2;
        out.push(fill(
            track_x0,
            strip_y + 7,
            track_x0 + track_w,
            strip_y + 8,
            argb(180, BORDER),
        ));
        out.push(fill(
            track_mid,
            strip_y + 4,
            track_mid + 1,
            strip_y + 11,
            argb(210, INK_MUTED),
        ));

        let cx = (w / 2) as f32;
        let cy = (h / 2) as f32;
        let ring_r = 30.0f32;
        for blip in &s.acoustic_blips {
            let strength = blip.intensity.clamp(0.15, 1.0);
            let alpha = (strength * 240.0).round() as u8;
            let rgb = match blip.kind {
                1 => DANGER,
                2 => ACCENT_AMBER,
                _ => ACCENT_CRIMSON,
            };
            let norm = (blip.bearing_rad / std::f32::consts::PI).clamp(-1.0, 1.0);
            let px = (track_mid as f32 + norm * ((track_w as f32) * 0.5 - 2.0)).round() as i32;
            let pip_h = (3.0 + strength * 5.0).round() as i32;
            let py = strip_y + 8 - pip_h / 2;
            out.push(fill(px - 1, py, px + 2, py + pip_h, argb(alpha, rgb)));

            let rx = (cx + blip.bearing_rad.sin() * ring_r).round() as i32;
            let ry = (cy - blip.bearing_rad.cos() * ring_r).round() as i32;
            out.push(fill(rx - 2, ry - 2, rx + 2, ry + 2, argb(alpha, rgb)));
        }
    }

    out
}

/// Paint the SCP HUD directly into `HudBatch`.
pub fn draw_scp_hud(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    w: i32,
    h: i32,
    snapshot: &ScpHudSnapshot,
    scratch: &mut HudGlyphScratch,
) {
    let draws = layout_scp_hud(w, h, snapshot);
    if !draws.is_empty() {
        paint_with_scratch(batch, atlas, &draws, scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_scp_hud_draws_nothing() {
        let s = ScpHudSnapshot::default();
        assert!(layout_scp_hud(427, 240, &s).is_empty());
    }

    #[test]
    fn active_scp_hud_lays_out_all_four_regions_and_toggles_round_panel() {
        let mut s = ScpHudSnapshot {
            active: true,
            show_round_panel: true,
            role: RoleId::MtfCaptain,
            faction: Faction::Mtf,
            clearance_level: 3,
            hp: 80.0,
            max_hp: 100.0,
            stamina: 65.0,
            stamina_max: 100.0,
            blink_ms: 2100,
            blink_max_ms: 3800,
            zone: ZoneId::HeavyContainment,
            round_phase: RoundPhase::ActiveRound,
            round_remaining_secs: 642,
            respawn_wave_secs: 95,
            warhead_state: WarheadStatus::Armed,
            warhead_remaining_secs: 90,
            survivors_by_faction: [3, 1, 5, 0, 2],
            decontamination_secs: None,
            radio_enabled: true,
            radio_channel: RadioChannel::Long,
            radio_battery_pct: 84,
            radio_ptt_active: true,
            active_speakers: vec!["NTF-02".into()],
            intercom_speaker: None,
            prompt_code: 1,
            prompt_arg: 3,
            alert_banner: Some((2, "BREACH".into(), "SCP-096".into())),
            screen_effect: Some((ScreenEffectKind::Scp096Panic, 0.7)),
            acoustic_blips: Vec::new(),
        };

        let full = layout_scp_hud(480, 270, &s);
        assert!(full.iter().any(
            |d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("MTF CAPTAIN"))
        ));
        assert!(full.iter().any(
            |d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("WARHEAD ARMED"))
        ));
        assert!(
            full.iter().any(
                |d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("RADIO LR"))
            )
        );
        assert!(full.iter().any(
            |d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("KEYCARD REQUIRED"))
        ));
        assert!(
            full.iter()
                .any(|d| matches!(d, GuiDraw::FillGradient { .. }))
        );

        s.show_round_panel = false;
        let compact = layout_scp_hud(480, 270, &s);
        assert!(
            !compact
                .iter()
                .any(|d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("WAVE")))
        );
    }

    #[test]
    fn acoustic_blips_render_compass_and_reticle_pips() {
        let s = ScpHudSnapshot {
            active: true,
            acoustic_blips: vec![ScpHudAcousticBlip {
                bearing_rad: 0.4,
                distance: 12.0,
                intensity: 0.85,
                kind: 1,
            }],
            ..ScpHudSnapshot::default()
        };
        let draws = layout_scp_hud(480, 270, &s);
        assert!(
            draws.iter().any(
                |d| matches!(d, GuiDraw::Text { text, .. } if text.plain().contains("ACOUSTIC"))
            )
        );
    }
}
