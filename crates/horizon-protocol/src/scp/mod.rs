//! Shared binary wire protocol for "SCP: Am I Alive?" (`scp:*` channels over
//! Minecraft 26.4.1 `custom_payload` packets).
//!
//! Wire parity contract with server `scp-protocol`:
//! - 9-byte big-endian envelope: `magic: u16 (0x5343)`, `schema_version: u16 (1)`,
//!   `msg_type: u8`, `seq: u32`.
//! - Multi-byte integers & floats are big-endian.
//! - `bool` is encoded as `u8` (`0` = false, `1` = true; any value `> 1` is rejected).
//! - UUIDs are 16-byte raw arrays (`[u8; 16]`).
//! - Variable-length counts and UTF-8 string byte lengths use unsigned LEB128 `VarInt`
//!   (at most 5 bytes) with strict per-field upper bounds.
//! - Trailing bytes after a decoded message are rejected.

use crate::{Error, Result};

/// Protocol channels.
pub const CHANNEL_HANDSHAKE: &str = "scp:handshake/v1";
pub const CHANNEL_ROLE: &str = "scp:role/v1";
pub const CHANNEL_ENTITY: &str = "scp:entity/v1";
pub const CHANNEL_HUD: &str = "scp:hud/v1";
pub const CHANNEL_FACILITY: &str = "scp:facility/v1";
pub const CHANNEL_COMMS: &str = "scp:comms/v1";
pub const CHANNEL_ITEMS: &str = "scp:items/v1";
pub const CHANNEL_ASSETS: &str = "scp:assets/v1";

pub const ALL_CHANNELS: [&str; 8] = [
    CHANNEL_HANDSHAKE,
    CHANNEL_ROLE,
    CHANNEL_ENTITY,
    CHANNEL_HUD,
    CHANNEL_FACILITY,
    CHANNEL_COMMS,
    CHANNEL_ITEMS,
    CHANNEL_ASSETS,
];

/// Returns whether `channel` is one of the 8 `scp:*` protocol channels.
pub fn is_scp_channel(channel: &str) -> bool {
    ALL_CHANNELS.contains(&channel)
}

/// Envelope magic (`"SC"`, big-endian `0x5343`).
pub const MAGIC: u16 = 0x5343;
/// Wire schema version.
pub const SCHEMA_VERSION: u16 = 1;
/// Current protocol major/minor version advertised by this client.
pub const PROTOCOL_MAJOR: u16 = 1;
pub const PROTOCOL_MINOR: u16 = 0;

/// Feature bitflags negotiated during `scp:handshake/v1`.
pub const FEATURE_ROLES: u64 = 1 << 0;
pub const FEATURE_ENTITIES: u64 = 1 << 1;
pub const FEATURE_FACILITY: u64 = 1 << 2;
pub const FEATURE_HUD: u64 = 1 << 3;
pub const FEATURE_COMMS: u64 = 1 << 4;
pub const FEATURE_ASSETS: u64 = 1 << 5;
pub const FEATURE_ITEMS: u64 = 1 << 6;

pub const ALL_FEATURES: u64 = FEATURE_ROLES
    | FEATURE_ENTITIES
    | FEATURE_FACILITY
    | FEATURE_HUD
    | FEATURE_COMMS
    | FEATURE_ASSETS
    | FEATURE_ITEMS;

/// Returns missing required feature bitmask and human-readable feature names.
pub fn missing_features(required: u64, supported: u64) -> Vec<&'static str> {
    let missing = required & !supported;
    let mut names = Vec::new();
    for (bit, label) in [
        (FEATURE_ROLES, "roles"),
        (FEATURE_ENTITIES, "entities"),
        (FEATURE_FACILITY, "facility"),
        (FEATURE_HUD, "hud"),
        (FEATURE_COMMS, "comms"),
        (FEATURE_ASSETS, "assets"),
        (FEATURE_ITEMS, "items"),
    ] {
        if (missing & bit) != 0 {
            names.push(label);
        }
    }
    if (missing & !ALL_FEATURES) != 0 {
        names.push("unknown_extension");
    }
    names
}

