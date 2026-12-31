use crate::building::BuildingKind;
use crate::flyover::FlyoverKind;
use crate::game::Phase;
use crate::objects::CrateKind;
use crate::season::Season;
use crate::time_split::TimeStage;
use crate::vehicle::VehicleKind;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::IVec2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    PhaseChanged(Phase),
    TurnStarted {
        player: u8,
        unit: u8,
        wind: i32,
    },
    WeaponSelected {
        weapon: WeaponKind,
    },
    WeaponFired {
        unit: u8,
        weapon: WeaponKind,
    },
    Explosion {
        x: i32,
        y: i32,
        radius: i32,
    },
    UnitDamaged {
        unit: u8,
        amount: i32,
        by: Option<u8>,
    },
    UnitDied {
        unit: u8,
        by: Option<u8>,
    },
    UnitLanded {
        unit: u8,
    },
    UnitJumped {
        unit: u8,
    },
    Payload {
        x: i32,
        y: i32,
        weapon: WeaponKind,
    },
    Beam {
        unit: u8,
        from: IVec2,
        to: IVec2,
    },
    AtomicImpact {
        x: i32,
        y: i32,
    },
    Fragmented {
        x: i32,
        y: i32,
    },
    Blessing {
        x: i32,
        y: i32,
    },
    Teleported {
        unit: u8,
    },
    TeleportFailed,
    WallBuilt {
        cells: u32,
        left: i32,
        right: i32,
        bottom: i32,
    },
    GirderUnfolded {
        x: i32,
        y: i32,
    },
    DrillStarted {
        unit: u8,
    },
    Drilled {
        unit: u8,
        x: i32,
        y: i32,
        dx: i8,
        dy: i8,
    },
    CloneSpawned {
        unit: u8,
    },
    SheepReleased {
        unit: u8,
    },
    RopeHooked {
        unit: u8,
        at: IVec2,
    },
    RopeMissed {
        unit: u8,
    },
    RopeReleased {
        unit: u8,
    },
    MinePlaced {
        x: i32,
        y: i32,
    },
    MineTriggered {
        x: i32,
        y: i32,
    },
    CrateDropped {
        x: i32,
        kind: CrateKind,
    },
    CratePicked {
        unit: u8,
        kind: CrateKind,
    },
    CrateDestroyed {
        x: i32,
        y: i32,
    },
    SuddenDeath {
        level: i32,
    },
    SeasonChanged {
        season: Season,
    },
    FlyoverStarted {
        kind: FlyoverKind,
    },
    ProjectileLost,
    TimePillTaken {
        unit: u8,
    },
    TimeRewound {
        stage: TimeStage,
    },
    FutureShown {
        index: u8,
    },
    FutureChosen {
        index: u8,
    },
    RoundOver {
        winner: Option<u8>,
    },
    MatchOver {
        winner: Option<u8>,
    },
    Arrived {
        unit: u8,
    },
    CrateArrived {
        x: i32,
        y: i32,
        kind: CrateKind,
    },
    ShieldRaised {
        unit: u8,
    },
    ShieldHit {
        unit: u8,
    },
    ShieldFaded {
        unit: u8,
    },
    VehicleDropped {
        x: i32,
        kind: VehicleKind,
    },
    VehicleEntered {
        vehicle: u8,
        unit: u8,
    },
    VehicleLeft {
        vehicle: u8,
        unit: u8,
    },
    HatchBlocked {
        vehicle: u8,
        unit: u8,
    },
    UnitEjected {
        vehicle: u8,
        unit: u8,
    },
    VehicleFired {
        vehicle: u8,
        unit: u8,
    },
    VehicleDamaged {
        vehicle: u8,
        amount: i32,
    },
    SelfDestructArmed {
        vehicle: u8,
    },
    VehicleDestroyed {
        vehicle: u8,
        x: i32,
        y: i32,
    },
    FlightStarted {
        vehicle: u8,
        unit: u8,
    },
    FlightEnded {
        vehicle: u8,
    },
    BoringStarted {
        vehicle: u8,
        unit: u8,
    },
    BoreBit {
        vehicle: u8,
        x: i32,
        y: i32,
    },
    UnitCrushed {
        vehicle: u8,
        unit: u8,
    },
    Toppled {
        x: i32,
        y: i32,
        cells: u32,
    },
    ShotTraced {
        from: IVec2,
        to: IVec2,
        weapon: WeaponKind,
    },
    BuildingPlaced {
        id: u8,
        x: i32,
        y: i32,
    },
    BuildingFired {
        id: u8,
        from: IVec2,
        to: IVec2,
    },
    BuildingAimed {
        id: u8,
        at: IVec2,
    },
    BuildingHit {
        id: u8,
        at: IVec2,
    },
    BuildingDamaged {
        id: u8,
        amount: i32,
    },
    BuildingDestroyed {
        x: i32,
        y: i32,
        kind: BuildingKind,
    },
    BuildingExpired {
        x: i32,
        y: i32,
        kind: BuildingKind,
    },
    Intercepted {
        x: i32,
        y: i32,
        building: u8,
    },
    HuntStarted {
        building: u8,
        at: IVec2,
    },
    BuildRefused {
        unit: u8,
    },
    StairsUnfolded {
        x: i32,
        y: i32,
    },
    FortRaised {
        unit: u8,
    },
    Electrified {
        building: u8,
        unit: u8,
        through_water: bool,
    },
    WaterCharged {
        cells: Vec<IVec2>,
    },
}
