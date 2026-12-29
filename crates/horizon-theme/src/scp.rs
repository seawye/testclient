//! Industrial dark cold SCP Foundation design tokens for "SCP: Am I Alive?".
//!
//! All colours are `0xRRGGBB`. Surface and accent constants match the shared
//! palette across the game HUD, in-game menus, and launcher (`--scp-*` in
//! `tokens.css`), with WCAG AA (`>= 4.5:1`) contrast verified for every text
//! and button-label pair.

use std::fmt::Write as _;

/// Cold Obsidian — primary window / void background.
pub const VOID: u32 = 0x080A0D;
/// Containment Slate — primary panel and overlay surface.
pub const PANEL: u32 = 0x10141A;
/// Steel Plate — raised cards, hover rows, and interactive controls.
pub const RAISED: u32 = 0x171D26;
/// Industrial Divider — crisp 1px/2px technical borders and corner brackets.
pub const BORDER: u32 = 0x26303D;

/// Lab White — primary high-contrast telemetry ink.
pub const INK: u32 = 0xE4E9F0;
/// Telemetry Grey — secondary labels, metadata, and muted copy.
pub const INK_MUTED: u32 = 0x8C99AA;

/// Containment Hazard Amber — primary warning & action highlight.
pub const ACCENT_AMBER: u32 = 0xD97706;
/// Crimson Alert — high-priority containment breach accent.
pub const ACCENT_CRIMSON: u32 = 0xE04F33;
/// Clearance Cyan — MTF / tactical terminal telemetry accent.
pub const ACCENT_CYAN: u32 = 0x38BDF8;
/// Breach Danger — critical alert fill & status indicator.
pub const DANGER: u32 = 0xDC2626;
/// Contained Success — nominal / cleared indicator.
pub const SUCCESS: u32 = 0x22C55E;

/// Dark ink used on bright amber/cyan/success action fills.
pub const ON_ACCENT: u32 = VOID;
/// Lightened danger foreground guaranteed >= 4.5:1 on `VOID`, `PANEL`, and `RAISED`.
pub const DANGER_TEXT: u32 = 0xF87171;
/// Lightened crimson foreground guaranteed >= 4.5:1 on `VOID`, `PANEL`, and `RAISED`.
pub const CRIMSON_TEXT: u32 = 0xFB7A5E;

/// Structured SCP Foundation palette for programmatic consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScpPalette {
    pub void: u32,
    pub panel: u32,
    pub raised: u32,
    pub border: u32,
    pub ink: u32,
    pub ink_muted: u32,
    pub accent_amber: u32,
    pub accent_crimson: u32,
    pub accent_cyan: u32,
    pub danger: u32,
    pub danger_text: u32,
    pub crimson_text: u32,
    pub success: u32,
    pub on_accent: u32,
}

pub const PALETTE: ScpPalette = ScpPalette {
    void: VOID,
    panel: PANEL,
    raised: RAISED,
    border: BORDER,
    ink: INK,
    ink_muted: INK_MUTED,
    accent_amber: ACCENT_AMBER,
    accent_crimson: ACCENT_CRIMSON,
    accent_cyan: ACCENT_CYAN,
    danger: DANGER,
    danger_text: DANGER_TEXT,
    crimson_text: CRIMSON_TEXT,
    success: SUCCESS,
    on_accent: ON_ACCENT,
};

impl ScpPalette {
    pub const fn named(&self) -> [(&'static str, u32); 14] {
        [
            ("scp-void", self.void),
            ("scp-panel", self.panel),
            ("scp-raised", self.raised),
            ("scp-border", self.border),
            ("scp-ink", self.ink),
            ("scp-ink-muted", self.ink_muted),
            ("scp-accent-amber", self.accent_amber),
            ("scp-accent-crimson", self.accent_crimson),
            ("scp-accent-cyan", self.accent_cyan),
            ("scp-danger", self.danger),
            ("scp-danger-text", self.danger_text),
            ("scp-crimson-text", self.crimson_text),
            ("scp-success", self.success),
            ("scp-on-accent", self.on_accent),
        ]
    }

    pub fn css(&self) -> String {
        let mut out = String::new();
        for (name, c) in self.named() {
            let _ = writeln!(out, "  --{name}: #{c:06x};");
        }
        out
    }
}

pub fn css() -> String {
    PALETTE.css()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast;

    #[test]
    fn scp_text_meets_wcag_aa_across_all_surfaces() {
        let surfaces = [
            ("void", PALETTE.void),
            ("panel", PALETTE.panel),
            ("raised", PALETTE.raised),
        ];
        let foregrounds = [
            ("ink", PALETTE.ink),
            ("ink_muted", PALETTE.ink_muted),
            ("accent_amber", PALETTE.accent_amber),
            ("accent_cyan", PALETTE.accent_cyan),
            ("crimson_text", PALETTE.crimson_text),
            ("danger_text", PALETTE.danger_text),
            ("success", PALETTE.success),
        ];
        for (sn, bg) in surfaces {
            for (fnm, fg) in foregrounds {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "SCP {fnm} (#{fg:06x}) on {sn} (#{bg:06x}) contrast {ratio:.2} < 4.5"
                );
            }
        }
        for (an, fill) in [
            ("accent_amber", PALETTE.accent_amber),
            ("accent_cyan", PALETTE.accent_cyan),
            ("success", PALETTE.success),
        ] {
            let ratio = contrast(PALETTE.on_accent, fill);
            assert!(
                ratio >= 4.5,
                "SCP on_accent (#{:06x}) on {an} (#{fill:06x}) contrast {ratio:.2} < 4.5",
                PALETTE.on_accent
            );
        }
    }

    #[test]
    fn scp_palette_constants_match_spec() {
        assert_eq!(VOID, 0x080A0D);
        assert_eq!(PANEL, 0x10141A);
        assert_eq!(RAISED, 0x171D26);
        assert_eq!(BORDER, 0x26303D);
        assert_eq!(INK, 0xE4E9F0);
        assert_eq!(INK_MUTED, 0x8C99AA);
        assert_eq!(ACCENT_AMBER, 0xD97706);
        assert_eq!(ACCENT_CRIMSON, 0xE04F33);
        assert_eq!(ACCENT_CYAN, 0x38BDF8);
        assert_eq!(DANGER, 0xDC2626);
        assert_eq!(SUCCESS, 0x22C55E);
    }
}
