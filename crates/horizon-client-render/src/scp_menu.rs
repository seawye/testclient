//! Industrial laboratory main-menu visual chrome for "SCP: Am I Alive?".
//!
//! Draws the cold obsidian/slate Foundation dossier header, classification tag,
//! corner technical brackets, and version/diagnostics badge over the title
//! backdrop without Mojang logo textures or "RUST EDITION" branding.

use crate::{
    hud::{HudAtlas, HudBatch, rgba},
    menu_style::{Fonts, MenuStyle, Motion, OverlayColours, SettingsColours, Sizes, Surfaces},
};

pub const VOID: u32 = 0x08_0A_0D;
pub const PANEL: u32 = 0x10_14_1A;
pub const RAISED: u32 = 0x17_1D_26;
pub const BORDER: u32 = 0x26_30_3D;
pub const INK: u32 = 0xE4_E9_F0;
pub const INK_MUTED: u32 = 0x8C_99_AA;
pub const ACCENT_AMBER: u32 = 0xD9_77_06;
pub const ACCENT_CRIMSON: u32 = 0xE0_4F_33;
pub const ACCENT_CYAN: u32 = 0x38_BD_F8;
pub const DANGER: u32 = 0xDC_26_26;
pub const SUCCESS: u32 = 0x22_C5_5E;

#[inline]
const fn hud_rgba(rgb: u32, alpha: u8) -> u32 {
    rgba(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
        alpha,
    )
}

/// Build an industrial SCP Foundation [`MenuStyle`] from optional bundled fonts.
pub const fn scp_menu_style(fonts: Option<Fonts>) -> MenuStyle {
    MenuStyle {
        settings: SettingsColours {
            page: PANEL,
            ink: INK,
            ink_soft: INK_MUTED,
            muted: INK_MUTED,
            outline: VOID,
            accent: ACCENT_CYAN,
            face: ACCENT_AMBER,
            face_hover: ACCENT_CRIMSON,
            success: SUCCESS,
            warn: ACCENT_AMBER,
            danger: DANGER,
        },
        overlay: OverlayColours {
            page: VOID,
            backdrop_muted: INK_MUTED,
            ink: INK,
            ink_soft: INK_MUTED,
            rule: BORDER,
            accent: ACCENT_CYAN,
            on_accent: VOID,
            lit: ACCENT_AMBER,
            lit_edge: ACCENT_CYAN,
        },
        sizes: Sizes {
            caption: 12.0,
            label: 13.0,
            ui: 14.0,
            body: 15.0,
            title: 28.0,
            display: 44.0,
            micro: 11.0,
            radius: 2.0,
            radius_plate: 4.0,
            control_large: 40.0,
        },
        fonts,
        surfaces: Surfaces::Flat,
        motion: Motion {
            ms: 200,
            curve: [0.23, 1.0, 0.32, 1.0],
        },
    }
}

/// Draw the industrial SCP Foundation main-menu backdrop veil, dossier header
/// ("SCP: AM I ALIVE?"), classification strip, and corner technical brackets.
pub fn draw_scp_title_header(atlas: &HudAtlas, batch: &mut HudBatch, w: f32, h: f32, alpha: f32) {
    let a_panel = (alpha.clamp(0.0, 1.0) * 218.0).round() as u8;
    let a_ink = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;

    // Cold obsidian atmosphere veil over panorama/scene
    batch.fill(atlas, 0.0, 0.0, w, h, hud_rgba(VOID, 155));

    let header_w = 276.0f32.min(w - 24.0);
    let header_h = 48.0;
    let x = ((w - header_w) / 2.0).floor();
    let y = 20.0;

    // Dossier header plate + 1px steel frame
    batch.fill(atlas, x, y, header_w, header_h, hud_rgba(PANEL, a_panel));
    batch.fill(atlas, x, y, header_w, 1.0, hud_rgba(BORDER, a_ink));
    batch.fill(
        atlas,
        x,
        y + header_h - 1.0,
        header_w,
        1.0,
        hud_rgba(BORDER, a_ink),
    );
    batch.fill(atlas, x, y, 1.0, header_h, hud_rgba(BORDER, a_ink));
    batch.fill(
        atlas,
        x + header_w - 1.0,
        y,
        1.0,
        header_h,
        hud_rgba(BORDER, a_ink),
    );

    // Left hazard amber bar + corner technical brackets
    batch.fill(atlas, x, y, 3.0, header_h, hud_rgba(ACCENT_AMBER, a_ink));
    batch.fill(atlas, x, y, 10.0, 2.0, hud_rgba(ACCENT_CYAN, a_ink));
    batch.fill(
        atlas,
        x + header_w - 10.0,
        y,
        10.0,
        2.0,
        hud_rgba(ACCENT_CYAN, a_ink),
    );
    batch.fill(
        atlas,
        x + header_w - 10.0,
        y + header_h - 2.0,
        10.0,
        2.0,
        hud_rgba(ACCENT_CYAN, a_ink),
    );

    let title = "SCP: AM I ALIVE?";
    let tw = HudBatch::text_width(atlas, title);
    batch.text(
        atlas,
        title,
        x + ((header_w - tw) / 2.0).floor(),
        y + 11.0,
        hud_rgba(INK, a_ink),
        true,
    );

    let sub = "SITE-19 CONTAINMENT INTERFACE // CLEARANCE TERMINAL";
    let sw = HudBatch::text_width(atlas, sub);
    batch.text(
        atlas,
        sub,
        x + ((header_w - sw) / 2.0).floor(),
        y + 29.0,
        hud_rgba(INK_MUTED, a_ink),
        false,
    );
}