/// Evaluates whether a client `(major, minor, supported_features)` is compatible with `ServerHello`.
pub fn check_handshake_compatibility(
    hello: &ServerHello,
    client_major: u16,
    client_minor: u16,
    client_features: u64,
) -> std::result::Result<(), String> {
    if hello.protocol_major != client_major {
        return Err(format!(
            "SCP protocol major mismatch: server v{}.{}, client v{}.{}",
            hello.protocol_major, hello.protocol_minor, client_major, client_minor
        ));
    }
    if client_minor < hello.min_client_minor {
        return Err(format!(
            "SCP client version too old: server requires >= v{}.{}, client is v{}.{}",
            hello.protocol_major, hello.min_client_minor, client_major, client_minor
        ));
    }
    let missing = missing_features(hello.required_features, client_features);
    if !missing.is_empty() {
        return Err(format!(
            "Missing required SCP features: {}",
            missing.join(", ")
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Canonical Enum Discriminators
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RoleId {
    Spectator = 0,
    ClassD = 1,
    Scientist = 2,
    FacilityGuard = 3,
    MtfPrivate = 4,
    MtfSergeant = 5,
    MtfCaptain = 6,
    ChaosConscript = 7,
    ChaosMarauder = 8,
    Scp173 = 9,
    Scp096 = 10,
    Scp049 = 11,
    Scp106 = 12,
    Scp939 = 13,
    Scp0492 = 14,
}

impl RoleId {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Spectator),
            1 => Ok(Self::ClassD),
            2 => Ok(Self::Scientist),
            3 => Ok(Self::FacilityGuard),
            4 => Ok(Self::MtfPrivate),
            5 => Ok(Self::MtfSergeant),
            6 => Ok(Self::MtfCaptain),
            7 => Ok(Self::ChaosConscript),
            8 => Ok(Self::ChaosMarauder),
            9 => Ok(Self::Scp173),
            10 => Ok(Self::Scp096),
            11 => Ok(Self::Scp049),
            12 => Ok(Self::Scp106),
            13 => Ok(Self::Scp939),
            14 => Ok(Self::Scp0492),
            _ => Err(Error::new(format!("invalid scp RoleId: {v}"))),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Spectator => "SPECTATOR",
            Self::ClassD => "CLASS-D PERSONNEL",
            Self::Scientist => "RESEARCHER",
            Self::FacilityGuard => "FACILITY GUARD",
            Self::MtfPrivate => "MTF PRIVATE",
            Self::MtfSergeant => "MTF SERGEANT",
            Self::MtfCaptain => "MTF CAPTAIN",
            Self::ChaosConscript => "CHAOS CONSCRIPT",
            Self::ChaosMarauder => "CHAOS MARAUDER",
            Self::Scp173 => "SCP-173",
            Self::Scp096 => "SCP-096",
            Self::Scp049 => "SCP-049",
            Self::Scp106 => "SCP-106",
            Self::Scp939 => "SCP-939",
            Self::Scp0492 => "SCP-049-2",
        }
    }

    pub const fn is_scp(self) -> bool {
        matches!(
            self,
            Self::Scp173
                | Self::Scp096
                | Self::Scp049
                | Self::Scp106
                | Self::Scp939
                | Self::Scp0492
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Faction {
    Spectator = 0,
    ClassD = 1,
    Scientist = 2,
    Mtf = 3,
    Chaos = 4,
    Scp = 5,
}

impl Faction {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Spectator),
            1 => Ok(Self::ClassD),
            2 => Ok(Self::Scientist),
            3 => Ok(Self::Mtf),
            4 => Ok(Self::Chaos),
            5 => Ok(Self::Scp),
            _ => Err(Error::new(format!("invalid scp Faction: {v}"))),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Spectator => "SPECTATOR",
            Self::ClassD => "CLASS-D",
            Self::Scientist => "FOUNDATION STAFF",
            Self::Mtf => "NINE-TAILED FOX",
            Self::Chaos => "CHAOS INSURGENCY",
            Self::Scp => "ANOMALY",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RoundPhase {
    Lobby = 0,
    ActiveRound = 1,
    RoundEnding = 2,
}

impl RoundPhase {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Lobby),
            1 => Ok(Self::ActiveRound),
            2 => Ok(Self::RoundEnding),
            _ => Err(Error::new(format!("invalid scp RoundPhase: {v}"))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum WarheadStatus {
    Idle = 0,
    Armed = 1,
    Detonating = 2,
    Detonated = 3,
}

impl WarheadStatus {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Idle),
            1 => Ok(Self::Armed),
            2 => Ok(Self::Detonating),
            3 => Ok(Self::Detonated),
            _ => Err(Error::new(format!("invalid scp WarheadStatus: {v}"))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ScpKind {
    Scp173 = 0,
    Scp096 = 1,
    Scp049 = 2,
    Scp106 = 3,
    Scp939 = 4,
    Scp0492 = 5,
}

impl ScpKind {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Scp173),
            1 => Ok(Self::Scp096),
            2 => Ok(Self::Scp049),
            3 => Ok(Self::Scp106),
            4 => Ok(Self::Scp939),
            5 => Ok(Self::Scp0492),
            _ => Err(Error::new(format!("invalid scp ScpKind: {v}"))),
        }
    }

    pub const fn asset_id(self) -> &'static str {
        match self {
            Self::Scp173 => "scp:scp173",
            Self::Scp096 => "scp:scp096",
            Self::Scp049 => "scp:scp049",
            Self::Scp106 => "scp:scp106",
            Self::Scp939 => "scp:scp939",
            Self::Scp0492 => "scp:scp049_2",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ZoneId {
    LightContainment = 0,
    HeavyContainment = 1,
    EntranceZone = 2,
    SurfaceZone = 3,
    PocketDimension = 4,
}

impl ZoneId {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::LightContainment),
            1 => Ok(Self::HeavyContainment),
            2 => Ok(Self::EntranceZone),
            3 => Ok(Self::SurfaceZone),
            4 => Ok(Self::PocketDimension),
            _ => Err(Error::new(format!("invalid scp ZoneId: {v}"))),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::LightContainment => "LIGHT CONTAINMENT",
            Self::HeavyContainment => "HEAVY CONTAINMENT",
            Self::EntranceZone => "ENTRANCE ZONE",
            Self::SurfaceZone => "SURFACE",
            Self::PocketDimension => "POCKET DIMENSION",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ScpItemKind {
    Keycard = 0,
    Medkit = 1,
    Painkillers = 2,
    Adrenaline = 3,
    Scp500 = 4,
    Flashlight = 5,
    Radio = 6,
    Com15 = 7,
    Fsp9 = 8,
    Crossvec = 9,
    E11Sr = 10,
    Logicer = 11,
    Scp018 = 12,
    Scp268 = 13,
    Scp207 = 14,
    MicroHid = 15,
}

impl ScpItemKind {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Keycard),
            1 => Ok(Self::Medkit),
            2 => Ok(Self::Painkillers),
            3 => Ok(Self::Adrenaline),
            4 => Ok(Self::Scp500),
            5 => Ok(Self::Flashlight),
            6 => Ok(Self::Radio),
            7 => Ok(Self::Com15),
            8 => Ok(Self::Fsp9),
            9 => Ok(Self::Crossvec),
            10 => Ok(Self::E11Sr),
            11 => Ok(Self::Logicer),
            12 => Ok(Self::Scp018),
            13 => Ok(Self::Scp268),
            14 => Ok(Self::Scp207),
            15 => Ok(Self::MicroHid),
            _ => Err(Error::new(format!("invalid scp ScpItemKind: {v}"))),
        }
    }

    pub const fn asset_id(self) -> &'static str {
        match self {
            Self::Keycard => "scp:keycard",
            Self::Medkit => "scp:medkit",
            Self::Painkillers => "scp:painkillers",
            Self::Adrenaline => "scp:adrenaline",
            Self::Scp500 => "scp:scp500",
            Self::Flashlight => "scp:flashlight",
            Self::Radio => "scp:radio",
            Self::Com15 => "scp:com15",
            Self::Fsp9 => "scp:fsp9",
            Self::Crossvec => "scp:crossvec",
            Self::E11Sr => "scp:e11sr",
            Self::Logicer => "scp:logicer",
            Self::Scp018 => "scp:scp018",
            Self::Scp268 => "scp:scp268",
            Self::Scp207 => "scp:scp207",
            Self::MicroHid => "scp:micro_hid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ScreenEffectKind {
    None = 0,
    Blink = 1,
    Scp096Panic = 2,
    Scp106Corrosion = 3,
    Scp173SnapWarning = 4,
    WarheadFlash = 5,
    AdrenalineRush = 6,
    FlashlightGlare = 7,
}

impl ScreenEffectKind {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Blink),
            2 => Ok(Self::Scp096Panic),
            3 => Ok(Self::Scp106Corrosion),
            4 => Ok(Self::Scp173SnapWarning),
            5 => Ok(Self::WarheadFlash),
            6 => Ok(Self::AdrenalineRush),
            7 => Ok(Self::FlashlightGlare),
            _ => Err(Error::new(format!("invalid scp ScreenEffectKind: {v}"))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RadioChannel {
    Short = 0,
    Medium = 1,
    Long = 2,
    Ultra = 3,
}

impl RadioChannel {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Short),
            1 => Ok(Self::Medium),
            2 => Ok(Self::Long),
            3 => Ok(Self::Ultra),
            _ => Err(Error::new(format!("invalid scp RadioChannel: {v}"))),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Short => "SR",
            Self::Medium => "MR",
            Self::Long => "LR",
            Self::Ultra => "UR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum WarheadAction {
    Arm = 0,
    Disarm = 1,
    StartDetonation = 2,
    CancelDetonation = 3,
}

impl WarheadAction {
    pub fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::Arm),
            1 => Ok(Self::Disarm),
            2 => Ok(Self::StartDetonation),
            3 => Ok(Self::CancelDetonation),
            _ => Err(Error::new(format!("invalid scp WarheadAction: {v}"))),
        }
    }
}

