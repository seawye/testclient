//! Every built-in address of an outside service vanilla doesn't contact, in one place
//! (docs/layers.md#built-in-addresses). `tools/check_addresses.py` keeps new ones from going
//! anywhere else.
//!
//! This is a Horizon-layer crate: the engine and the platform never depend on it. Platform code
//! that talks to a service gets the address passed in from a Horizon crate.

/// The SCP: Am I Alive? Foundation server address, offered once at the top of the server list by
/// the game and the launcher (`launcher/links.json` may name another).
pub const OFFICIAL_SERVER: &str = "127.0.0.1:25565";

/// The official server's earlier addresses: the game and the launcher move a server list's
/// entries for them to [`OFFICIAL_SERVER`], once. A move appends the old address here (and to
/// `official_server_previous` in `launcher/links.json`).
pub const OFFICIAL_SERVER_PREVIOUS: &[&str] = &["play.playhorizon.dev", "horizon.bunchy7s.dev"];

/// Legacy partner server entry removed from migrated lists.
pub const WITHDRAWN_PARTNER_SERVER: &str = "afri-network.co.za";

/// [`OFFICIAL_SERVER`] with its default port, for status checks without SRV lookup.
pub const OFFICIAL_SERVER_STATUS: &str = "127.0.0.1:25565";

/// SCP: Am I Alive? repository home, where the launcher is published.
pub const WEBSITE: &str = "https://github.com/seawye/testclient";

/// The launcher's release download page, named when the game refuses an unregistered folder.
pub const LAUNCHER_DOWNLOAD: &str = "https://github.com/seawye/testclient/releases/latest";

/// Minecraft's product links, offered by the official build's Mods screen.
pub const MINECRAFT_WEBSITE: &str = "https://minecraft.net";
pub const MINECRAFT_ISSUES: &str = "https://bugs.mojang.com";

/// Microsoft's family settings page, linked when Xbox Live refuses a sign-in as a child account.
pub const MICROSOFT_FAMILY: &str = "https://account.microsoft.com/family";

/// The GitHub repository whose main branch is trusted for prebuilt native-mod base commits.
pub const HORIZON_GITHUB_REPO: &str = "seawye/testclient";

/// Project license and issue tracker.
pub const LICENSE: &str = "https://github.com/seawye/testclient/blob/main/LICENSE";
pub const ISSUES: &str = "https://github.com/seawye/testclient/issues";
/// The launcher's README, linked from its settings.
pub const LAUNCHER_README: &str =
    "https://github.com/seawye/testclient/blob/main/launcher/README.md";

/// Historical pre-GitHub host prefix kept so legacy signed list entries migrate cleanly to
/// [`GITHUB_REPO_PREFIX`].
pub const GITLAB_REPO_PREFIX: &str = "https://gitlab.com/horizon-rust/horizon/-/";

/// This repository on GitHub, with scheme and trailing slash: where
/// [`GITLAB_REPO_PREFIX`] links move to.
pub const GITHUB_REPO_PREFIX: &str = "https://github.com/seawye/testclient/";

/// Modpack file hosts, including GitHub's release redirects and the loader's Maven repository.
/// The launcher and porting CLI pass this policy to the platform's checked downloader.
pub const MODPACK_DOWNLOAD_HOSTS: &[&str] = &[
    "cdn.modrinth.com",
    "github.com",
    "raw.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "gitlab.com",
    "maven.neoforged.net",
];

/// The cosmetics service: cosmetics, emotes, "Show me as a Horizon player"
/// (`HORIZON_COSMETICS_API` overrides it).
pub const COSMETICS_API: &str = "https://cosmetics2.playhorizon.dev";

/// The telemetry ingest server (`crates/horizon-telemetry-server`): opt-in telemetry, the
/// "I'm playing" ping, benchmark uploads (`HORIZON_TELEMETRY_URL` overrides it).
pub const TELEMETRY: &str = "https://telemetry.playhorizon.dev";

/// The performance viewer page a saved capture opens in (`HORIZON_PERF_VIEWER` overrides it).
pub const PERF_VIEWER: &str = "https://playhorizon.dev/perf";

/// The capture upload API behind Share (`HORIZON_PERF_CAPTURES` overrides it).
pub const PERF_CAPTURES: &str = "https://playhorizon.dev/api/perf/captures";

/// Public STUN servers for Play with Friends' NAT discovery: two independent operators, so one
/// outage doesn't break discovery (`HORIZON_STUN_SERVERS` overrides them).
pub const STUN_SERVERS: &[&str] = &["stun.cloudflare.com:3478", "stun.l.google.com:19302"];

/// Play with Friends' troubleshooting page, shown to hosts nobody can reach.
pub const FRIENDS_HELP: &str =
    "https://github.com/seawye/testclient/blob/main/docs/play-with-friends.md#troubleshooting";

/// Community invite used by launcher defaults (unset when none is configured).
pub const COMMUNITY_DISCORD: &str = "";

/// Legacy partner referral constant (unused in SCP: Am I Alive? Launcher).
pub const HOSTING_PARTNER: &str = "";

/// The official cosmetics shop.
pub const SHOP: &str = "https://playhorizon.dev/shop";

/// The official launcher installer's product home.
pub const LAUNCHER_ABOUT: &str = "https://github.com/seawye/testclient";

/// Cargo's canonical source identity for the crates.io registry.
pub const CARGO_CRATES_IO_SOURCE: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// Where release lists and the files they pin are fetched from, tried in order: URL
/// templates with `{tag}` and `{file}` (`horizon_release_sign::dist::fill`).
pub const DIST_BASES: &[&str] =
    &["https://github.com/seawye/testclient/releases/download/{tag}/{file}"];

/// The pinned horizon-mixins archive the launcher downloads for `[[native.mixin]]` builds.
pub const HORIZON_MIXINS_SOURCE: &str =
    "https://codeload.github.com/horizon-rust/horizon-mixins/tar.gz";

/// Where the fork publishes each game build's mod SDK (`sdk-<build id>`) and the game releases
/// whose `sdk.json` names their build; a release's tag and file follow. `HORIZON_SDK_BASE`
/// overrides it.
pub const SDK_RELEASES: &str = "https://github.com/seawye/testclient/releases/download";