// ---------------------------------------------------------------------------
// Message Structs & Enums per Channel
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerHello {
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub min_client_minor: u16,
    pub server_version: String,
    pub required_features: u64,
    pub optional_features: u64,
    pub asset_manifest_sha256: [u8; 32],
    pub enforce_scp_client: bool,
    pub allow_play_handshake_fallback: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientHello {
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub client_version: String,
    pub supported_features: u64,
    pub asset_manifest_sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerAccept {
    pub negotiated_features: u64,
    pub session_id: u64,
    pub server_tick_rate: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolReject {
    pub code: u16,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandshakeMessage {
    ServerHello(ServerHello),
    ClientHello(ClientHello),
    ServerAccept(ServerAccept),
    ProtocolReject(ProtocolReject),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoleAssign {
    pub player_uuid: [u8; 16],
    pub role_id: RoleId,
    pub faction: Faction,
    pub max_hp: f32,
    pub stamina_max: f32,
    pub clearance_level: u8,
    pub respawn_wave_secs: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundState {
    pub phase: RoundPhase,
    pub elapsed_secs: u32,
    pub remaining_secs: u32,
    pub warhead_state: WarheadStatus,
    /// `[ClassD, Scientist, Mtf, Chaos, Scp]`
    pub survivors_by_faction: [u16; 5],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoleMessage {
    RoleAssign(RoleAssign),
    RoundState(RoundState),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScpEntitySpawn {
    pub entity_uuid: [u8; 16],
    pub scp_kind: ScpKind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScpEntityState {
    pub entity_uuid: [u8; 16],
    pub state: u8,
    pub anim_id: u8,
    pub rage_pct: f32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScpEntityDespawn {
    pub entity_uuid: [u8; 16],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AcousticBlip {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub intensity: f32,
    pub kind: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlinkReport {
    pub blinking: bool,
    pub blink_remaining_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookAtReport {
    pub target_entity: [u8; 16],
    pub angle_cos: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EntityMessage {
    Spawn(ScpEntitySpawn),
    State(ScpEntityState),
    Despawn(ScpEntityDespawn),
    AcousticBlip(AcousticBlip),
    BlinkReport(BlinkReport),
    LookAtReport(LookAtReport),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudState {
    pub hp: f32,
    pub max_hp: f32,
    pub stamina: f32,
    pub stamina_max: f32,
    pub blink_ms: u16,
    pub blink_max_ms: u16,
    pub clearance_level: u8,
    pub zone_id: ZoneId,
    pub prompt_code: u8,
    pub prompt_arg: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertBanner {
    pub severity: u8,
    pub duration_ms: u16,
    pub title: String,
    pub subtitle: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenEffect {
    pub kind: ScreenEffectKind,
    pub intensity: f32,
    pub duration_ms: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HudMessage {
    HudState(HudState),
    AlertBanner(AlertBanner),
    ScreenEffect(ScreenEffect),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneSync {
    pub zone_id: ZoneId,
    pub blackout: bool,
    pub lockdown: bool,
    pub decontamination_secs: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorState {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub open: bool,
    pub locked: bool,
    pub required_clearance: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeslaState {
    pub id: u32,
    pub active: bool,
    pub shocking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElevatorState {
    pub id: u16,
    pub floor: u8,
    pub moving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarheadState {
    pub armed: bool,
    pub detonating: bool,
    pub remaining_secs: u16,
    pub detonated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorInteract {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub keycard_slot: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntercomAction {
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarheadSwitch {
    pub action: WarheadAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacilityMessage {
    ZoneSync(ZoneSync),
    DoorState(DoorState),
    TeslaState(TeslaState),
    ElevatorState(ElevatorState),
    WarheadState(WarheadState),
    DoorInteract(DoorInteract),
    IntercomAction(IntercomAction),
    WarheadSwitch(WarheadSwitch),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioState {
    pub enabled: bool,
    pub channel: RadioChannel,
    pub battery_pct: u8,
    pub active_speakers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntercomBroadcast {
    pub speaker_name: String,
    pub remaining_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioControl {
    pub power: bool,
    pub channel: RadioChannel,
    pub ptt_mode: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommsMessage {
    RadioState(RadioState),
    IntercomBroadcast(IntercomBroadcast),
    RadioControl(RadioControl),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemActionResult {
    pub item_kind: ScpItemKind,
    pub cooldown_ms: u16,
    pub charges: u16,
    pub active_effect: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UseScpItem {
    pub slot: u8,
    pub item_kind: ScpItemKind,
    pub target_pos: Option<[i32; 3]>,
    pub target_entity: Option<[u8; 16]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemsMessage {
    ItemActionResult(ItemActionResult),
    UseScpItem(UseScpItem),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetSync {
    pub pack_id: String,
    pub sha256: [u8; 32],
    pub optional: bool,
    pub overrides: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssetsMessage {
    AssetSync(AssetSync),
}

// ---------------------------------------------------------------------------
// Deterministic Big-Endian + Unsigned LEB128 VarInt Wire Reader/Writer
// ---------------------------------------------------------------------------

struct WireWriter {
    buf: Vec<u8>,
}

impl WireWriter {
    fn new(msg_type: u8, seq: u32) -> Self {
        let mut buf = Vec::with_capacity(64);
        buf.extend_from_slice(&MAGIC.to_be_bytes());
        buf.extend_from_slice(&SCHEMA_VERSION.to_be_bytes());
        buf.push(msg_type);
        buf.extend_from_slice(&seq.to_be_bytes());
        Self { buf }
    }

    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    fn bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    fn bytes(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    fn varint_u32(&mut self, mut v: u32) {
        loop {
            let byte = (v & 0x7F) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(byte);
                break;
            }
            self.buf.push(byte | 0x80);
        }
    }

    fn string(&mut self, s: &str, max_bytes: usize) -> Result<()> {
        if s.len() > max_bytes {
            return Err(Error::new(format!(
                "scp string length {} exceeds max {max_bytes}",
                s.len()
            )));
        }
        let len =
            u32::try_from(s.len()).map_err(|_| Error::new("scp string length exceeds u32"))?;
        self.varint_u32(len);
        self.bytes(s.as_bytes());
        Ok(())
    }
}

struct WireReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> WireReader<'a> {
    fn new(data: &'a [u8]) -> Result<(Self, u8, u32)> {
        let mut r = Self { data, pos: 0 };
        let magic = r.u16()?;
        if magic != MAGIC {
            return Err(Error::new(format!(
                "invalid scp magic 0x{magic:04x}, expected 0x{MAGIC:04x}"
            )));
        }
        let version = r.u16()?;
        if version != SCHEMA_VERSION {
            return Err(Error::new(format!(
                "unsupported scp schema_version {version}, expected {SCHEMA_VERSION}"
            )));
        }
        let msg_type = r.u8()?;
        let seq = r.u32()?;
        Ok((r, msg_type, seq))
    }

    fn finish(&self) -> Result<()> {
        let rem = self.data.len() - self.pos;
        if rem != 0 {
            return Err(Error::new(format!(
                "scp payload has {rem} trailing byte(s)"
            )));
        }
        Ok(())
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        if self.data.len() - self.pos < N {
            return Err(Error::new(format!(
                "scp payload truncated: needed {N} bytes, {} left",
                self.data.len() - self.pos
            )));
        }
        let mut out = [0u8; N];
        out.copy_from_slice(&self.data[self.pos..self.pos + N]);
        self.pos += N;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn bool(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(Error::new(format!("invalid scp bool byte {other}"))),
        }
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.array()?))
    }

    fn f32(&mut self) -> Result<f32> {
        let v = f32::from_be_bytes(self.array()?);
        if !v.is_finite() {
            return Err(Error::new("scp f32 is not finite"));
        }
        Ok(v)
    }

    fn f64(&mut self) -> Result<f64> {
        let v = f64::from_be_bytes(self.array()?);
        if !v.is_finite() {
            return Err(Error::new("scp f64 is not finite"));
        }
        Ok(v)
    }

    fn varint_u32(&mut self) -> Result<u32> {
        let mut value = 0u32;
        for shift in 0..5 {
            let b = self.u8()?;
            if shift == 4 && (b & 0xF0) != 0 {
                return Err(Error::new("scp VarInt overflows u32"));
            }
            value |= u32::from(b & 0x7F) << (shift * 7);
            if (b & 0x80) == 0 {
                return Ok(value);
            }
        }
        Err(Error::new("scp VarInt exceeds 5 bytes"))
    }

    fn count(&mut self, max_items: usize) -> Result<usize> {
        let n = self.varint_u32()? as usize;
        if n > max_items {
            return Err(Error::new(format!(
                "scp list count {n} exceeds max {max_items}"
            )));
        }
        Ok(n)
    }

    fn string(&mut self, max_bytes: usize) -> Result<String> {
        let len = self.varint_u32()? as usize;
        if len > max_bytes {
            return Err(Error::new(format!(
                "scp string length {len} exceeds max {max_bytes}"
            )));
        }
        if self.data.len() - self.pos < len {
            return Err(Error::new(format!(
                "scp string truncated: needed {len} bytes, {} left",
                self.data.len() - self.pos
            )));
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        let text =
            std::str::from_utf8(slice).map_err(|_| Error::new("scp string is not valid UTF-8"))?;
        Ok(text.to_owned())
    }
}

// ---------------------------------------------------------------------------
// Channel Encode / Decode Implementations
// ---------------------------------------------------------------------------

impl HandshakeMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::ServerHello(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.u16(m.protocol_major);
                w.u16(m.protocol_minor);
                w.u16(m.min_client_minor);
                w.string(&m.server_version, 64)?;
                w.u64(m.required_features);
                w.u64(m.optional_features);
                w.bytes(&m.asset_manifest_sha256);
                w.bool(m.enforce_scp_client);
                w.bool(m.allow_play_handshake_fallback);
                Ok(w.buf)
            }
            Self::ClientHello(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.u16(m.protocol_major);
                w.u16(m.protocol_minor);
                w.string(&m.client_version, 64)?;
                w.u64(m.supported_features);
                w.bytes(&m.asset_manifest_sha256);
                Ok(w.buf)
            }
            Self::ServerAccept(m) => {
                let mut w = WireWriter::new(0x03, seq);
                w.u64(m.negotiated_features);
                w.u64(m.session_id);
                w.u16(m.server_tick_rate);
                Ok(w.buf)
            }
            Self::ProtocolReject(m) => {
                let mut w = WireWriter::new(0x04, seq);
                w.u16(m.code);
                w.string(&m.reason, 256)?;
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::ServerHello(ServerHello {
                protocol_major: r.u16()?,
                protocol_minor: r.u16()?,
                min_client_minor: r.u16()?,
                server_version: r.string(64)?,
                required_features: r.u64()?,
                optional_features: r.u64()?,
                asset_manifest_sha256: r.array::<32>()?,
                enforce_scp_client: r.bool()?,
                allow_play_handshake_fallback: r.bool()?,
            }),
            0x02 => Self::ClientHello(ClientHello {
                protocol_major: r.u16()?,
                protocol_minor: r.u16()?,
                client_version: r.string(64)?,
                supported_features: r.u64()?,
                asset_manifest_sha256: r.array::<32>()?,
            }),
            0x03 => Self::ServerAccept(ServerAccept {
                negotiated_features: r.u64()?,
                session_id: r.u64()?,
                server_tick_rate: r.u16()?,
            }),
            0x04 => Self::ProtocolReject(ProtocolReject {
                code: r.u16()?,
                reason: r.string(256)?,
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:handshake msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl RoleMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::RoleAssign(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.bytes(&m.player_uuid);
                w.u8(m.role_id as u8);
                w.u8(m.faction as u8);
                w.f32(m.max_hp);
                w.f32(m.stamina_max);
                w.u8(m.clearance_level);
                w.u16(m.respawn_wave_secs);
                Ok(w.buf)
            }
            Self::RoundState(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.u8(m.phase as u8);
                w.u32(m.elapsed_secs);
                w.u32(m.remaining_secs);
                w.u8(m.warhead_state as u8);
                for count in m.survivors_by_faction {
                    w.u16(count);
                }
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::RoleAssign(RoleAssign {
                player_uuid: r.array::<16>()?,
                role_id: RoleId::from_u8(r.u8()?)?,
                faction: Faction::from_u8(r.u8()?)?,
                max_hp: r.f32()?,
                stamina_max: r.f32()?,
                clearance_level: r.u8()?,
                respawn_wave_secs: r.u16()?,
            }),
            0x02 => Self::RoundState(RoundState {
                phase: RoundPhase::from_u8(r.u8()?)?,
                elapsed_secs: r.u32()?,
                remaining_secs: r.u32()?,
                warhead_state: WarheadStatus::from_u8(r.u8()?)?,
                survivors_by_faction: [r.u16()?, r.u16()?, r.u16()?, r.u16()?, r.u16()?],
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:role msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl EntityMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::Spawn(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.bytes(&m.entity_uuid);
                w.u8(m.scp_kind as u8);
                w.f64(m.x);
                w.f64(m.y);
                w.f64(m.z);
                w.f32(m.yaw);
                w.f32(m.pitch);
                Ok(w.buf)
            }
            Self::State(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.bytes(&m.entity_uuid);
                w.u8(m.state);
                w.u8(m.anim_id);
                w.f32(m.rage_pct);
                w.f64(m.x);
                w.f64(m.y);
                w.f64(m.z);
                w.f32(m.yaw);
                Ok(w.buf)
            }
            Self::Despawn(m) => {
                let mut w = WireWriter::new(0x03, seq);
                w.bytes(&m.entity_uuid);
                Ok(w.buf)
            }
            Self::AcousticBlip(m) => {
                let mut w = WireWriter::new(0x04, seq);
                w.f64(m.x);
                w.f64(m.y);
                w.f64(m.z);
                w.f32(m.intensity);
                w.u8(m.kind);
                Ok(w.buf)
            }
            Self::BlinkReport(m) => {
                let mut w = WireWriter::new(0x10, seq);
                w.bool(m.blinking);
                w.u16(m.blink_remaining_ms);
                Ok(w.buf)
            }
            Self::LookAtReport(m) => {
                let mut w = WireWriter::new(0x11, seq);
                w.bytes(&m.target_entity);
                w.f32(m.angle_cos);
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::Spawn(ScpEntitySpawn {
                entity_uuid: r.array::<16>()?,
                scp_kind: ScpKind::from_u8(r.u8()?)?,
                x: r.f64()?,
                y: r.f64()?,
                z: r.f64()?,
                yaw: r.f32()?,
                pitch: r.f32()?,
            }),
            0x02 => Self::State(ScpEntityState {
                entity_uuid: r.array::<16>()?,
                state: r.u8()?,
                anim_id: r.u8()?,
                rage_pct: r.f32()?,
                x: r.f64()?,
                y: r.f64()?,
                z: r.f64()?,
                yaw: r.f32()?,
            }),
            0x03 => Self::Despawn(ScpEntityDespawn {
                entity_uuid: r.array::<16>()?,
            }),
            0x04 => Self::AcousticBlip(AcousticBlip {
                x: r.f64()?,
                y: r.f64()?,
                z: r.f64()?,
                intensity: r.f32()?,
                kind: r.u8()?,
            }),
            0x10 => Self::BlinkReport(BlinkReport {
                blinking: r.bool()?,
                blink_remaining_ms: r.u16()?,
            }),
            0x11 => Self::LookAtReport(LookAtReport {
                target_entity: r.array::<16>()?,
                angle_cos: r.f32()?,
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:entity msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl HudMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::HudState(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.f32(m.hp);
                w.f32(m.max_hp);
                w.f32(m.stamina);
                w.f32(m.stamina_max);
                w.u16(m.blink_ms);
                w.u16(m.blink_max_ms);
                w.u8(m.clearance_level);
                w.u8(m.zone_id as u8);
                w.u8(m.prompt_code);
                w.u8(m.prompt_arg);
                Ok(w.buf)
            }
            Self::AlertBanner(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.u8(m.severity);
                w.u16(m.duration_ms);
                w.string(&m.title, 128)?;
                w.string(&m.subtitle, 256)?;
                Ok(w.buf)
            }
            Self::ScreenEffect(m) => {
                let mut w = WireWriter::new(0x03, seq);
                w.u8(m.kind as u8);
                w.f32(m.intensity);
                w.u16(m.duration_ms);
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::HudState(HudState {
                hp: r.f32()?,
                max_hp: r.f32()?,
                stamina: r.f32()?,
                stamina_max: r.f32()?,
                blink_ms: r.u16()?,
                blink_max_ms: r.u16()?,
                clearance_level: r.u8()?,
                zone_id: ZoneId::from_u8(r.u8()?)?,
                prompt_code: r.u8()?,
                prompt_arg: r.u8()?,
            }),
            0x02 => Self::AlertBanner(AlertBanner {
                severity: r.u8()?,
                duration_ms: r.u16()?,
                title: r.string(128)?,
                subtitle: r.string(256)?,
            }),
            0x03 => Self::ScreenEffect(ScreenEffect {
                kind: ScreenEffectKind::from_u8(r.u8()?)?,
                intensity: r.f32()?,
                duration_ms: r.u16()?,
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:hud msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl FacilityMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::ZoneSync(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.u8(m.zone_id as u8);
                w.bool(m.blackout);
                w.bool(m.lockdown);
                w.u16(m.decontamination_secs);
                Ok(w.buf)
            }
            Self::DoorState(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.i32(m.x);
                w.i32(m.y);
                w.i32(m.z);
                w.bool(m.open);
                w.bool(m.locked);
                w.u8(m.required_clearance);
                Ok(w.buf)
            }
            Self::TeslaState(m) => {
                let mut w = WireWriter::new(0x03, seq);
                w.u32(m.id);
                w.bool(m.active);
                w.bool(m.shocking);
                Ok(w.buf)
            }
            Self::ElevatorState(m) => {
                let mut w = WireWriter::new(0x04, seq);
                w.u16(m.id);
                w.u8(m.floor);
                w.bool(m.moving);
                Ok(w.buf)
            }
            Self::WarheadState(m) => {
                let mut w = WireWriter::new(0x05, seq);
                w.bool(m.armed);
                w.bool(m.detonating);
                w.u16(m.remaining_secs);
                w.bool(m.detonated);
                Ok(w.buf)
            }
            Self::DoorInteract(m) => {
                let mut w = WireWriter::new(0x10, seq);
                w.i32(m.x);
                w.i32(m.y);
                w.i32(m.z);
                w.u8(m.keycard_slot);
                Ok(w.buf)
            }
            Self::IntercomAction(m) => {
                let mut w = WireWriter::new(0x11, seq);
                w.bool(m.active);
                Ok(w.buf)
            }
            Self::WarheadSwitch(m) => {
                let mut w = WireWriter::new(0x12, seq);
                w.u8(m.action as u8);
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::ZoneSync(ZoneSync {
                zone_id: ZoneId::from_u8(r.u8()?)?,
                blackout: r.bool()?,
                lockdown: r.bool()?,
                decontamination_secs: r.u16()?,
            }),
            0x02 => Self::DoorState(DoorState {
                x: r.i32()?,
                y: r.i32()?,
                z: r.i32()?,
                open: r.bool()?,
                locked: r.bool()?,
                required_clearance: r.u8()?,
            }),
            0x03 => Self::TeslaState(TeslaState {
                id: r.u32()?,
                active: r.bool()?,
                shocking: r.bool()?,
            }),
            0x04 => Self::ElevatorState(ElevatorState {
                id: r.u16()?,
                floor: r.u8()?,
                moving: r.bool()?,
            }),
            0x05 => Self::WarheadState(WarheadState {
                armed: r.bool()?,
                detonating: r.bool()?,
                remaining_secs: r.u16()?,
                detonated: r.bool()?,
            }),
            0x10 => Self::DoorInteract(DoorInteract {
                x: r.i32()?,
                y: r.i32()?,
                z: r.i32()?,
                keycard_slot: r.u8()?,
            }),
            0x11 => Self::IntercomAction(IntercomAction { active: r.bool()? }),
            0x12 => Self::WarheadSwitch(WarheadSwitch {
                action: WarheadAction::from_u8(r.u8()?)?,
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:facility msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl CommsMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::RadioState(m) => {
                if m.active_speakers.len() > 32 {
                    return Err(Error::new("scp radio active_speakers exceeds 32"));
                }
                let mut w = WireWriter::new(0x01, seq);
                w.bool(m.enabled);
                w.u8(m.channel as u8);
                w.u8(m.battery_pct);
                w.varint_u32(m.active_speakers.len() as u32);
                for speaker in &m.active_speakers {
                    w.string(speaker, 32)?;
                }
                Ok(w.buf)
            }
            Self::IntercomBroadcast(m) => {
                let mut w = WireWriter::new(0x02, seq);
                w.string(&m.speaker_name, 32)?;
                w.u16(m.remaining_ms);
                Ok(w.buf)
            }
            Self::RadioControl(m) => {
                let mut w = WireWriter::new(0x10, seq);
                w.bool(m.power);
                w.u8(m.channel as u8);
                w.u8(m.ptt_mode);
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => {
                let enabled = r.bool()?;
                let channel = RadioChannel::from_u8(r.u8()?)?;
                let battery_pct = r.u8()?;
                let count = r.count(32)?;
                let mut active_speakers = Vec::with_capacity(count);
                for _ in 0..count {
                    active_speakers.push(r.string(32)?);
                }
                Self::RadioState(RadioState {
                    enabled,
                    channel,
                    battery_pct,
                    active_speakers,
                })
            }
            0x02 => Self::IntercomBroadcast(IntercomBroadcast {
                speaker_name: r.string(32)?,
                remaining_ms: r.u16()?,
            }),
            0x10 => Self::RadioControl(RadioControl {
                power: r.bool()?,
                channel: RadioChannel::from_u8(r.u8()?)?,
                ptt_mode: r.u8()?,
            }),
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:comms msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl ItemsMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::ItemActionResult(m) => {
                let mut w = WireWriter::new(0x01, seq);
                w.u8(m.item_kind as u8);
                w.u16(m.cooldown_ms);
                w.u16(m.charges);
                w.u8(m.active_effect);
                Ok(w.buf)
            }
            Self::UseScpItem(m) => {
                let mut w = WireWriter::new(0x10, seq);
                w.u8(m.slot);
                w.u8(m.item_kind as u8);
                match m.target_pos {
                    Some([x, y, z]) => {
                        w.bool(true);
                        w.i32(x);
                        w.i32(y);
                        w.i32(z);
                    }
                    None => w.bool(false),
                }
                match m.target_entity {
                    Some(uuid) => {
                        w.bool(true);
                        w.bytes(&uuid);
                    }
                    None => w.bool(false),
                }
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => Self::ItemActionResult(ItemActionResult {
                item_kind: ScpItemKind::from_u8(r.u8()?)?,
                cooldown_ms: r.u16()?,
                charges: r.u16()?,
                active_effect: r.u8()?,
            }),
            0x10 => {
                let slot = r.u8()?;
                let item_kind = ScpItemKind::from_u8(r.u8()?)?;
                let target_pos = if r.bool()? {
                    Some([r.i32()?, r.i32()?, r.i32()?])
                } else {
                    None
                };
                let target_entity = if r.bool()? {
                    Some(r.array::<16>()?)
                } else {
                    None
                };
                Self::UseScpItem(UseScpItem {
                    slot,
                    item_kind,
                    target_pos,
                    target_entity,
                })
            }
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:items msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

impl AssetsMessage {
    pub fn encode(&self, seq: u32) -> Result<Vec<u8>> {
        match self {
            Self::AssetSync(m) => {
                if m.overrides.len() > 256 {
                    return Err(Error::new("scp asset overrides exceeds 256"));
                }
                let mut w = WireWriter::new(0x01, seq);
                w.string(&m.pack_id, 64)?;
                w.bytes(&m.sha256);
                w.bool(m.optional);
                w.varint_u32(m.overrides.len() as u32);
                for (k, v) in &m.overrides {
                    w.string(k, 64)?;
                    w.string(v, 128)?;
                }
                Ok(w.buf)
            }
        }
    }

    pub fn decode(data: &[u8]) -> Result<(u32, Self)> {
        let (mut r, msg_type, seq) = WireReader::new(data)?;
        let msg = match msg_type {
            0x01 => {
                let pack_id = r.string(64)?;
                let sha256 = r.array::<32>()?;
                let optional = r.bool()?;
                let count = r.count(256)?;
                let mut overrides = Vec::with_capacity(count);
                for _ in 0..count {
                    overrides.push((r.string(64)?, r.string(128)?));
                }
                Self::AssetSync(AssetSync {
                    pack_id,
                    sha256,
                    optional,
                    overrides,
                })
            }
            _ => {
                return Err(Error::new(format!(
                    "unknown scp:assets msg_type 0x{msg_type:02x}"
                )));
            }
        };
        r.finish()?;
        Ok((seq, msg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handshake_messages_round_trip_and_reject_truncation_or_trailing() {
        let cases = [
            HandshakeMessage::ServerHello(ServerHello {
                protocol_major: 1,
                protocol_minor: 0,
                min_client_minor: 0,
                server_version: "0.1.0-scp.1".into(),
                required_features: FEATURE_ROLES | FEATURE_ENTITIES | FEATURE_HUD,
                optional_features: FEATURE_COMMS | FEATURE_ASSETS,
                asset_manifest_sha256: [0xAB; 32],
                enforce_scp_client: true,
                allow_play_handshake_fallback: false,
            }),
            HandshakeMessage::ClientHello(ClientHello {
                protocol_major: 1,
                protocol_minor: 0,
                client_version: "0.1.0-scp-client".into(),
                supported_features: ALL_FEATURES,
                asset_manifest_sha256: [0xCD; 32],
            }),
            HandshakeMessage::ServerAccept(ServerAccept {
                negotiated_features: ALL_FEATURES,
                session_id: 0x1122_3344_5566_7788,
                server_tick_rate: 20,
            }),
            HandshakeMessage::ProtocolReject(ProtocolReject {
                code: 4001,
                reason: "Incompatible SCP protocol".into(),
            }),
        ];
        for (i, msg) in cases.iter().enumerate() {
            let encoded = msg.encode(i as u32 + 1).unwrap();
            assert_eq!(&encoded[0..2], &MAGIC.to_be_bytes());
            assert_eq!(&encoded[2..4], &SCHEMA_VERSION.to_be_bytes());
            let (seq, decoded) = HandshakeMessage::decode(&encoded).unwrap();
            assert_eq!(seq, i as u32 + 1);
            assert_eq!(&decoded, msg);

            for cut in 0..encoded.len() {
                assert!(
                    HandshakeMessage::decode(&encoded[..cut]).is_err(),
                    "truncation at {cut} must fail"
                );
            }
            let mut extra = encoded.clone();
            extra.push(0);
            assert!(HandshakeMessage::decode(&extra).is_err());
        }
    }

    #[test]
    fn all_play_channels_round_trip() {
        let uuid = [1u8; 16];
        let role = RoleMessage::RoleAssign(RoleAssign {
            player_uuid: uuid,
            role_id: RoleId::MtfCaptain,
            faction: Faction::Mtf,
            max_hp: 100.0,
            stamina_max: 100.0,
            clearance_level: 3,
            respawn_wave_secs: 180,
        });
        assert_eq!(
            RoleMessage::decode(&role.encode(1).unwrap()).unwrap(),
            (1, role)
        );

        let round = RoleMessage::RoundState(RoundState {
            phase: RoundPhase::ActiveRound,
            elapsed_secs: 120,
            remaining_secs: 780,
            warhead_state: WarheadStatus::Armed,
            survivors_by_faction: [4, 2, 6, 0, 3],
        });
        assert_eq!(
            RoleMessage::decode(&round.encode(2).unwrap()).unwrap(),
            (2, round)
        );

        for em in [
            EntityMessage::Spawn(ScpEntitySpawn {
                entity_uuid: uuid,
                scp_kind: ScpKind::Scp173,
                x: 10.5,
                y: 64.0,
                z: -22.25,
                yaw: 90.0,
                pitch: 0.0,
            }),
            EntityMessage::State(ScpEntityState {
                entity_uuid: uuid,
                state: 2,
                anim_id: 1,
                rage_pct: 0.75,
                x: 11.0,
                y: 64.0,
                z: -22.0,
                yaw: 95.0,
            }),
            EntityMessage::Despawn(ScpEntityDespawn { entity_uuid: uuid }),
            EntityMessage::AcousticBlip(AcousticBlip {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                intensity: 0.9,
                kind: 2,
            }),
            EntityMessage::BlinkReport(BlinkReport {
                blinking: true,
                blink_remaining_ms: 250,
            }),
            EntityMessage::LookAtReport(LookAtReport {
                target_entity: uuid,
                angle_cos: 0.98,
            }),
        ] {
            let bytes = em.encode(9).unwrap();
            assert_eq!(EntityMessage::decode(&bytes).unwrap(), (9, em));
        }

        for hm in [
            HudMessage::HudState(HudState {
                hp: 85.0,
                max_hp: 100.0,
                stamina: 60.0,
                stamina_max: 100.0,
                blink_ms: 2400,
                blink_max_ms: 3800,
                clearance_level: 2,
                zone_id: ZoneId::HeavyContainment,
                prompt_code: 1,
                prompt_arg: 3,
            }),
            HudMessage::AlertBanner(AlertBanner {
                severity: 2,
                duration_ms: 5000,
                title: "CONTAINMENT BREACH".into(),
                subtitle: "SCP-096 has exited containment".into(),
            }),
            HudMessage::ScreenEffect(ScreenEffect {
                kind: ScreenEffectKind::Scp096Panic,
                intensity: 0.85,
                duration_ms: 1200,
            }),
        ] {
            let bytes = hm.encode(3).unwrap();
            assert_eq!(HudMessage::decode(&bytes).unwrap(), (3, hm));
        }

        for fm in [
            FacilityMessage::ZoneSync(ZoneSync {
                zone_id: ZoneId::LightContainment,
                blackout: true,
                lockdown: false,
                decontamination_secs: 420,
            }),
            FacilityMessage::DoorState(DoorState {
                x: 12,
                y: 65,
                z: -4,
                open: true,
                locked: false,
                required_clearance: 2,
            }),
            FacilityMessage::TeslaState(TeslaState {
                id: 7,
                active: true,
                shocking: true,
            }),
            FacilityMessage::ElevatorState(ElevatorState {
                id: 1,
                floor: 2,
                moving: true,
            }),
            FacilityMessage::WarheadState(WarheadState {
                armed: true,
                detonating: true,
                remaining_secs: 88,
                detonated: false,
            }),
            FacilityMessage::DoorInteract(DoorInteract {
                x: 12,
                y: 65,
                z: -4,
                keycard_slot: 0,
            }),
            FacilityMessage::IntercomAction(IntercomAction { active: true }),
            FacilityMessage::WarheadSwitch(WarheadSwitch {
                action: WarheadAction::StartDetonation,
            }),
        ] {
            let bytes = fm.encode(4).unwrap();
            assert_eq!(FacilityMessage::decode(&bytes).unwrap(), (4, fm));
        }

        for cm in [
            CommsMessage::RadioState(RadioState {
                enabled: true,
                channel: RadioChannel::Long,
                battery_pct: 73,
                active_speakers: vec!["NTF-01".into(), "NTF-02".into()],
            }),
            CommsMessage::IntercomBroadcast(IntercomBroadcast {
                speaker_name: "O5-Command".into(),
                remaining_ms: 8500,
            }),
            CommsMessage::RadioControl(RadioControl {
                power: true,
                channel: RadioChannel::Ultra,
                ptt_mode: 1,
            }),
        ] {
            let bytes = cm.encode(5).unwrap();
            assert_eq!(CommsMessage::decode(&bytes).unwrap(), (5, cm));
        }

        for im in [
            ItemsMessage::ItemActionResult(ItemActionResult {
                item_kind: ScpItemKind::MicroHid,
                cooldown_ms: 3000,
                charges: 1,
                active_effect: 2,
            }),
            ItemsMessage::UseScpItem(UseScpItem {
                slot: 3,
                item_kind: ScpItemKind::Medkit,
                target_pos: None,
                target_entity: None,
            }),
            ItemsMessage::UseScpItem(UseScpItem {
                slot: 0,
                item_kind: ScpItemKind::Keycard,
                target_pos: Some([10, 64, -5]),
                target_entity: Some(uuid),
            }),
        ] {
            let bytes = im.encode(6).unwrap();
            assert_eq!(ItemsMessage::decode(&bytes).unwrap(), (6, im));
        }

        let am = AssetsMessage::AssetSync(AssetSync {
            pack_id: "scp-core-assets".into(),
            sha256: [0x42; 32],
            optional: false,
            overrides: vec![("scp:scp173".into(), "assets/scp/models/scp173.obj".into())],
        });
        assert_eq!(
            AssetsMessage::decode(&am.encode(7).unwrap()).unwrap(),
            (7, am)
        );
    }

    #[test]
    fn malformed_inputs_are_rejected_without_panicking() {
        let mut bad_magic = HandshakeMessage::ServerAccept(ServerAccept {
            negotiated_features: 0,
            session_id: 1,
            server_tick_rate: 20,
        })
        .encode(1)
        .unwrap();
        bad_magic[0] = 0x00;
        assert!(HandshakeMessage::decode(&bad_magic).is_err());

        let mut bad_ver = bad_magic.clone();
        bad_ver[0..2].copy_from_slice(&MAGIC.to_be_bytes());
        bad_ver[3] = 2;
        assert!(HandshakeMessage::decode(&bad_ver).is_err());

        // Non-boolean (>1) rejected strictly.
        let mut bad_bool = EntityMessage::BlinkReport(BlinkReport {
            blinking: true,
            blink_remaining_ms: 100,
        })
        .encode(1)
        .unwrap();
        bad_bool[9] = 2;
        assert!(EntityMessage::decode(&bad_bool).is_err());

        // Invalid UTF-8 string rejected.
        let mut bad_utf8 = HandshakeMessage::ProtocolReject(ProtocolReject {
            code: 1,
            reason: "ok".into(),
        })
        .encode(1)
        .unwrap();
        let last = bad_utf8.len() - 1;
        bad_utf8[last] = 0xFF;
        assert!(HandshakeMessage::decode(&bad_utf8).is_err());

        // Overlong list count rejected before allocation.
        let mut over_list = vec![0x53, 0x43, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01];
        over_list.extend_from_slice(&[1, 0, 50]); // RadioState header
        over_list.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]); // u32::MAX speakers
        assert!(CommsMessage::decode(&over_list).is_err());

        // Non-finite floats (NaN / Infinity) rejected on decode.
        for bad_f32 in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let hud_bytes = HudMessage::HudState(HudState {
                hp: bad_f32,
                max_hp: 100.0,
                stamina: 50.0,
                stamina_max: 100.0,
                blink_ms: 1000,
                blink_max_ms: 3800,
                clearance_level: 1,
                zone_id: ZoneId::LightContainment,
                prompt_code: 0,
                prompt_arg: 0,
            })
            .encode(1)
            .unwrap();
            assert!(HudMessage::decode(&hud_bytes).is_err());

            let ent_bytes = EntityMessage::State(ScpEntityState {
                entity_uuid: [1u8; 16],
                state: 1,
                anim_id: 0,
                rage_pct: bad_f32,
                x: 0.0,
                y: 64.0,
                z: 0.0,
                yaw: 0.0,
            })
            .encode(2)
            .unwrap();
            assert!(EntityMessage::decode(&ent_bytes).is_err());

            let look_bytes = EntityMessage::LookAtReport(LookAtReport {
                target_entity: [2u8; 16],
                angle_cos: bad_f32,
            })
            .encode(3)
            .unwrap();
            assert!(EntityMessage::decode(&look_bytes).is_err());
        }
        for bad_f64 in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let ent_bytes = EntityMessage::State(ScpEntityState {
                entity_uuid: [1u8; 16],
                state: 1,
                anim_id: 0,
                rage_pct: 0.5,
                x: bad_f64,
                y: 64.0,
                z: 0.0,
                yaw: 0.0,
            })
            .encode(4)
            .unwrap();
            assert!(EntityMessage::decode(&ent_bytes).is_err());
        }
    }

    #[test]
    fn compatibility_checks_major_minor_and_features() {
        let hello = ServerHello {
            protocol_major: 1,
            protocol_minor: 0,
            min_client_minor: 0,
            server_version: "0.1.0".into(),
            required_features: FEATURE_ROLES | FEATURE_HUD,
            optional_features: FEATURE_ASSETS,
            asset_manifest_sha256: [0; 32],
            enforce_scp_client: true,
            allow_play_handshake_fallback: false,
        };
        assert!(check_handshake_compatibility(&hello, 1, 0, ALL_FEATURES).is_ok());
        assert!(check_handshake_compatibility(&hello, 2, 0, ALL_FEATURES).is_err());
        assert!(check_handshake_compatibility(&hello, 1, 0, FEATURE_ROLES).is_err());
    }

    fn decode_hex(hex: &str) -> Vec<u8> {
        assert_eq!(hex.len() % 2, 0, "hex length must be even");
        hex.as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let s = std::str::from_utf8(pair).expect("valid ascii hex");
                u8::from_str_radix(s, 16).expect("valid hex digit")
            })
            .collect()
    }

    #[test]
    fn canonical_server_wire_vectors_match_byte_for_byte() {
        // 1. ServerHello
        let server_hello_hex = "5343000101000000010001000000000b302e312e302d7363702e31000000000000007f000000000000000011111111111111111111111111111111111111111111111111111111111111110100";
        let server_hello = HandshakeMessage::ServerHello(ServerHello {
            protocol_major: 1,
            protocol_minor: 0,
            min_client_minor: 0,
            server_version: "0.1.0-scp.1".into(),
            required_features: 0x7F,
            optional_features: 0,
            asset_manifest_sha256: [0x11; 32],
            enforce_scp_client: true,
            allow_play_handshake_fallback: false,
        });
        let raw = decode_hex(server_hello_hex);
        assert_eq!(
            HandshakeMessage::decode(&raw).unwrap(),
            (1, server_hello.clone())
        );
        assert_eq!(server_hello.encode(1).unwrap(), raw);

        // 2. ClientHello
        let client_hello_hex = "534300010200000001000100000c302e312e302d636c69656e74000000000000007f1111111111111111111111111111111111111111111111111111111111111111";
        let client_hello = HandshakeMessage::ClientHello(ClientHello {
            protocol_major: 1,
            protocol_minor: 0,
            client_version: "0.1.0-client".into(),
            supported_features: 0x7F,
            asset_manifest_sha256: [0x11; 32],
        });
        let raw = decode_hex(client_hello_hex);
        assert_eq!(
            HandshakeMessage::decode(&raw).unwrap(),
            (1, client_hello.clone())
        );
        assert_eq!(client_hello.encode(1).unwrap(), raw);

        // 3. ServerAccept
        let server_accept_hex = "534300010300000001000000000000007f01020304050607080014";
        let server_accept = HandshakeMessage::ServerAccept(ServerAccept {
            negotiated_features: 0x7F,
            session_id: 0x0102030405060708,
            server_tick_rate: 20,
        });
        let raw = decode_hex(server_accept_hex);
        assert_eq!(
            HandshakeMessage::decode(&raw).unwrap(),
            (1, server_accept.clone())
        );
        assert_eq!(server_accept.encode(1).unwrap(), raw);

        // 4. ProtocolReject
        let protocol_reject_hex =
            "5343000104000000010fa119496e636f6d70617469626c65205343502070726f746f636f6c";
        let protocol_reject = HandshakeMessage::ProtocolReject(ProtocolReject {
            code: 4001,
            reason: "Incompatible SCP protocol".into(),
        });
        let raw = decode_hex(protocol_reject_hex);
        assert_eq!(
            HandshakeMessage::decode(&raw).unwrap(),
            (1, protocol_reject.clone())
        );
        assert_eq!(protocol_reject.encode(1).unwrap(), raw);

        // 5. RoleAssign
        let role_assign_hex =
            "534300010100000001aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa06034302000042f00000040078";
        let role_assign = RoleMessage::RoleAssign(RoleAssign {
            player_uuid: [0xAA; 16],
            role_id: RoleId::MtfCaptain,
            faction: Faction::Mtf,
            max_hp: 130.0,
            stamina_max: 120.0,
            clearance_level: 4,
            respawn_wave_secs: 120,
        });
        let raw = decode_hex(role_assign_hex);
        assert_eq!(RoleMessage::decode(&raw).unwrap(), (1, role_assign));
        assert_eq!(role_assign.encode(1).unwrap(), raw);

        // 6. HudState
        let hud_state_hex = "53430001010000000142ab000042c800004290800042c8000008340ed802010301";
        let hud_state = HudMessage::HudState(HudState {
            hp: 85.5,
            max_hp: 100.0,
            stamina: 72.25,
            stamina_max: 100.0,
            blink_ms: 2100,
            blink_max_ms: 3800,
            clearance_level: 2,
            zone_id: ZoneId::HeavyContainment,
            prompt_code: 3,
            prompt_arg: 1,
        });
        let raw = decode_hex(hud_state_hex);
        assert_eq!(HudMessage::decode(&raw).unwrap(), (1, hud_state.clone()));
        assert_eq!(hud_state.encode(1).unwrap(), raw);

        // 7. ScpEntityState
        let scp_entity_state_hex = "5343000102000000011717171717171717171717171717171701023f40000040290000000000004040000000000000c04820000000000042b40000";
        let scp_entity_state = EntityMessage::State(ScpEntityState {
            entity_uuid: [0x17; 16],
            state: 1,
            anim_id: 2,
            rage_pct: 0.75,
            x: 12.5,
            y: 32.0,
            z: -48.25,
            yaw: 90.0,
        });
        let raw = decode_hex(scp_entity_state_hex);
        assert_eq!(EntityMessage::decode(&raw).unwrap(), (1, scp_entity_state));
        assert_eq!(scp_entity_state.encode(1).unwrap(), raw);

        // 8. DoorInteract
        let door_interact_hex = "5343000110000000010000000d000000100000000602";
        let door_interact = FacilityMessage::DoorInteract(DoorInteract {
            x: 13,
            y: 16,
            z: 6,
            keycard_slot: 2,
        });
        let raw = decode_hex(door_interact_hex);
        assert_eq!(FacilityMessage::decode(&raw).unwrap(), (1, door_interact));
        assert_eq!(door_interact.encode(1).unwrap(), raw);

        // 9. UseScpItem
        let use_scp_item_hex =
            "5343000110000000010001010000000a00000020fffffffc0122222222222222222222222222222222";
        let use_scp_item = ItemsMessage::UseScpItem(UseScpItem {
            slot: 0,
            item_kind: ScpItemKind::Medkit,
            target_pos: Some([10, 32, -4]),
            target_entity: Some([0x22; 16]),
        });
        let raw = decode_hex(use_scp_item_hex);
        assert_eq!(ItemsMessage::decode(&raw).unwrap(), (1, use_scp_item));
        assert_eq!(use_scp_item.encode(1).unwrap(), raw);

        // 10. RadioState
        let radio_state_hex = "53430001010000000101024e02054d54462d310747756172642d32";
        let radio_state = CommsMessage::RadioState(RadioState {
            enabled: true,
            channel: RadioChannel::Long,
            battery_pct: 78,
            active_speakers: vec!["MTF-1".into(), "Guard-2".into()],
        });
        let raw = decode_hex(radio_state_hex);
        assert_eq!(
            CommsMessage::decode(&raw).unwrap(),
            (1, radio_state.clone())
        );
        assert_eq!(radio_state.encode(1).unwrap(), raw);

        // 11. AssetSync
        let asset_sync_hex = "5343000101000000010f7363702d636f72652d61737365747399999999999999999999999999999999999999999999999999999999999999990001077363703a313733116d6f64656c732f7363703137332e6f626a";
        let asset_sync = AssetsMessage::AssetSync(AssetSync {
            pack_id: "scp-core-assets".into(),
            sha256: [0x99; 32],
            optional: false,
            overrides: vec![("scp:173".into(), "models/scp173.obj".into())],
        });
        let raw = decode_hex(asset_sync_hex);
        assert_eq!(
            AssetsMessage::decode(&raw).unwrap(),
            (1, asset_sync.clone())
        );
        assert_eq!(asset_sync.encode(1).unwrap(), raw);
    }
}
