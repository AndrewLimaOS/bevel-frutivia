//! 3D Pinball "Space Cadet" recreation: deterministic 2D physics, a minimal
//! playable table defined as data, missions/ranks, and schematic painting.
//!
//! This is an original recreation inspired by the classic Space Cadet table.
//! No Microsoft/Maxis binary, code, art, sound or table data is downloaded,
//! embedded or copied: the geometry, physics constants, mission ladder and
//! painting below were written for Bevel Frutivia. [`Game::step`] returns
//! [`Event`]s; the window that plays it, with its own synthesized sounds, is
//! [`window`] at the end of this file.
//!
//! Coordinates (documented for the future UI): table space is normalized,
//! `x` in `0.0..=1.0` left to right, `y` in `0.0..=1.6` top to bottom
//! (screen orientation), so gravity pulls towards `+y`. Distances are in
//! table widths, speeds in table widths per second. The main playfield sits
//! between `x = 0.04` and the launch-lane divider at `x = 0.88`; the plunger
//! lane is `0.88..0.96`. [`Game::paint`] maps this space into any pixel
//! buffer, preserving aspect ratio.
//!
//! The physics above [`window`] depends on nothing else in the crate.
//!
//! Honest limits versus the original: the table is a schematic 2D layout,
//! not the original 3D-rendered playfield; there is one rail ramp instead of
//! the full set of ramps/wireforms, missions run in the original's named
//! order over simplified objectives (not the original mission tree), and
//! there is no stuck-ball watchdog (a nudge is the player's way out).
//! Multiball, jackpot and ball-save exist (2026-12-19 lot).

/// Table width in table space.
pub const TABLE_WIDTH: f32 = 1.0;
/// Table height in table space (taller than wide, like a real playfield).
pub const TABLE_HEIGHT: f32 = 1.6;
/// Ball radius in table space.
pub const BALL_RADIUS: f32 = 0.018;
/// Flipper capsule radius in table space.
pub const FLIPPER_RADIUS: f32 = 0.016;
/// Gravity along the (inclined) table, table widths per second squared.
pub const GRAVITY: f32 = 1.7;
/// Balls per game before extra balls.
pub const BALLS_PER_GAME: u32 = 3;
/// First extra-ball score threshold; each further one adds this much again.
pub const EXTRA_BALL_STEP: u64 = 25_000;
/// Nudges inside the decay window that trigger a tilt.
pub const TILT_LIMIT: f32 = 3.0;
/// Hard speed cap so a freak impulse cannot explode the simulation.
pub const MAX_BALL_SPEED: f32 = 6.0;

const FLIPPER_REST_ANGLE: f32 = 0.55;
const FLIPPER_ACTIVE_ANGLE: f32 = -0.55;
const FLIPPER_ANGULAR_SPEED: f32 = 26.0;
const AIR_DRAG: f32 = 0.12;
const RAIL_SPEED: f32 = 1.7;

/// A 2D point/vector in table space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dot(self, other: Vec2) -> f32 {
        self.x * other.x + self.y * other.y
    }
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn normalized(self) -> Vec2 {
        let len = self.length();
        if len > 1e-9 {
            self * (1.0 / len)
        } else {
            Vec2::new(0.0, -1.0)
        }
    }
    /// Perpendicular vector (derivative direction of a rotating point).
    fn perp(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }
}

impl std::ops::Add for Vec2 {
    type Output = Vec2;
    fn add(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl std::ops::Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, rhs: Vec2) -> Vec2 {
        Vec2::new(self.x - rhs.x, self.y - rhs.y)
    }
}
impl std::ops::Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, rhs: f32) -> Vec2 {
        Vec2::new(self.x * rhs, self.y * rhs)
    }
}

/// What a wall segment does when the ball touches it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallKind {
    /// Plain wall/guide: reflect with the segment's restitution.
    Wall,
    /// Slingshot face (index 0 = left, 1 = right): reflect, kick along the
    /// normal and score, with a per-slingshot cooldown.
    Slingshot(usize),
    /// One-way gate: solid only for a ball moving down. Used at the top of
    /// the launch lane (a launched ball passes up, a returning ball cannot
    /// re-enter the lane) and as the orbit deflector on the left (a ball
    /// coming around the orbit is thrown towards the bumpers instead of
    /// dropping straight down the outlane; an upward ramp shot passes).
    OneWayGate,
}

/// A line-segment collider (walls, guides, slingshot faces, the gate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: Vec2,
    pub b: Vec2,
    pub kind: WallKind,
    pub restitution: f32,
}

impl Segment {
    pub const fn wall(a: Vec2, b: Vec2) -> Self {
        Self { a, b, kind: WallKind::Wall, restitution: 0.45 }
    }
    pub const fn guide(a: Vec2, b: Vec2) -> Self {
        Self { a, b, kind: WallKind::Wall, restitution: 0.35 }
    }
}

/// A pop bumper: circle collider that kicks the ball away and scores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bumper {
    pub pos: Vec2,
    pub radius: f32,
    pub lit: bool,
    cooldown: f32,
}

/// A standup target: small circle that bounces the ball, scores and lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub pos: Vec2,
    pub radius: f32,
    pub lit: bool,
    cooldown: f32,
}

/// What a sensor region does when the ball crosses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorKind {
    /// Top orbit lane: scores, feeds the orbit mission.
    Orbit,
    /// Ramp entrance: a fast upward ball is captured onto the rail path.
    RampEntrance,
}

/// A circular trigger region (no collision response of its own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sensor {
    pub pos: Vec2,
    pub radius: f32,
    pub kind: SensorKind,
    cooldown: f32,
}

/// Which flipper (mirrored geometry, same angle parameter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A flipper: a rotating capsule segment driven between rest/active angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flipper {
    pub pivot: Vec2,
    pub length: f32,
    pub side: Side,
    /// Angle parameter: 0 = pointing at the centre line, positive = tip
    /// dropped towards the drain (rest), negative = tip raised (active).
    pub angle: f32,
    /// d(angle)/dt over the last substep; drives impulse transfer.
    pub angular_velocity: f32,
    pub pressed: bool,
}

impl Flipper {
    pub fn new(pivot: Vec2, length: f32, side: Side) -> Self {
        Self {
            pivot,
            length,
            side,
            angle: FLIPPER_REST_ANGLE,
            angular_velocity: 0.0,
            pressed: false,
        }
    }
    /// Unit vector from pivot to tip.
    pub fn direction(&self) -> Vec2 {
        let (sin, cos) = self.angle.sin_cos();
        match self.side {
            Side::Left => Vec2::new(cos, sin),
            Side::Right => Vec2::new(-cos, sin),
        }
    }
    pub fn tip(&self) -> Vec2 {
        self.pivot + self.direction() * self.length
    }
    fn update(&mut self, dt: f32, enabled: bool) {
        let target = if self.pressed && enabled {
            FLIPPER_ACTIVE_ANGLE
        } else {
            FLIPPER_REST_ANGLE
        };
        let max_delta = FLIPPER_ANGULAR_SPEED * dt;
        let delta = (target - self.angle).clamp(-max_delta, max_delta);
        self.angle += delta;
        self.angular_velocity = if dt > 0.0 { delta / dt } else { 0.0 };
    }
}

/// The table as data: everything the physics and the painter need, so a
/// future UI (or a different table) only replaces this definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub width: f32,
    pub height: f32,
    pub gravity: f32,
    pub walls: Vec<Segment>,
    pub bumpers: Vec<Bumper>,
    pub targets: Vec<Target>,
    pub sensors: Vec<Sensor>,
    /// Passive round posts (divider tops), radius [`POST_RADIUS`].
    pub posts: Vec<Vec2>,
    /// Rail path the ball follows after entering the ramp, entrance first.
    pub ramp_path: Vec<Vec2>,
    pub left_flipper: Flipper,
    pub right_flipper: Flipper,
    /// Where the ball rests on the plunger.
    pub plunger_pos: Vec2,
    /// Below this `y` (outside the launch lane) the ball is drained.
    pub drain_y: f32,
}

/// Radius of the passive divider posts.
pub const POST_RADIUS: f32 = 0.012;

impl Table {
    /// An empty table (no colliders) for physics experiments and tests.
    pub fn empty() -> Self {
        Self {
            width: TABLE_WIDTH,
            height: TABLE_HEIGHT,
            gravity: GRAVITY,
            walls: Vec::new(),
            bumpers: Vec::new(),
            targets: Vec::new(),
            sensors: Vec::new(),
            posts: Vec::new(),
            ramp_path: Vec::new(),
            left_flipper: Flipper::new(Vec2::new(-1.0, -1.0), 0.09, Side::Left),
            right_flipper: Flipper::new(Vec2::new(2.0, -1.0), 0.09, Side::Right),
            plunger_pos: Vec2::new(0.92, 1.482),
            drain_y: 1.60,
        }
    }

    /// The minimal playable Cadet-inspired table: outer walls with a top
    /// arc, launch lane with one-way gate, inlane/outlane guides, two
    /// slingshots, three pop bumpers, three standup targets, an orbit
    /// sensor and one rail ramp returning to the right inlane.
    pub fn space_cadet() -> Self {
        let mut walls = Vec::new();
        // Top arc: half-ellipse from the left wall to the right wall.
        let (cx, cy, rx, ry) = (0.50f32, 0.30f32, 0.46f32, 0.25f32);
        let arc_steps = 16;
        let mut prev = Vec2::new(cx - rx, cy);
        for i in 1..=arc_steps {
            let theta = std::f32::consts::PI * (1.0 - i as f32 / arc_steps as f32);
            let point = Vec2::new(cx + rx * theta.cos(), cy - ry * theta.sin());
            walls.push(Segment::wall(prev, point));
            prev = point;
        }
        let v = Vec2::new;
        // Outer walls, launch lane, divider and one-way gate.
        walls.push(Segment::wall(v(0.04, 0.30), v(0.04, 1.22))); // left wall
        walls.push(Segment::wall(v(0.96, 0.30), v(0.96, 1.50))); // right wall
        walls.push(Segment::wall(v(0.96, 1.50), v(0.88, 1.50))); // lane floor
        walls.push(Segment::wall(v(0.88, 1.50), v(0.88, 0.30))); // lane divider
        walls.push(Segment {
            a: v(0.88, 0.30),
            b: v(0.96, 0.26),
            kind: WallKind::OneWayGate,
            restitution: 0.2,
        });
        walls.push(Segment {
            a: v(0.04, 0.40),
            b: v(0.17, 0.52),
            kind: WallKind::OneWayGate,
            restitution: 0.35,
        });
        // Inlane/outlane dividers and the guides feeding the flippers.
        // Guides end right at the flipper pivots so the ball rolls from
        // guide onto flipper with no pocket to get stuck in.
        // (Main playfield centre is x = 0.46; right side mirrors left.)
        walls.push(Segment::guide(v(0.13, 1.14), v(0.13, 1.34)));
        walls.push(Segment::guide(v(0.13, 1.34), v(0.335, 1.485)));
        walls.push(Segment::guide(v(0.79, 1.14), v(0.79, 1.34)));
        walls.push(Segment::guide(v(0.79, 1.34), v(0.585, 1.485)));
        // Partial outlane deflectors (one-way, falling ball only): a ball
        // dropping on the inner half of an outlane mouth is thrown back to
        // the inlane; the outer half still drains, as it should.
        for (a, b) in [(v(0.085, 1.06), v(0.13, 1.14)), (v(0.835, 1.06), v(0.79, 1.14))] {
            walls.push(Segment { a, b, kind: WallKind::OneWayGate, restitution: 0.3 });
        }
        // Slingshot triangles; the face towards the centre is the kicker.
        let sling = |walls: &mut Vec<Segment>, a: Vec2, b: Vec2, c: Vec2, index: usize| {
            walls.push(Segment {
                a,
                b,
                kind: WallKind::Slingshot(index),
                restitution: 0.4,
            });
            walls.push(Segment::guide(b, c));
            walls.push(Segment::guide(c, a));
        };
        sling(&mut walls, v(0.20, 1.06), v(0.32, 1.22), v(0.20, 1.28), 0);
        sling(&mut walls, v(0.72, 1.06), v(0.60, 1.22), v(0.72, 1.28), 1);

        Self {
            width: TABLE_WIDTH,
            height: TABLE_HEIGHT,
            gravity: GRAVITY,
            walls,
            bumpers: vec![
                Bumper { pos: v(0.30, 0.42), radius: 0.045, lit: false, cooldown: 0.0 },
                Bumper { pos: v(0.46, 0.33), radius: 0.045, lit: false, cooldown: 0.0 },
                Bumper { pos: v(0.62, 0.42), radius: 0.045, lit: false, cooldown: 0.0 },
            ],
            targets: vec![
                Target { pos: v(0.17, 0.76), radius: 0.022, lit: false, cooldown: 0.0 },
                Target { pos: v(0.46, 0.66), radius: 0.022, lit: false, cooldown: 0.0 },
                Target { pos: v(0.75, 0.76), radius: 0.022, lit: false, cooldown: 0.0 },
            ],
            sensors: vec![
                Sensor { pos: v(0.10, 0.36), radius: 0.055, kind: SensorKind::Orbit, cooldown: 0.0 },
                Sensor {
                    pos: v(0.15, 0.60),
                    radius: 0.050,
                    kind: SensorKind::RampEntrance,
                    cooldown: 0.0,
                },
            ],
            posts: vec![v(0.13, 1.14), v(0.79, 1.14)],
            // Elevated rail: up the left side, across the top, down into the
            // right inlane. While on the rail the ball ignores gravity and
            // colliders (it is above the playfield).
            ramp_path: vec![
                v(0.15, 0.60),
                v(0.10, 0.42),
                v(0.22, 0.24),
                v(0.48, 0.17),
                v(0.70, 0.28),
                v(0.73, 0.70),
                v(0.71, 1.05),
                v(0.68, 1.28),
            ],
            left_flipper: Flipper::new(v(0.34, 1.50), 0.09, Side::Left),
            right_flipper: Flipper::new(v(0.58, 1.50), 0.09, Side::Right),
            plunger_pos: v(0.92, 1.482),
            drain_y: 1.60,
        }
    }
}

/// The ball: position, velocity and radius in table space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
}

/// Direction of a nudge (table push), expressed as the impulse applied to
/// the ball. Each nudge also feeds the tilt meter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nudge {
    #[default]
    None,
    Left,
    Right,
    Up,
}

/// One frame of player input for [`Game::step`].
///
/// `plunger_charge` is a level in `0.0..=1.0`: while it is above zero the
/// game remembers the strongest value seen, and when it returns to zero the
/// ball launches with that charge (hold-and-release, like pulling the
/// plunger). Hosts that prefer a direct call can use [`Game::launch`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub plunger_charge: f32,
    pub nudge: Nudge,
}

/// Simplified rank ladder (inspired by Space Cadet promotions; not the
/// original's exact ladder or requirements).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Cadet,
    Ensign,
    Lieutenant,
    Captain,
    LtCommander,
    Commander,
    Commodore,
    Admiral,
    FleetAdmiral,
}

impl Rank {
    pub fn name(self) -> &'static str {
        match self {
            Rank::Cadet => "Cadet",
            Rank::Ensign => "Ensign",
            Rank::Lieutenant => "Lieutenant",
            Rank::Captain => "Captain",
            Rank::LtCommander => "Lt Commander",
            Rank::Commander => "Commander",
            Rank::Commodore => "Commodore",
            Rank::Admiral => "Admiral",
            Rank::FleetAdmiral => "Fleet Admiral",
        }
    }
    pub fn next(self) -> Option<Rank> {
        use Rank::*;
        match self {
            Cadet => Some(Ensign),
            Ensign => Some(Lieutenant),
            Lieutenant => Some(Captain),
            Captain => Some(LtCommander),
            LtCommander => Some(Commander),
            Commander => Some(Commodore),
            Commodore => Some(Admiral),
            Admiral => Some(FleetAdmiral),
            FleetAdmiral => None,
        }
    }
}

/// The simplified mission cycle. Completing one pays a bonus, raises the
/// score multiplier (max 5x, reset on drain) and every second completion
/// promotes the rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mission {
    /// Shoot the ramp once.
    LaunchRamp,
    /// Light all three pop bumpers.
    LightBumpers,
    /// Light all three standup targets.
    HitTargets,
    /// Make two orbit shots.
    Orbit,
}

impl Mission {
    pub fn name(self) -> &'static str {
        match self {
            Mission::LaunchRamp => "Launch Ramp",
            Mission::LightBumpers => "Light the Bumpers",
            Mission::HitTargets => "Hit the Targets",
            Mission::Orbit => "Orbit",
        }
    }
}

/// The named missions in the original's order (measured 2026-12-19),
/// each mapped to the objective this table can test (the mapping is
/// ours). After Maelstrom the list loops.
pub const NAMED_MISSIONS: &[(&str, Mission)] = &[
    ("Target Practice", Mission::HitTargets),
    ("Launch Training", Mission::LaunchRamp),
    ("Re-Entry Training", Mission::Orbit),
    ("Science", Mission::LightBumpers),
    ("Stray Comet", Mission::Orbit),
    ("Black Hole", Mission::LaunchRamp),
    ("Space Radiation", Mission::LightBumpers),
    ("Bug Hunt", Mission::HitTargets),
    ("Alien Menace", Mission::HitTargets),
    ("Rescue", Mission::LaunchRamp),
    ("Satellite Retrieval", Mission::Orbit),
    ("Recon", Mission::LightBumpers),
    ("Doomsday Machine", Mission::LaunchRamp),
    ("Cosmic Plague", Mission::LightBumpers),
    ("Secret", Mission::Orbit),
    ("Time Warp", Mission::LaunchRamp),
    ("Maelstrom", Mission::HitTargets),
];

/// Points for accepting the mission at `index` (measured 2026-12-19:
/// the first four 10,000, the next nine 20,000, the last four 30,000).
pub fn mission_accept_points(index: usize) -> u64 {
    match index % NAMED_MISSIONS.len() {
        0..=3 => 10_000,
        4..=12 => 20_000,
        _ => 30_000,
    }
}

/// Points for completing a named mission, before the field multiplier
/// (measured 2026-12-19; Time Warp's was not in the measured groups
/// and stands with Cosmic Plague's until confirmed).
pub fn mission_complete_points(name: &str) -> u64 {
    match name {
        "Target Practice" | "Launch Training" | "Re-Entry Training" => 500_000,
        "Science" | "Bug Hunt" | "Rescue" | "Alien Menace" => 750_000,
        "Stray Comet" | "Space Radiation" | "Black Hole" => 1_000_000,
        "Satellite Retrieval" | "Recon" | "Doomsday Machine" => 1_250_000,
        "Secret" => 1_500_000,
        "Cosmic Plague" | "Time Warp" => 1_750_000,
        "Maelstrom" => 5_000_000,
        _ => 500_000,
    }
}

/// The jackpot starts (and resets) here, grows with every point
/// marked, and caps at five million (measured 2026-12-19).
pub const JACKPOT_START: u64 = 20_000;
pub const JACKPOT_CAP: u64 = 5_000_000;
/// The end-of-ball bonus pool likewise, from 10,000.
pub const BONUS_POOL_START: u64 = 10_000;
/// The score rolls over at a billion, with its extra digit.
pub const SCORE_ROLLOVER: u64 = 1_000_000_000;

/// The field multiplier by level (measured 2026-12-19):
/// 1/1/2/3/5/10. Completing missions climbs a level.
pub const MULTIPLIERS: [u32; 6] = [1, 1, 2, 3, 5, 10];

/// High-level game phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Ball seated on the plunger, waiting for a launch.
    AwaitingLaunch,
    /// Ball in play (including on the ramp rail).
    Playing,
    GameOver,
}

/// Things that happened during a step, for sound/UI. Scoring events are
/// followed by a [`Event::Score`] with the points actually awarded (after
/// the multiplier); while tilted, no score is awarded at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Launched { charge: f32 },
    Score { points: u64, total: u64 },
    BumperHit { index: usize },
    SlingshotHit { index: usize },
    TargetHit { index: usize },
    Orbit,
    RampEntered,
    RampExited,
    MissionStarted { mission: Mission },
    MissionComplete { mission: Mission, bonus: u64 },
    RankUp { rank: Rank },
    ExtraBall { balls_left: u32 },
    TiltWarning,
    Tilt,
    Drain { balls_left: u32 },
    /// The ball drained inside the ball-save window and was relaunched.
    BallSaved,
    /// A second ball joined the table.
    Multiball,
    /// Jackpot collected during multiball (points before multiplier).
    Jackpot { points: u64 },
    /// End-of-ball bonus pool collected (points before multiplier).
    Bonus { points: u64 },
    BallReady { balls_left: u32 },
    GameOver { score: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BallMode {
    Free,
    /// Travelling the ramp rail, `distance` along the polyline.
    Rail { distance: f32 },
}

/// A whole game: table, ball, score, balls, tilt, missions and rank.
///
/// Deterministic: no randomness and no clock reads; the same sequence of
/// `step(dt, input)` calls from the same start reproduces the same state
/// (bit-for-bit on one platform; `f32` rounding may differ across CPUs).
#[derive(Clone, Debug)]
pub struct Game {
    table: Table,
    ball: Ball,
    mode: BallMode,
    phase: Phase,
    score: u64,
    /// Unwrapped total, for extra-ball thresholds past the rollover.
    total_scored: u64,
    multiplier: u32,
    multiplier_level: usize,
    jackpot: u64,
    bonus_pool: u64,
    mission_accepted: bool,
    balls_left: u32,
    extra_ball_next: u64,
    rank: Rank,
    mission: Mission,
    mission_index: usize,
    /// The second ball during multiball, with its mode.
    second: Option<(Ball, BallMode)>,
    stepping_second: bool,
    second_drained: bool,
    /// Ball-save expires at this game time (0 = none).
    ball_save_until: f32,
    mission_progress: u32,
    missions_completed: u32,
    tilted: bool,
    tilt_meter: f32,
    slingshot_cooldowns: [f32; 2],
    plunger_held: f32,
    time: f32,
}

impl Default for Game {
    fn default() -> Self {
        Self::new_cadet()
    }
}

impl Game {
    /// A new game on the Cadet-inspired table.
    pub fn new_cadet() -> Self {
        Self::new(Table::space_cadet())
    }

    /// A new game on a caller-supplied table.
    pub fn new(table: Table) -> Self {
        let ball = Ball { pos: table.plunger_pos, vel: Vec2::default(), radius: BALL_RADIUS };
        Self {
            table,
            ball,
            mode: BallMode::Free,
            phase: Phase::AwaitingLaunch,
            score: 0,
            total_scored: 0,
            multiplier: 1,
            multiplier_level: 0,
            jackpot: JACKPOT_START,
            bonus_pool: BONUS_POOL_START,
            mission_accepted: false,
            balls_left: BALLS_PER_GAME,
            extra_ball_next: EXTRA_BALL_STEP,
            rank: Rank::Cadet,
            mission: Mission::HitTargets,
            mission_index: 0,
            second: None,
            stepping_second: false,
            second_drained: false,
            ball_save_until: 0.0,
            mission_progress: 0,
            missions_completed: 0,
            tilted: false,
            tilt_meter: 0.0,
            slingshot_cooldowns: [0.0; 2],
            plunger_held: 0.0,
            time: 0.0,
        }
    }

    pub fn table(&self) -> &Table {
        &self.table
    }
    pub fn ball(&self) -> Ball {
        self.ball
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn score(&self) -> u64 {
        self.score
    }
    pub fn multiplier(&self) -> u32 {
        self.multiplier
    }
    pub fn jackpot(&self) -> u64 {
        self.jackpot
    }
    pub fn bonus_pool(&self) -> u64 {
        self.bonus_pool
    }
    /// Balls remaining, including the one in play / on the plunger.
    pub fn balls_left(&self) -> u32 {
        self.balls_left
    }
    pub fn rank(&self) -> Rank {
        self.rank
    }
    pub fn mission(&self) -> Mission {
        self.mission
    }
    /// The current named mission ("Launch Training", "Science", ...).
    pub fn mission_name(&self) -> &'static str {
        NAMED_MISSIONS[self.mission_index % NAMED_MISSIONS.len()].0
    }
    pub fn missions_completed(&self) -> u32 {
        self.missions_completed
    }
    pub fn multiball(&self) -> bool {
        self.second.is_some()
    }
    pub fn second_ball(&self) -> Option<Ball> {
        self.second.map(|(ball, _)| ball)
    }
    pub fn ball_save_active(&self) -> bool {
        self.phase == Phase::Playing && self.time < self.ball_save_until
    }
    pub fn tilted(&self) -> bool {
        self.tilted
    }
    pub fn on_ramp(&self) -> bool {
        matches!(self.mode, BallMode::Rail { .. })
    }
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Place the ball directly (debug/host use and tests); enters play.
    pub fn place_ball(&mut self, pos: Vec2, vel: Vec2) {
        self.ball_save_until = 0.0;
        self.ball.pos = pos;
        self.ball.vel = vel;
        self.mode = BallMode::Free;
        if self.phase != Phase::GameOver {
            self.phase = Phase::Playing;
        }
    }

    /// Launch the seated ball with `charge` in `0.0..=1.0`. A weak launch
    /// falls back down the lane and re-seats on the plunger.
    pub fn launch(&mut self, charge: f32) -> Vec<Event> {
        if self.phase != Phase::AwaitingLaunch {
            return Vec::new();
        }
        let charge = charge.clamp(0.0, 1.0);
        self.ball.pos = self.table.plunger_pos;
        self.ball.vel = Vec2::new(0.0, -(1.4 + 2.0 * charge));
        self.mode = BallMode::Free;
        self.phase = Phase::Playing;
        self.plunger_held = 0.0;
        // Ball-save: a drain in the first seconds relaunches free.
        self.ball_save_until = self.time + 8.0;
        let mut events = vec![Event::Launched { charge }];
        if !self.mission_accepted {
            self.mission_accepted = true;
            let accept = mission_accept_points(self.mission_index);
            self.add_score(accept, &mut events);
        }
        events
    }

    /// Advance the game by `dt` seconds (clamped to 50 ms) under `input`,
    /// returning everything that happened, in order.
    ///
    /// Integration uses substeps: at least 480 per second and enough that
    /// the ball never moves more than half its radius per substep, which is
    /// what keeps a fast ball from tunnelling through walls.
    pub fn step(&mut self, dt: f32, input: Input) -> Vec<Event> {
        let mut events = Vec::new();
        if !dt.is_finite() || dt <= 0.0 || self.phase == Phase::GameOver {
            return events;
        }
        let dt = dt.min(0.05);
        self.table.left_flipper.pressed = input.left;
        self.table.right_flipper.pressed = input.right;

        // Plunger hold-and-release.
        if self.phase == Phase::AwaitingLaunch {
            if input.plunger_charge > 0.01 {
                self.plunger_held = self.plunger_held.max(input.plunger_charge.clamp(0.0, 1.0));
            } else if self.plunger_held > 0.0 {
                let charge = self.plunger_held;
                events.extend(self.launch(charge));
            }
        }

        // Nudge + tilt. The meter decays slowly, so spaced nudges are safe
        // and three quick ones tilt: flippers die and scoring stops until
        // the ball drains.
        if input.nudge == Nudge::None {
            self.tilt_meter = (self.tilt_meter - dt * 0.2).max(0.0);
        }
        if input.nudge != Nudge::None && self.phase == Phase::Playing {
            let impulse = match input.nudge {
                Nudge::Left => Vec2::new(-0.35, 0.0),
                Nudge::Right => Vec2::new(0.35, 0.0),
                Nudge::Up => Vec2::new(0.0, -0.35),
                Nudge::None => Vec2::default(),
            };
            if self.mode == BallMode::Free {
                self.ball.vel = self.ball.vel + impulse;
            }
            self.tilt_meter += 1.0;
            if self.tilt_meter >= TILT_LIMIT && !self.tilted {
                self.tilted = true;
                events.push(Event::Tilt);
            } else if self.tilt_meter >= TILT_LIMIT - 1.0 && !self.tilted {
                events.push(Event::TiltWarning);
            }
        }

        if self.phase != Phase::Playing {
            // Flippers still animate while waiting for a launch.
            let enabled = !self.tilted;
            self.table.left_flipper.update(dt, enabled);
            self.table.right_flipper.update(dt, enabled);
            self.time += dt;
            return events;
        }

        let speed = self.ball.vel.length();
        let by_rate = (dt * 480.0).ceil() as u32;
        let by_travel = (speed * dt / (self.ball.radius * 0.5)).ceil() as u32;
        let substeps = by_rate.max(by_travel).clamp(1, 1024);
        let h = dt / substeps as f32;
        for _ in 0..substeps {
            if self.phase != Phase::Playing {
                break;
            }
            self.substep(h, &mut events);
        }
        events
    }

    fn substep(&mut self, h: f32, events: &mut Vec<Event>) {
        self.time += h;
        for bumper in &mut self.table.bumpers {
            bumper.cooldown = (bumper.cooldown - h).max(0.0);
        }
        for target in &mut self.table.targets {
            target.cooldown = (target.cooldown - h).max(0.0);
        }
        for sensor in &mut self.table.sensors {
            sensor.cooldown = (sensor.cooldown - h).max(0.0);
        }
        for cooldown in &mut self.slingshot_cooldowns {
            *cooldown = (*cooldown - h).max(0.0);
        }
        let enabled = !self.tilted;
        self.table.left_flipper.update(h, enabled);
        self.table.right_flipper.update(h, enabled);

        self.step_ball(h, events);
        if self.phase == Phase::Playing && self.second.is_some() {
            // The second ball plays by the same physics: swap it in.
            let (ball, mode) = self.second.take().unwrap();
            let first = (std::mem::replace(&mut self.ball, ball), std::mem::replace(&mut self.mode, mode));
            self.stepping_second = true;
            self.step_ball(h, events);
            self.stepping_second = false;
            if self.phase == Phase::Playing {
                let second = (std::mem::replace(&mut self.ball, first.0), std::mem::replace(&mut self.mode, first.1));
                if self.second.is_none() && !self.second_drained {
                    self.second = Some(second);
                }
                self.second_drained = false;
            }
        }
    }

    fn step_ball(&mut self, h: f32, events: &mut Vec<Event>) {
        if let BallMode::Rail { distance } = self.mode {
            self.advance_rail(distance + RAIL_SPEED * h, events);
            return;
        }

        // Gravity along the table, mild air drag, integrate.
        self.ball.vel.y += self.table.gravity * h;
        let drag = (1.0 - AIR_DRAG * h).max(0.0);
        self.ball.vel = self.ball.vel * drag;
        let speed = self.ball.vel.length();
        if speed > MAX_BALL_SPEED {
            self.ball.vel = self.ball.vel * (MAX_BALL_SPEED / speed);
        }
        self.ball.pos = self.ball.pos + self.ball.vel * h;

        self.collide_walls(events);
        self.collide_flipper(self.table.left_flipper);
        self.collide_flipper(self.table.right_flipper);
        self.collide_bumpers(events);
        self.collide_targets(events);
        self.collide_posts();
        self.check_sensors(events);
        if self.phase != Phase::Playing {
            return;
        }
        // Weak launch fell back: re-seat on the plunger.
        if self.second.is_none()
            && !self.stepping_second
            && self.ball.pos.x > 0.885
            && self.ball.pos.y > 1.40
            && self.ball.vel.length() < 0.25
        {
            self.ball.pos = self.table.plunger_pos;
            self.ball.vel = Vec2::default();
            self.phase = Phase::AwaitingLaunch;
            events.push(Event::BallReady { balls_left: self.balls_left });
            return;
        }
        if self.ball.pos.y > self.table.drain_y
            || self.ball.pos.x < -0.05
            || self.ball.pos.x > self.table.width + 0.05
        {
            self.drain(events);
        }
    }

    fn drain(&mut self, events: &mut Vec<Event>) {
        if self.second.is_some() || self.stepping_second {
            // One of two balls drained: multiball ends, play goes on.
            if self.stepping_second {
                self.second = None;
                self.second_drained = true;
            } else if let Some((ball, mode)) = self.second.take() {
                self.ball = ball;
                self.mode = mode;
            }
            events.push(Event::Drain { balls_left: self.balls_left });
            return;
        }
        if self.time < self.ball_save_until && !self.tilted {
            // Ball-save: relaunch free, multiplier kept, once per launch.
            self.ball_save_until = 0.0;
            self.ball.pos = self.table.plunger_pos;
            self.ball.vel = Vec2::new(0.0, -3.0);
            self.mode = BallMode::Free;
            events.push(Event::BallSaved);
            return;
        }
        // End-of-ball bonus pool, then it resets (measured 2026-12-19).
        let pool = self.bonus_pool;
        events.push(Event::Bonus { points: pool });
        self.add_score(pool, events);
        self.bonus_pool = BONUS_POOL_START;
        self.tilted = false;
        self.tilt_meter = 0.0;
        self.multiplier = 1;
        self.multiplier_level = 0;
        self.mode = BallMode::Free;
        if self.balls_left > 1 {
            self.balls_left -= 1;
            events.push(Event::Drain { balls_left: self.balls_left });
            self.ball.pos = self.table.plunger_pos;
            self.ball.vel = Vec2::default();
            self.phase = Phase::AwaitingLaunch;
            events.push(Event::BallReady { balls_left: self.balls_left });
        } else {
            self.balls_left = 0;
            events.push(Event::Drain { balls_left: 0 });
            self.phase = Phase::GameOver;
            events.push(Event::GameOver { score: self.score });
        }
    }

    fn add_score(&mut self, base: u64, events: &mut Vec<Event>) {
        if self.tilted || base == 0 {
            return;
        }
        let points = base * u64::from(self.multiplier);
        self.total_scored += points;
        self.score = (self.score + points) % SCORE_ROLLOVER;
        // Jackpot and bonus pool grow with every point marked.
        self.jackpot = (self.jackpot + points).min(JACKPOT_CAP);
        self.bonus_pool = (self.bonus_pool + points).min(JACKPOT_CAP);
        events.push(Event::Score { points, total: self.score });
        while self.total_scored >= self.extra_ball_next {
            self.extra_ball_next += EXTRA_BALL_STEP;
            self.balls_left += 1;
            events.push(Event::ExtraBall { balls_left: self.balls_left });
        }
    }

    fn collect_jackpot(&mut self, events: &mut Vec<Event>) {
        let points = self.jackpot;
        events.push(Event::Jackpot { points });
        self.add_score(points, events);
        self.jackpot = JACKPOT_START;
    }

    fn complete_mission(&mut self, events: &mut Vec<Event>) {
        let mission = self.mission;
        let base = mission_complete_points(self.mission_name());
        let bonus = base * u64::from(self.multiplier);
        events.push(Event::MissionComplete { mission, bonus });
        self.add_score(base, events);
        self.missions_completed += 1;
        self.multiplier_level = (self.multiplier_level + 1).min(MULTIPLIERS.len() - 1);
        self.multiplier = MULTIPLIERS[self.multiplier_level];
        if self.missions_completed % 3 == 0 && self.second.is_none() && self.phase == Phase::Playing {
            // Every third mission: multiball. The second ball launches
            // from the plunger; ramp and targets pay the jackpot.
            self.second = Some((
                Ball { pos: self.table.plunger_pos, vel: Vec2::new(0.0, -3.2), radius: BALL_RADIUS },
                BallMode::Free,
            ));
            events.push(Event::Multiball);
        }
        if self.missions_completed % 2 == 0 {
            if let Some(next) = self.rank.next() {
                self.rank = next;
                events.push(Event::RankUp { rank: next });
            }
        }
        self.mission_index = (self.mission_index + 1) % NAMED_MISSIONS.len();
        self.mission = NAMED_MISSIONS[self.mission_index].1;
        self.mission_progress = 0;
        match self.mission {
            Mission::LightBumpers => {
                for bumper in &mut self.table.bumpers {
                    bumper.lit = false;
                }
            }
            Mission::HitTargets => {
                for target in &mut self.table.targets {
                    target.lit = false;
                }
            }
            _ => {}
        }
        events.push(Event::MissionStarted { mission: self.mission });
        self.mission_accepted = true;
        let accept = mission_accept_points(self.mission_index);
        self.add_score(accept, events);
    }

    /// Closest point on segment `a`-`b` to `p`, and the distance to it.
    fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
        let ab = b - a;
        let len2 = ab.dot(ab);
        let t = if len2 > 1e-12 {
            ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let closest = a + ab * t;
        (closest, (p - closest).length())
    }

    /// Push the ball out of a capsule (segment + radius) and reflect its
    /// velocity relative to a surface moving at `surface_vel`.
    /// Returns the contact normal if there was contact.
    fn collide_capsule(
        &mut self,
        a: Vec2,
        b: Vec2,
        capsule_radius: f32,
        restitution: f32,
        surface_vel: Vec2,
    ) -> Option<Vec2> {
        let (closest, dist) = Self::closest_on_segment(self.ball.pos, a, b);
        let min_dist = self.ball.radius + capsule_radius;
        if dist >= min_dist {
            return None;
        }
        let normal = if dist > 1e-9 {
            (self.ball.pos - closest) * (1.0 / dist)
        } else {
            (b - a).perp().normalized()
        };
        self.ball.pos = closest + normal * min_dist;
        let relative = self.ball.vel - surface_vel;
        let vn = relative.dot(normal);
        if vn < 0.0 {
            let reflected = relative - normal * ((1.0 + restitution) * vn);
            // Small tangential friction so guides/flippers feel like felt,
            // not ice.
            let tangent = reflected - normal * reflected.dot(normal);
            self.ball.vel = reflected - tangent * 0.02 + surface_vel;
        }
        Some(normal)
    }

    fn collide_walls(&mut self, events: &mut Vec<Event>) {
        // Index loop: collision mutates the ball, segments are copied out.
        for i in 0..self.table.walls.len() {
            let segment = self.table.walls[i];
            if segment.kind == WallKind::OneWayGate && self.ball.vel.y <= 0.0 {
                continue;
            }
            let contact = self.collide_capsule(
                segment.a,
                segment.b,
                0.0,
                segment.restitution,
                Vec2::default(),
            );
            if let (Some(normal), WallKind::Slingshot(index)) = (contact, segment.kind) {
                if index < self.slingshot_cooldowns.len()
                    && self.slingshot_cooldowns[index] <= 0.0
                {
                    self.slingshot_cooldowns[index] = 0.15;
                    self.ball.vel = self.ball.vel + normal * 1.0;
                    events.push(Event::SlingshotHit { index });
                    self.add_score(50, events);
                }
            }
        }
    }

    fn collide_flipper(&mut self, flipper: Flipper) {
        let tip = flipper.tip();
        // Surface velocity at the contact point: omega x r. The world
        // angular velocity flips sign for the mirrored right flipper.
        let (closest, _) = Self::closest_on_segment(self.ball.pos, flipper.pivot, tip);
        let omega = match flipper.side {
            Side::Left => flipper.angular_velocity,
            Side::Right => -flipper.angular_velocity,
        };
        let surface_vel = (closest - flipper.pivot).perp() * omega;
        self.collide_capsule(flipper.pivot, tip, FLIPPER_RADIUS, 0.35, surface_vel);
    }

    /// Circle-vs-circle: push out, reflect, and guarantee a minimum
    /// outgoing speed along the normal (the "kick"). Returns true on contact.
    fn collide_circle(&mut self, centre: Vec2, radius: f32, kick: f32) -> bool {
        let delta = self.ball.pos - centre;
        let dist = delta.length();
        let min_dist = self.ball.radius + radius;
        if dist >= min_dist {
            return false;
        }
        let normal = if dist > 1e-9 { delta * (1.0 / dist) } else { Vec2::new(0.0, -1.0) };
        self.ball.pos = centre + normal * min_dist;
        let vn = self.ball.vel.dot(normal);
        if vn < 0.0 {
            self.ball.vel = self.ball.vel - normal * (1.2 * vn);
        }
        let outgoing = self.ball.vel.dot(normal);
        if outgoing < kick {
            self.ball.vel = self.ball.vel + normal * (kick - outgoing);
        }
        true
    }

    fn collide_bumpers(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.table.bumpers.len() {
            let bumper = self.table.bumpers[i];
            if self.collide_circle(bumper.pos, bumper.radius, 1.15)
                && self.table.bumpers[i].cooldown <= 0.0
            {
                self.table.bumpers[i].cooldown = 0.10;
                self.table.bumpers[i].lit = true;
                events.push(Event::BumperHit { index: i });
                self.add_score(100, events);
                if self.mission == Mission::LightBumpers
                    && self.table.bumpers.iter().all(|b| b.lit)
                {
                    self.complete_mission(events);
                }
            }
        }
    }

    fn collide_targets(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.table.targets.len() {
            let target = self.table.targets[i];
            if self.collide_circle(target.pos, target.radius, 0.7)
                && self.table.targets[i].cooldown <= 0.0
            {
                self.table.targets[i].cooldown = 0.20;
                self.table.targets[i].lit = true;
                events.push(Event::TargetHit { index: i });
                self.add_score(500, events);
                if self.second.is_some() || self.stepping_second {
                    self.collect_jackpot(events);
                }
                if self.mission == Mission::HitTargets
                    && self.table.targets.iter().all(|t| t.lit)
                {
                    self.complete_mission(events);
                }
            }
        }
    }

    fn collide_posts(&mut self) {
        for i in 0..self.table.posts.len() {
            let post = self.table.posts[i];
            self.collide_circle(post, POST_RADIUS, 0.0);
        }
    }

    fn check_sensors(&mut self, events: &mut Vec<Event>) {
        for i in 0..self.table.sensors.len() {
            let sensor = self.table.sensors[i];
            if sensor.cooldown > 0.0
                || (self.ball.pos - sensor.pos).length() > sensor.radius + self.ball.radius
            {
                continue;
            }
            match sensor.kind {
                SensorKind::Orbit => {
                    self.table.sensors[i].cooldown = 1.0;
                    events.push(Event::Orbit);
                    self.add_score(250, events);
                    if self.mission == Mission::Orbit {
                        self.mission_progress += 1;
                        if self.mission_progress >= 2 {
                            self.complete_mission(events);
                        }
                    }
                }
                SensorKind::RampEntrance => {
                    // Only a real shot up the ramp is captured; a slow ball
                    // rolling past the entrance stays on the playfield.
                    if self.ball.vel.y < -0.3
                        && self.ball.vel.length() > 0.85
                        && self.table.ramp_path.len() >= 2
                    {
                        self.table.sensors[i].cooldown = 1.5;
                        self.mode = BallMode::Rail { distance: 0.0 };
                        self.ball.pos = self.table.ramp_path[0];
                        events.push(Event::RampEntered);
                        self.add_score(1_000, events);
                        if self.second.is_some() || self.stepping_second {
                            self.collect_jackpot(events);
                        }
                        if self.mission == Mission::LaunchRamp {
                            self.complete_mission(events);
                        }
                    }
                }
            }
        }
    }

    fn advance_rail(&mut self, distance: f32, events: &mut Vec<Event>) {
        let path = &self.table.ramp_path;
        let mut remaining = distance;
        for pair in path.windows(2) {
            let segment_len = (pair[1] - pair[0]).length();
            if remaining <= segment_len {
                let dir = (pair[1] - pair[0]).normalized();
                self.ball.pos = pair[0] + dir * remaining;
                self.ball.vel = dir * RAIL_SPEED;
                self.mode = BallMode::Rail { distance };
                return;
            }
            remaining -= segment_len;
        }
        // End of the rail: drop back onto the playfield.
        self.mode = BallMode::Free;
        if let Some(exit) = path.last() {
            self.ball.pos = *exit;
        }
        self.ball.vel = Vec2::new(-0.1, 0.9);
        events.push(Event::RampExited);
    }

    /// Paint a schematic of the table into a `0xAARRGGBB` pixel buffer
    /// (`width` x `height`, row-major) — original code-drawn art, enough to
    /// play and to judge the layout; score/rank text is the host's overlay.
    pub fn paint(&self, pixels: &mut [u32], width: i32, height: i32) {
        if width <= 0 || height <= 0 || pixels.len() < (width * height) as usize {
            return;
        }
        const BG: u32 = 0xFF10_1E3C;
        const WALL: u32 = 0xFFC0_C8D8;
        const GATE: u32 = 0xFF70_90B0;
        const SLING: u32 = 0xFFE0_8040;
        const RAMP: u32 = 0xFF70_50A0;
        const BUMPER_OFF: u32 = 0xFF30_60A0;
        const BUMPER_ON: u32 = 0xFF40_C8FF;
        const TARGET_OFF: u32 = 0xFF80_3030;
        const TARGET_ON: u32 = 0xFFFF_4040;
        const FLIPPER: u32 = 0xFFFF_C040;
        const BALL_EDGE: u32 = 0xFF80_8080;
        const BALL: u32 = 0xFFFF_FFFF;
        for pixel in pixels.iter_mut().take((width * height) as usize) {
            *pixel = BG;
        }
        let scale = (width as f32 / self.table.width).min(height as f32 / self.table.height);
        let ox = (width as f32 - self.table.width * scale) / 2.0;
        let oy = (height as f32 - self.table.height * scale) / 2.0;
        let to_px = |p: Vec2| (ox + p.x * scale, oy + p.y * scale);

        let disc = |pixels: &mut [u32], centre: Vec2, radius: f32, color: u32| {
            let (cx, cy) = to_px(centre);
            let r = (radius * scale).max(1.0);
            let (x0, x1) = ((cx - r) as i32, (cx + r) as i32);
            let (y0, y1) = ((cy - r) as i32, (cy + r) as i32);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if dx * dx + dy * dy <= r * r
                        && x >= 0
                        && y >= 0
                        && x < width
                        && y < height
                    {
                        pixels[(y * width + x) as usize] = color;
                    }
                }
            }
        };
        let thick_line =
            |pixels: &mut [u32], a: Vec2, b: Vec2, radius: f32, color: u32| {
                let steps = (((b - a).length() * scale) as i32).max(1);
                for i in 0..=steps {
                    let p = a + (b - a) * (i as f32 / steps as f32);
                    disc(pixels, p, radius, color);
                }
            };

        // Ramp rail under everything else, then walls/guides/slingshots.
        for pair in self.table.ramp_path.windows(2) {
            thick_line(pixels, pair[0], pair[1], 0.012, RAMP);
        }
        for segment in &self.table.walls {
            let color = match segment.kind {
                WallKind::Wall => WALL,
                WallKind::Slingshot(_) => SLING,
                WallKind::OneWayGate => GATE,
            };
            thick_line(pixels, segment.a, segment.b, 0.006, color);
        }
        for post in &self.table.posts {
            disc(pixels, *post, POST_RADIUS, WALL);
        }
        for bumper in &self.table.bumpers {
            disc(
                pixels,
                bumper.pos,
                bumper.radius,
                if bumper.lit { BUMPER_ON } else { BUMPER_OFF },
            );
            disc(pixels, bumper.pos, bumper.radius * 0.45, BALL);
        }
        for target in &self.table.targets {
            disc(
                pixels,
                target.pos,
                target.radius,
                if target.lit { TARGET_ON } else { TARGET_OFF },
            );
        }
        for flipper in [self.table.left_flipper, self.table.right_flipper] {
            thick_line(pixels, flipper.pivot, flipper.tip(), FLIPPER_RADIUS, FLIPPER);
        }
        // Plunger below the seated ball / at the lane floor.
        let plunger_top = Vec2::new(self.table.plunger_pos.x, self.table.plunger_pos.y + 0.03);
        thick_line(
            pixels,
            plunger_top,
            Vec2::new(plunger_top.x, plunger_top.y + 0.05),
            0.010,
            SLING,
        );
        if let Some((second, _)) = self.second {
            disc(pixels, second.pos, second.radius, BALL_EDGE);
            disc(pixels, second.pos, second.radius * 0.8, BALL);
        }
        disc(pixels, self.ball.pos, self.ball.radius, BALL_EDGE);
        disc(pixels, self.ball.pos, self.ball.radius * 0.8, BALL);
    }
}

// ---------------------------------------------------------------------------
// Optional detection of a copy the user already installed (pure, read-only).
// Nothing here downloads or embeds anything: the host lists paths that
// exist on the user's machine and this decides which one may be launched.
// ---------------------------------------------------------------------------

/// Typical locations a host may probe for an installed original. The host
/// owns all disk access; these are only candidates to check.
pub const TYPICAL_PINBALL_PATHS: &[&str] = &[
    r"C:\Program Files\Windows NT\Pinball\pinball.exe",
    r"C:\Program Files (x86)\Windows NT\Pinball\pinball.exe",
    r"C:\Program Files\Microsoft Games\Pinball\pinball.exe",
    r"C:\Program Files (x86)\Microsoft Games\Pinball\pinball.exe",
];

/// How strongly a found path matches an installed 3D Pinball.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinballMatch {
    /// `pinball.exe` inside a folder whose name mentions Pinball.
    Folder,
    /// The classic `...\Windows NT\Pinball\pinball.exe` layout.
    WindowsNtLayout,
}

/// A detected installed copy: the host's original path, ready to launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedPinball {
    pub launch_path: String,
    pub strength: PinballMatch,
}

fn normalize_path(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"').trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut last_was_slash = false;
    for ch in trimmed.chars() {
        let ch = if ch == '\\' { '/' } else { ch };
        if ch == '/' {
            if last_was_slash {
                continue;
            }
            last_was_slash = true;
        } else {
            last_was_slash = false;
        }
        out.extend(ch.to_lowercase());
    }
    out.strip_suffix('/').map(str::to_string).unwrap_or(out)
}

/// Pick the best installed-copy candidate from paths the host says exist.
/// A bare `pinball.exe` in an unrelated folder is not offered (too easy to
/// be something else); ties go to the shorter, then lexicographically
/// smaller path, so the choice is stable whatever order the host used.
pub fn detect_installed_pinball(existing_paths: &[&str]) -> Option<DetectedPinball> {
    let mut best: Option<(PinballMatch, usize, String)> = None;
    for (i, path) in existing_paths.iter().enumerate() {
        let normalized = normalize_path(path);
        let parts: Vec<&str> = normalized.split('/').filter(|c| !c.is_empty()).collect();
        let Some((exe, dirs)) = parts.split_last() else { continue };
        if *exe != "pinball.exe" {
            continue;
        }
        let Some(parent) = dirs.last() else { continue };
        if !parent.contains("pinball") {
            continue;
        }
        let strength = if dirs.windows(2).any(|w| w == ["windows nt", "pinball"]) {
            PinballMatch::WindowsNtLayout
        } else {
            PinballMatch::Folder
        };
        let better = match &best {
            None => true,
            Some((best_strength, _, best_normalized)) => {
                strength > *best_strength
                    || (strength == *best_strength
                        && (normalized.len(), &normalized)
                            < (best_normalized.len(), best_normalized))
            }
        };
        if better {
            best = Some((strength, i, normalized));
        }
    }
    best.map(|(strength, i, _)| DetectedPinball {
        launch_path: existing_paths[i].to_string(),
        strength,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_n(game: &mut Game, frames: usize, input: Input) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..frames {
            events.extend(game.step(1.0 / 60.0, input));
        }
        events
    }

    #[test]
    fn table_is_the_documented_minimal_layout() {
        let table = Table::space_cadet();
        assert_eq!(table.bumpers.len(), 3);
        assert_eq!(table.targets.len(), 3);
        assert!(table.walls.len() > 20);
        assert!(table.ramp_path.len() >= 2);
        assert!(table
            .walls
            .iter()
            .any(|w| matches!(w.kind, WallKind::Slingshot(0))));
        assert!(table
            .walls
            .iter()
            .any(|w| matches!(w.kind, WallKind::OneWayGate)));
        for bumper in &table.bumpers {
            assert!(bumper.pos.x > 0.0 && bumper.pos.x < 0.88);
            assert!(bumper.pos.y > 0.0 && bumper.pos.y < TABLE_HEIGHT);
        }
    }

    #[test]
    fn gravity_accelerates_the_ball_down_the_table() {
        let mut game = Game::new(Table::empty());
        game.place_ball(Vec2::new(0.5, 0.2), Vec2::default());
        step_n(&mut game, 30, Input::default()); // 0.5 s
        let ball = game.ball();
        assert!(ball.vel.y > 0.7, "vy should approach g*t=0.85, got {}", ball.vel.y);
        assert!(ball.pos.y > 0.35, "ball should have fallen, y={}", ball.pos.y);
        assert!((ball.pos.x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn wall_collision_reflects_the_ball() {
        let mut table = Table::empty();
        table.walls.push(Segment::wall(Vec2::new(0.1, 1.0), Vec2::new(0.9, 1.0)));
        let mut game = Game::new(table);
        game.place_ball(Vec2::new(0.5, 0.9), Vec2::new(0.0, 1.0));
        let mut bounced = false;
        for _ in 0..60 {
            game.step(1.0 / 60.0, Input::default());
            if game.ball().vel.y < -0.2 {
                bounced = true;
                break;
            }
        }
        assert!(bounced, "ball should bounce up off the floor segment");
        assert!(game.ball().pos.y <= 1.0 - BALL_RADIUS + 1e-4);
    }

    #[test]
    fn fast_ball_does_not_tunnel_through_a_wall() {
        let mut table = Table::empty();
        table.gravity = 0.0;
        table.walls.push(Segment::wall(Vec2::new(0.5, 0.2), Vec2::new(0.5, 1.4)));
        let mut game = Game::new(table);
        // 8 u/s at 60 fps moves 0.133 per frame: 7 ball radii. Without
        // substeps this jumps clean over the wall.
        game.place_ball(Vec2::new(0.40, 0.8), Vec2::new(8.0, 0.0));
        step_n(&mut game, 10, Input::default());
        assert!(game.ball().pos.x < 0.5, "ball tunnelled: x={}", game.ball().pos.x);
        assert!(game.ball().vel.x < 0.0, "ball should have reflected");
    }

    #[test]
    fn bumper_scores_and_kicks_the_ball_away() {
        let mut game = Game::new_cadet();
        let bumper = game.table().bumpers[1].pos;
        game.place_ball(
            Vec2::new(bumper.x, bumper.y - 0.10),
            Vec2::new(0.0, 0.5),
        );
        let events = step_n(&mut game, 30, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::BumperHit { .. })));
        assert!(game.score() >= 100);
        assert!(game.table().bumpers.iter().any(|b| b.lit));
    }

    #[test]
    fn pressed_flipper_accelerates_the_ball_upwards() {
        let mut game = Game::new_cadet();
        // Rest the ball on the left flipper, then flip.
        let flipper = game.table().left_flipper;
        let mid = flipper.pivot + flipper.direction() * (flipper.length * 0.5);
        let normal = Vec2::new(flipper.angle.sin(), -flipper.angle.cos());
        game.place_ball(mid + normal * (BALL_RADIUS + FLIPPER_RADIUS + 0.001), Vec2::default());
        let mut best_vy = 0.0f32;
        for _ in 0..20 {
            game.step(1.0 / 60.0, Input { left: true, ..Input::default() });
            best_vy = best_vy.min(game.ball().vel.y);
        }
        assert!(best_vy < -0.6, "flipper should shoot the ball up, best vy={best_vy}");
    }

    #[test]
    fn plunger_launches_into_the_playfield_and_weak_launch_reseats() {
        let mut game = Game::new_cadet();
        assert_eq!(game.phase(), Phase::AwaitingLaunch);
        let events = game.launch(1.0);
        assert!(matches!(events[0], Event::Launched { .. }));
        let mut entered_playfield = false;
        for _ in 0..240 {
            game.step(1.0 / 60.0, Input::default());
            if game.ball().pos.x < 0.86 && game.ball().pos.y < 0.6 {
                entered_playfield = true;
                break;
            }
        }
        assert!(entered_playfield, "full launch should reach the playfield");

        // Hold-and-release through Input, with a charge too weak to leave
        // the lane: the ball falls back and re-seats.
        let mut game = Game::new_cadet();
        game.step(1.0 / 60.0, Input { plunger_charge: 0.05, ..Input::default() });
        let events = game.step(1.0 / 60.0, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::Launched { .. })));
        step_n(&mut game, 300, Input::default());
        assert_eq!(game.phase(), Phase::AwaitingLaunch);
        assert_eq!(game.balls_left(), BALLS_PER_GAME);
    }

    #[test]
    fn drain_consumes_balls_and_ends_the_game() {
        let mut game = Game::new_cadet();
        for expected_left in [2, 1, 0] {
            game.launch(1.0);
            // Past the ball-save window, and no extra ball from the
            // mission-accept/bonus points: this test is the plain drain.
            game.ball_save_until = 0.0;
            game.extra_ball_next = u64::MAX;
            game.place_ball(Vec2::new(0.46, 1.58), Vec2::new(0.0, 1.0));
            let events = step_n(&mut game, 30, Input::default());
            assert!(
                events.iter().any(|e| matches!(e, Event::Drain { .. })),
                "expected a drain"
            );
            assert_eq!(game.balls_left(), expected_left);
        }
        assert_eq!(game.phase(), Phase::GameOver);
    }

    #[test]
    fn three_quick_nudges_tilt_and_kill_the_flippers_until_drain() {
        let mut game = Game::new_cadet();
        game.place_ball(Vec2::new(0.46, 0.8), Vec2::default());
        let mut events = Vec::new();
        for _ in 0..3 {
            events.extend(game.step(
                1.0 / 60.0,
                Input { nudge: Nudge::Left, ..Input::default() },
            ));
        }
        assert!(events.iter().any(|e| matches!(e, Event::Tilt)));
        assert!(game.tilted());
        step_n(&mut game, 30, Input { left: true, right: true, ..Input::default() });
        assert!(
            (game.table().left_flipper.angle - FLIPPER_REST_ANGLE).abs() < 1e-6,
            "tilted flipper must not move"
        );
        // Drain clears the tilt for the next ball.
        game.place_ball(Vec2::new(0.46, 1.58), Vec2::new(0.0, 1.0));
        step_n(&mut game, 30, Input::default());
        assert!(!game.tilted());
        assert_eq!(game.phase(), Phase::AwaitingLaunch);
    }

    #[test]
    fn ramp_shot_completes_the_first_mission_and_rides_the_rail() {
        let mut game = Game::new_cadet();
        game.mission_index = 1;
        game.mission = Mission::LaunchRamp;
        assert_eq!(game.mission(), Mission::LaunchRamp);
        let entrance = game.table().ramp_path[0];
        game.place_ball(entrance, Vec2::new(0.0, -1.5));
        let events = step_n(&mut game, 10, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::RampEntered)));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::MissionComplete { mission: Mission::LaunchRamp, .. }
        )));
        // Next in the original's order: Re-Entry Training (Orbit), and
        // the field multiplier levels are 1/1/2/3/5/10, so one
        // completion still pays x1 (measured 2026-12-19).
        assert_eq!(game.mission_name(), "Re-Entry Training");
        assert_eq!(game.mission(), Mission::Orbit);
        assert_eq!(game.multiplier(), 1);
        // Ride the rail to its exit and drop back into play.
        let mut exited = false;
        for _ in 0..600 {
            let events = game.step(1.0 / 60.0, Input::default());
            if events.iter().any(|e| matches!(e, Event::RampExited)) {
                exited = true;
                break;
            }
        }
        assert!(exited, "ball should leave the rail");
        assert!(!game.on_ramp());
    }

    #[test]
    fn named_missions_multiplier_ladder_ball_save_and_multiball() {
        let mut game = Game::new_cadet();
        assert_eq!(game.mission_name(), "Target Practice");
        assert_eq!(NAMED_MISSIONS.len(), 17);
        // Measured accept/complete tables (2026-12-19).
        assert_eq!([0, 3, 4, 12, 13, 16].map(mission_accept_points), [10_000, 10_000, 20_000, 20_000, 30_000, 30_000]);
        assert_eq!(mission_complete_points("Target Practice"), 500_000);
        assert_eq!(mission_complete_points("Science"), 750_000);
        assert_eq!(mission_complete_points("Black Hole"), 1_000_000);
        assert_eq!(mission_complete_points("Recon"), 1_250_000);
        assert_eq!(mission_complete_points("Secret"), 1_500_000);
        assert_eq!(mission_complete_points("Cosmic Plague"), 1_750_000);
        assert_eq!(mission_complete_points("Maelstrom"), 5_000_000);
        assert_eq!(MULTIPLIERS, [1, 1, 2, 3, 5, 10]);
        assert_eq!(Rank::Captain.next(), Some(Rank::LtCommander));
        assert_eq!(Rank::LtCommander.name(), "Lt Commander");
        // Ball-save: drain inside the window relaunches free.
        game.launch(1.0);
        assert!(game.ball_save_active());
        game.ball.pos = Vec2::new(0.46, 1.58);
        game.ball.vel = Vec2::new(0.0, 1.0);
        let events = step_n(&mut game, 30, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::BallSaved)));
        assert_eq!(game.balls_left(), BALLS_PER_GAME);
        // Multiplier ladder 1-2-3-5-10 through mission completions;
        // the third completion starts multiball.
        let mut game = Game::new_cadet();
        game.launch(1.0);
        let mut seen = Vec::new();
        for _ in 0..4 {
            let mut events = Vec::new();
            game.complete_mission(&mut events);
            seen.push(game.multiplier());
        }
        assert_eq!(seen, vec![1, 2, 3, 5], "field multiplier levels 1/1/2/3/5/10");
        assert!(game.multiball());
        assert_eq!(game.mission_name(), "Stray Comet");
        // Jackpot: a target during multiball pays it.
        let target = game.table().targets[0].pos;
        game.place_ball(Vec2::new(target.x, target.y - 0.08), Vec2::new(0.0, 0.6));
        let events = step_n(&mut game, 30, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::Jackpot { .. })));
        // One ball drains: multiball ends, no ball is lost.
        let left = game.balls_left();
        game.ball.pos = Vec2::new(0.46, 1.58);
        game.ball.vel = Vec2::new(0.0, 1.0);
        step_n(&mut game, 30, Input::default());
        assert!(!game.multiball());
        assert_eq!(game.balls_left(), left);
        assert_eq!(game.phase(), Phase::Playing);
    }

    #[test]
    fn extra_ball_is_awarded_at_the_score_threshold() {
        let mut game = Game::new_cadet();
        game.score = EXTRA_BALL_STEP - 50;
        game.total_scored = EXTRA_BALL_STEP - 50;
        let bumper = game.table().bumpers[0].pos;
        game.place_ball(Vec2::new(bumper.x, bumper.y - 0.10), Vec2::new(0.0, 0.5));
        let events = step_n(&mut game, 30, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::ExtraBall { .. })));
        assert_eq!(game.balls_left(), BALLS_PER_GAME + 1);
    }

    #[test]
    fn same_input_reproduces_the_same_state() {
        let run = || {
            let mut game = Game::new_cadet();
            game.launch(0.85);
            for frame in 0..900 {
                let input = Input {
                    left: frame % 90 < 12,
                    right: frame % 70 < 12,
                    plunger_charge: 0.0,
                    nudge: if frame == 300 { Nudge::Up } else { Nudge::None },
                };
                game.step(1.0 / 60.0, input);
                if game.phase() == Phase::AwaitingLaunch {
                    game.launch(0.7);
                }
            }
            (
                game.ball().pos.x.to_bits(),
                game.ball().pos.y.to_bits(),
                game.ball().vel.x.to_bits(),
                game.ball().vel.y.to_bits(),
                game.score(),
                game.balls_left(),
            )
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn paint_draws_the_table_and_the_ball() {
        let game = Game::new_cadet();
        let (w, h) = (200, 320);
        let mut pixels = vec![0u32; (w * h) as usize];
        game.paint(&mut pixels, w, h);
        let distinct: std::collections::HashSet<u32> = pixels.iter().copied().collect();
        assert!(distinct.len() > 5, "schematic should use several colours");
        // Ball seated on the plunger: near-white pixel at its centre.
        let scale = (w as f32).min(h as f32 / TABLE_HEIGHT);
        let bx = (game.ball().pos.x * scale) as i32;
        let by = (game.ball().pos.y * scale) as i32;
        assert_eq!(pixels[(by * w + bx) as usize], 0xFFFF_FFFF);
    }

    #[test]
    fn detection_prefers_the_windows_nt_layout_and_ignores_strangers() {
        let found = detect_installed_pinball(&[
            r"D:\Games\3D Pinball\pinball.exe",
            r"C:\Program Files (x86)\Windows NT\Pinball\PINBALL.EXE",
            r"C:\Windows\System32\pinball.exe",
            r"C:\Program Files\Windows NT\Pinball\readme.txt",
        ])
        .expect("should detect");
        assert_eq!(found.strength, PinballMatch::WindowsNtLayout);
        assert!(found.launch_path.contains("Windows NT"));

        assert!(detect_installed_pinball(&[]).is_none());
        assert!(detect_installed_pinball(&[r"C:\random\pinball.exe"]).is_none());
        let folder_only =
            detect_installed_pinball(&[r"E:/backup/Space Cadet Pinball/pinball.exe"])
                .expect("folder match");
        assert_eq!(folder_only.strength, PinballMatch::Folder);
    }
}

// ---------------------------------------------------------------------------
// The window: 3D Pinball as a program of the classic looks. It steps the
// physics on the host's clock, paints the table with `Game::paint` and
// overlays the score, rank and mission. Held keys (flippers, plunger) are
// told to it by the host each tick (`set_held`): the shared window host
// reports key presses, not releases, so the Windows host polls the keys
// itself, as the bar already does elsewhere. Sounds are our own soft
// synthesized tones. The host is `programs/pinball`.
// ---------------------------------------------------------------------------

pub mod window {
    use super::{Event as GameEvent, Game, Input, Nudge, Phase};
    use crate::fb::{Framebuffer, Icon, Rect};
    use crate::kit::{self, Button, Effect, Form, Key, Mods, Press};
    use crate::paint::{Mark, Menu, MenuEntry};
    use crate::text::Fonts;
    use crate::theme::{Era, Theme, rgb};
    use crate::window::{self, ButtonLook, Frame, TitleButton, TitleLook};

    pub const TITLE: &str = "3D Pinball: Space Cadet";
    pub const MENUS: [&str; 2] = ["&Game", "&Help"];

    /// The table at 300×480 (its 1:1.6 shape), status line under it.
    const BOARD: Rect = Rect::new(window::FRAME, window::CLIENT_Y_WITH_MENU, 300, 480);
    const STATUS_H: i32 = 18;
    pub const SIZE: (i32, i32) = (BOARD.w + 2 * window::FRAME, BOARD.bottom() + STATUS_H + window::FRAME);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Command {
        NewGame,
        Pause,
        HighScores,
        Sound,
        Exit,
        HelpTopics,
        About,
    }

    impl Command {
        fn label(self) -> &'static str {
            match self {
                Self::NewGame => "&New Game\tF2",
                Self::Pause => "&Pause\tP",
                Self::HighScores => "&High Scores...",
                Self::Sound => "&Sound",
                Self::Exit => "E&xit",
                Self::HelpTopics => "&Help Topics\tF1",
                Self::About => "&About 3D Pinball",
            }
        }
    }

    const GAME_MENU: &[Option<Command>] = &[
        Some(Command::NewGame),
        Some(Command::Pause),
        None,
        Some(Command::HighScores),
        Some(Command::Sound),
        None,
        Some(Command::Exit),
    ];
    const HELP_MENU: &[Option<Command>] = &[Some(Command::HelpTopics), None, Some(Command::About)];

    fn entries(menu: usize) -> &'static [Option<Command>] {
        match menu {
            0 => GAME_MENU,
            1 => HELP_MENU,
            _ => &[],
        }
    }

    pub fn command_at(menu: usize, row: usize) -> Option<Command> {
        entries(menu).get(row).copied().flatten()
    }

    /// Short, soft synthesized tones of our own; the host plays them.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Cue {
        Launch,
        Bumper,
        Slingshot,
        Target,
        Mission,
        Drain,
        Tilt,
        GameOver,
    }

    impl Cue {
        pub fn wave(self) -> &'static [u8] {
            static LAUNCH: [u8; 44 + 4410] = melody(&[(392, 60), (587, 60), (880, 80)]);
            static BUMPER: [u8; 44 + 1323] = melody(&[(988, 60)]);
            static SLINGSHOT: [u8; 44 + 1323] = melody(&[(740, 60)]);
            static TARGET: [u8; 44 + 1764] = melody(&[(1175, 80)]);
            static MISSION: [u8; 44 + 6615] = melody(&[(659, 80), (784, 80), (988, 140)]);
            static DRAIN: [u8; 44 + 6615] = melody(&[(587, 90), (440, 90), (330, 120)]);
            static TILT: [u8; 44 + 4410] = melody(&[(220, 100), (220, 100)]);
            static GAME_OVER: [u8; 44 + 11025] = melody(&[(523, 120), (440, 120), (349, 120), (262, 140)]);
            match self {
                Self::Launch => &LAUNCH,
                Self::Bumper => &BUMPER,
                Self::Slingshot => &SLINGSHOT,
                Self::Target => &TARGET,
                Self::Mission => &MISSION,
                Self::Drain => &DRAIN,
                Self::Tilt => &TILT,
                Self::GameOver => &GAME_OVER,
            }
        }
    }

    /// A RIFF/WAVE of triangle tones at 22,050 Hz, 8-bit mono, low amplitude
    /// with a short fade on each note so nothing clicks.
    const fn melody<const N: usize>(notes: &[(u32, u32)]) -> [u8; N] {
        let mut bytes = [128u8; N];
        let rate = 22_050u32;
        let fields: &[&[u8]] = &[
            b"RIFF",
            &(N as u32 - 8).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &1u16.to_le_bytes(),
            &1u16.to_le_bytes(),
            &rate.to_le_bytes(),
            &rate.to_le_bytes(),
            &1u16.to_le_bytes(),
            &8u16.to_le_bytes(),
            b"data",
            &((N - 44) as u32).to_le_bytes(),
        ];
        let mut at = 0;
        let mut i = 0;
        while i < fields.len() {
            let mut j = 0;
            while j < fields[i].len() {
                bytes[at] = fields[i][j];
                at += 1;
                j += 1;
            }
            i += 1;
        }
        let mut sample = 0usize;
        let mut n = 0;
        while n < notes.len() {
            let (freq, ms) = notes[n];
            let count = (rate * ms / 1000) as usize;
            let mut s = 0;
            while s < count && 44 + sample < N {
                let phase = (s as u32 * freq * 1000 / rate) % 1000;
                let tri = if phase < 500 { phase as i32 * 2 - 500 } else { 1500 - phase as i32 * 2 };
                let edge = if s < count - s { s } else { count - s };
                let fade = if edge * 40 / count > 40 { 40 } else { edge * 40 / count } as i32;
                bytes[44 + sample] = (128 + tri * fade / 500) as u8;
                sample += 1;
                s += 1;
            }
            n += 1;
        }
        bytes
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Event {
        Cue(Cue),
        SettingsChanged,
    }

    /// What the program remembers between runs.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Statistics {
        pub high_score: u64,
        pub games_played: u32,
    }

    impl Statistics {
        pub fn to_text(&self) -> String {
            format!(
                "# 3D Pinball high scores.\r\nhigh_score = {}\r\ngames_played = {}\r\n",
                self.high_score, self.games_played
            )
        }
        pub fn parse(text: &str) -> Self {
            let mut stats = Self::default();
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("high_score", v) => stats.high_score = v.parse().unwrap_or(stats.high_score),
                    ("games_played", v) => stats.games_played = v.parse().unwrap_or(stats.games_played),
                    _ => {}
                }
            }
            stats
        }
    }

    /// The program's own picture: the ball over the flippers on the table.
    pub fn program_icon(size: i32) -> Icon {
        let mut fb = Framebuffer::new(32, 32, 0);
        fb.fill(Rect::new(1, 1, 30, 30), rgb(0x101e3c));
        fb.frame(Rect::new(1, 1, 30, 30), rgb(0xc0c8d8), rgb(0xc0c8d8));
        disc(&mut fb, 16, 10, 5, rgb(0x808080));
        disc(&mut fb, 16, 10, 4, rgb(0xffffff));
        // The flippers.
        for i in 0..9 {
            fb.fill(Rect::new(5 + i, 24 - i / 2, 3, 3), rgb(0xffc040));
            fb.fill(Rect::new(24 - i, 24 - i / 2, 3, 3), rgb(0xffc040));
        }
        disc(&mut fb, 8, 7, 3, rgb(0x40c8ff));
        disc(&mut fb, 24, 7, 3, rgb(0x40c8ff));
        let icon = Icon { width: 32, height: 32, pixels: fb.pixels };
        if size == 32 {
            icon
        } else if size < 32 {
            icon.downscaled(size.max(1))
        } else {
            let pixels =
                (0..size * size)
                    .map(|i| icon.pixels[((i / size) * 32 / size * 32 + (i % size) * 32 / size) as usize])
                    .collect();
            Icon { width: size, height: size, pixels }
        }
    }

    fn disc(fb: &mut Framebuffer, cx: i32, cy: i32, r: i32, color: u32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                    fb.set(x, y, color);
                }
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Part {
        Icon,
        Minimize,
        Maximize,
        Close,
        Menu(usize),
        Board,
        TitleMenu,
        KeyMenu,
        Ask(Command),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Overlay {
        Help,
        About,
        HighScores,
        GameOver,
    }

    #[derive(Clone, Debug, Default)]
    struct MenuBar {
        titles: Vec<Rect>,
        hot: Option<usize>,
        chosen: Option<usize>,
        open: bool,
        keyboard: bool,
        keys: bool,
    }

    enum MenuAction {
        Handled,
        Open(usize),
        Run(Command),
        SystemMenu,
    }

    impl MenuBar {
        fn layout(&mut self, fonts: &Fonts) {
            self.titles = window::menu_bar_layout(fonts, &MENUS);
        }
        fn title_rect(&self, menu: usize) -> Option<Rect> {
            self.titles.get(menu).copied()
        }
        fn hit(&self, x: i32, y: i32) -> Option<usize> {
            self.titles.iter().position(|r| r.contains(x, y))
        }
        fn looks(&self) -> [TitleLook; 2] {
            std::array::from_fn(|i| match (self.chosen, self.hot) {
                (Some(chosen), _) if chosen == i => TitleLook::Chosen,
                (None, Some(hot)) if hot == i => TitleLook::Hot,
                _ => TitleLook::Plain,
            })
        }
        fn show_keys(&self, era: Era) -> bool {
            era != Era::Win2000 || self.keys
        }
        fn leave(&mut self) {
            self.chosen = None;
            self.open = false;
            self.keyboard = false;
            self.keys = false;
        }
        fn show_menu(&mut self, menu: Option<usize>) {
            if let Some(i) = menu {
                self.chosen = Some(i);
                self.open = true;
            } else {
                self.leave();
            }
        }
        fn back_to_bar(&mut self, menu: usize) {
            self.chosen = Some(menu);
            self.open = false;
            self.keyboard = true;
            self.keys = true;
        }
        fn reached_by_keyboard(&mut self, keyboard: bool) {
            self.keyboard = keyboard;
            self.keys |= keyboard;
        }
        fn hover(&mut self, x: i32, y: i32, era: Era) -> bool {
            let hot = self.hit(x, y);
            std::mem::replace(&mut self.hot, hot) != hot && era == Era::Win2000
        }
        fn pointer_left(&mut self, era: Era) -> bool {
            self.hot.take().is_some() && era == Era::Win2000
        }
        fn menu_key(&mut self) {
            if self.chosen.is_some() {
                self.leave();
            } else {
                self.back_to_bar(0);
            }
        }
        fn open_by_keyboard(&mut self, menu: usize) -> MenuAction {
            self.reached_by_keyboard(true);
            MenuAction::Open(menu)
        }
        fn access(&mut self, ch: char) -> Option<MenuAction> {
            match ch.to_ascii_lowercase() {
                'g' => Some(self.open_by_keyboard(0)),
                'h' => Some(self.open_by_keyboard(1)),
                ' ' => Some(MenuAction::SystemMenu),
                _ => None,
            }
        }
        fn typed(&mut self, ch: char) -> Option<MenuAction> {
            if self.chosen.is_some() && !self.open && ch.is_ascii_alphabetic() { self.access(ch) } else { None }
        }
        fn key(&mut self, key: Key, mods: Mods) -> Option<MenuAction> {
            if self.open {
                return Some(MenuAction::Handled);
            }
            if let Some(i) = self.chosen {
                match key {
                    Key::Left | Key::Right => self.chosen = Some((i + 1) % MENUS.len()),
                    Key::Up | Key::Down | Key::Enter => return Some(self.open_by_keyboard(i)),
                    Key::Modifier => {}
                    Key::Other(vk) if (u16::from(b'A')..=u16::from(b'Z')).contains(&vk) => {}
                    _ => self.leave(),
                }
                return Some(MenuAction::Handled);
            }
            if key != Key::Modifier {
                self.keys = false;
            }
            match (key, mods.ctrl, mods.shift) {
                (Key::Other(0x70), false, false) => Some(MenuAction::Run(Command::HelpTopics)),
                (Key::Other(0x71), false, false) => Some(MenuAction::Run(Command::NewGame)),
                _ => None,
            }
        }
    }

    pub struct PinballWindow {
        pub era: Era,
        pub game: Game,
        pub stats: Statistics,
        pub sound: bool,
        pub paused: bool,
        menus: MenuBar,
        active: bool,
        pressed: Option<Part>,
        held: (bool, bool, bool),
        mouse_side: Option<bool>,
        charge: f32,
        nudge: Nudge,
        started: bool,
        recorded: bool,
        message: Option<(String, u32)>,
        overlay: Option<Overlay>,
        table_pixels: Vec<u32>,
        events: Vec<Event>,
        icon: Icon,
    }

    impl PinballWindow {
        pub fn new(era: Era, stats: Statistics, sound: bool) -> Self {
            let mut window = Self {
                era,
                game: Game::new_cadet(),
                stats,
                sound,
                paused: false,
                menus: MenuBar::default(),
                active: true,
                pressed: None,
                held: (false, false, false),
                mouse_side: None,
                charge: 0.0,
                nudge: Nudge::None,
                started: false,
                recorded: false,
                message: None,
                overlay: None,
                table_pixels: vec![0; (BOARD.w * BOARD.h) as usize],
                events: Vec::new(),
                icon: program_icon(16),
            };
            window.render();
            window
        }

        pub fn set_era(&mut self, era: Era) {
            self.era = era;
            self.menus.leave();
        }

        pub fn take_events(&mut self) -> Vec<Event> {
            std::mem::take(&mut self.events)
        }

        fn cue(&mut self, cue: Cue) {
            if self.sound {
                self.events.push(Event::Cue(cue));
            }
        }

        fn render(&mut self) {
            self.game.paint(&mut self.table_pixels, BOARD.w, BOARD.h);
        }

        pub fn settings_merged_into(&self, existing: &str) -> String {
            const OURS: [&str; 3] = ["high_score", "games_played", "sound"];
            let mut out = String::new();
            for line in existing.lines() {
                let key = line.split('=').next().map(str::trim).unwrap_or("");
                if !line.starts_with('#') && !OURS.contains(&key) && !line.trim().is_empty() {
                    out.push_str(line);
                    out.push_str("\r\n");
                }
            }
            out.push_str(&self.stats.to_text());
            out.push_str(if self.sound { "sound = on\r\n" } else { "sound = off\r\n" });
            out
        }

        pub fn apply_settings(&mut self, text: &str) {
            self.stats = Statistics::parse(text);
            for line in text.lines() {
                let Some((key, value)) = line.split_once('=') else { continue };
                match (key.trim(), value.trim()) {
                    ("sound", "off") => self.sound = false,
                    ("sound", "on") => self.sound = true,
                    _ => {}
                }
            }
        }

        fn record(&mut self) {
            if self.started && !self.recorded {
                self.stats.games_played = self.stats.games_played.saturating_add(1);
                self.stats.high_score = self.stats.high_score.max(self.game.score());
                self.recorded = true;
                self.events.push(Event::SettingsChanged);
            }
        }

        pub fn new_game(&mut self) {
            self.record();
            self.game = Game::new_cadet();
            self.paused = false;
            self.charge = 0.0;
            self.nudge = Nudge::None;
            self.started = false;
            self.recorded = false;
            self.message = None;
            self.overlay = None;
            self.render();
        }

        /// The keys held right now, as the host polls them: left flipper,
        /// right flipper, plunger.
        pub fn set_held(&mut self, left: bool, right: bool, plunger: bool) {
            self.held = (left, right, plunger);
        }

        /// Whether the host's clock needs to run.
        pub fn clock_running(&self) -> bool {
            !self.paused && self.overlay.is_none() && self.game.phase() != Phase::GameOver
        }

        fn say(&mut self, text: String) {
            self.message = Some((text, 180));
        }

        /// One host tick of `ms` milliseconds. True when the picture changed.
        pub fn tick(&mut self, ms: u32) -> bool {
            if !self.clock_running() {
                return false;
            }
            let dt = (ms as f32 / 1000.0).min(0.05);
            let (mut left, mut right, plunger) = self.held;
            match self.mouse_side {
                Some(true) => left = true,
                Some(false) => right = true,
                None => {}
            }
            // Hold Space to pull the plunger; letting go launches.
            let plunger_charge = if plunger && self.game.phase() == Phase::AwaitingLaunch {
                self.charge = (self.charge + dt / 0.9).min(1.0);
                self.charge.max(0.05)
            } else {
                0.0
            };
            let input = Input { left, right, plunger_charge, nudge: std::mem::take(&mut self.nudge) };
            let events = self.game.step(dt, input);
            if !plunger {
                self.charge = 0.0;
            }
            for event in events {
                match event {
                    GameEvent::Launched { .. } => {
                        self.started = true;
                        self.cue(Cue::Launch);
                    }
                    GameEvent::BumperHit { .. } => self.cue(Cue::Bumper),
                    GameEvent::SlingshotHit { .. } => self.cue(Cue::Slingshot),
                    GameEvent::TargetHit { .. } => self.cue(Cue::Target),
                    GameEvent::Orbit => self.say("Orbit!".to_string()),
                    GameEvent::RampEntered => self.say("Ramp!".to_string()),
                    GameEvent::MissionStarted { .. } => {
                        self.say(format!("Mission: {}", self.game.mission_name()));
                    }
                    GameEvent::MissionComplete { bonus, .. } => {
                        self.say(format!("Mission complete! +{bonus}"));
                        self.cue(Cue::Mission);
                    }
                    GameEvent::RankUp { rank } => {
                        self.say(format!("Promoted to {}!", rank.name()));
                        self.cue(Cue::Mission);
                    }
                    GameEvent::ExtraBall { .. } => {
                        self.say("Extra ball!".to_string());
                        self.cue(Cue::Mission);
                    }
                    GameEvent::TiltWarning => {
                        self.say("Careful...".to_string());
                        self.cue(Cue::Tilt);
                    }
                    GameEvent::Tilt => {
                        self.say("TILT!".to_string());
                        self.cue(Cue::Tilt);
                    }
                    GameEvent::Drain { .. } => self.cue(Cue::Drain),
                    GameEvent::BallSaved => {
                        self.say("Ball saved!".to_string());
                        self.cue(Cue::Mission);
                    }
                    GameEvent::Multiball => {
                        self.say("Multiball!".to_string());
                        self.cue(Cue::Mission);
                    }
                    GameEvent::Jackpot { points } => {
                        self.say(format!("Jackpot! +{points}"));
                        self.cue(Cue::Mission);
                    }
                    GameEvent::BallReady { balls_left } => {
                        self.say(format!("Ball {}", super::BALLS_PER_GAME + 1 - balls_left));
                    }
                    GameEvent::GameOver { score } => {
                        self.record();
                        self.overlay = Some(Overlay::GameOver);
                        self.say(format!("Game over: {score}"));
                        self.cue(Cue::GameOver);
                    }
                    GameEvent::Bonus { points } => {
                        self.say(format!("Bonus {points}!"));
                        self.cue(Cue::Mission);
                    }
                    GameEvent::Score { .. } | GameEvent::RampExited => {}
                }
            }
            if let Some((_, ticks)) = &mut self.message {
                *ticks = ticks.saturating_sub(1);
                if *ticks == 0 {
                    self.message = None;
                }
            }
            self.render();
            true
        }

        pub fn menu(&self, index: usize) -> Menu {
            let entries = entries(index)
                .iter()
                .map(|entry| match entry {
                    Some(cmd) => MenuEntry {
                        mark: match cmd {
                            Command::Pause if self.paused => Some(Mark::Check),
                            Command::Sound if self.sound => Some(Mark::Check),
                            _ => None,
                        },
                        ..MenuEntry::item(cmd.label(), None)
                    },
                    None => MenuEntry::separator(),
                })
                .collect();
            let mut menu = Menu::new(entries);
            menu.show_keys = self.menus.show_keys(self.era);
            if self.menus.keyboard && !menu.entries.is_empty() {
                menu.hover = Some(0);
            }
            menu
        }

        pub fn title_rect(&self, index: usize) -> Option<Rect> {
            self.menus.title_rect(index)
        }
        pub fn show_menu(&mut self, menu: Option<usize>) {
            self.menus.show_menu(menu);
        }
        pub fn back_to_bar(&mut self, index: usize) {
            self.menus.back_to_bar(index);
        }
        pub fn reached_by_keyboard(&mut self, keyboard: bool) {
            self.menus.reached_by_keyboard(keyboard);
        }

        /// Carries out a menu command that needs nothing from the host.
        pub fn command(&mut self, command: Command) -> bool {
            match command {
                Command::Pause => self.paused = !self.paused,
                Command::HighScores => self.overlay = Some(Overlay::HighScores),
                Command::Sound => {
                    self.sound = !self.sound;
                    self.events.push(Event::SettingsChanged);
                }
                Command::HelpTopics => self.overlay = Some(Overlay::Help),
                Command::About => self.overlay = Some(Overlay::About),
                Command::NewGame | Command::Exit => return false,
            }
            true
        }

        fn overlay_lines(&self, overlay: Overlay) -> (String, Vec<String>) {
            match overlay {
                Overlay::Help => (
                    "How to play 3D Pinball".to_string(),
                    vec![
                        "Hold Space to pull the plunger, let go to launch.".into(),
                        "Z or Left Shift: left flipper.".into(),
                        "/ or Right Shift: right flipper.".into(),
                        "Clicking the left or right half of the table".into(),
                        "works that flipper too.".into(),
                        "X, . and Up nudge the table. Three quick nudges tilt:".into(),
                        "the flippers die and scoring stops until the ball drains.".into(),
                        "Complete missions to raise the multiplier and your rank.".into(),
                        "P pauses, F2 starts a new game.".into(),
                    ],
                ),
                Overlay::About => (
                    "About 3D Pinball".to_string(),
                    vec![
                        "3D Pinball: Space Cadet for Bevel Frutivia.".into(),
                        "Recreated natively: our own physics, table drawing".into(),
                        "and sounds, inspired by the classic table.".into(),
                        "No Microsoft or Maxis code or assets are used.".into(),
                    ],
                ),
                Overlay::HighScores => (
                    "High Scores".to_string(),
                    vec![
                        format!("High score: {}", self.stats.high_score),
                        format!("Games played: {}", self.stats.games_played),
                        format!("This game: {} ({})", self.game.score(), self.game.rank().name()),
                    ],
                ),
                Overlay::GameOver => (
                    "Game Over".to_string(),
                    vec![
                        format!("Score: {}", self.game.score()),
                        format!("Rank: {}", self.game.rank().name()),
                        format!("High score: {}", self.stats.high_score),
                        "Press F2 for a new game.".into(),
                    ],
                ),
            }
        }

        fn paint_overlay(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts, overlay: Overlay) {
            let (title, lines) = self.overlay_lines(overlay);
            let w = lines
                .iter()
                .map(|l| fonts.regular.measure(l))
                .max()
                .unwrap_or(0)
                .max(fonts.bold.measure(&title))
                + 32;
            let h = 34 + lines.len() as i32 * 15 + 22;
            let box_rect = Rect::new((SIZE.0 - w) / 2, (SIZE.1 - h) / 2, w, h);
            let c = &theme.colors;
            fb.fill(box_rect, c.face);
            fb.frame(box_rect, c.highlight, c.dark_shadow);
            fb.frame(box_rect.inset(1, 1, 1, 1), c.light, c.shadow);
            fonts.bold.draw(fb, box_rect.x + 16, box_rect.y + 10, &title, c.text);
            for (i, line) in lines.iter().enumerate() {
                fonts.regular.draw(fb, box_rect.x + 16, box_rect.y + 32 + i as i32 * 15, line, c.text);
            }
            let hint = "Click or press Esc to close";
            let x = box_rect.right() - 16 - fonts.regular.measure(hint);
            fonts.regular.draw(fb, x, box_rect.bottom() - 18, hint, c.shadow);
        }
    }

    fn button_for(part: Part) -> Option<TitleButton> {
        match part {
            Part::Minimize => Some(TitleButton::Minimize),
            Part::Maximize => Some(TitleButton::Maximize),
            Part::Close => Some(TitleButton::Close),
            _ => None,
        }
    }

    fn menu_effect(action: Option<MenuAction>) -> Vec<Effect<Part>> {
        match action {
            Some(MenuAction::Open(index)) => vec![Effect::Activate(Part::Menu(index))],
            Some(MenuAction::Run(command)) => vec![Effect::Activate(Part::Ask(command))],
            Some(MenuAction::SystemMenu) => vec![Effect::Activate(Part::KeyMenu)],
            _ => Vec::new(),
        }
    }

    impl Form for PinballWindow {
        type Part = Part;

        fn title(&self) -> &str {
            TITLE
        }
        fn size(&self) -> (i32, i32) {
            SIZE
        }
        fn layout(&mut self, fonts: &Fonts) {
            self.menus.layout(fonts);
        }

        fn paint(&self, fb: &mut Framebuffer, theme: &Theme, fonts: &Fonts) {
            let buttons = [TitleButton::Minimize, TitleButton::Maximize, TitleButton::Close].map(|button| ButtonLook {
                button,
                rect: window::title_button_rect(SIZE.0, button),
                pressed: self.pressed.and_then(button_for) == Some(button),
                enabled: button != TitleButton::Maximize,
            });
            window::paint_frame(
                fb,
                theme,
                fonts,
                &Frame { era: self.era, title: TITLE, icon: Some(&self.icon), active: self.active, buttons: &buttons },
            );
            let rects: Vec<Rect> = (0..MENUS.len()).filter_map(|i| self.menus.title_rect(i)).collect();
            if rects.len() == MENUS.len() {
                window::paint_menu_bar(
                    fb,
                    theme,
                    fonts,
                    self.era,
                    &MENUS,
                    &rects,
                    &self.menus.looks(),
                    self.menus.show_keys(self.era),
                    self.active,
                );
            }
            // The table, then the scoreboard over its top.
            for y in 0..BOARD.h {
                let src = (y * BOARD.w) as usize;
                let dst = ((BOARD.y + y) * fb.width + BOARD.x) as usize;
                if dst + BOARD.w as usize <= fb.pixels.len() {
                    fb.pixels[dst..dst + BOARD.w as usize]
                        .copy_from_slice(&self.table_pixels[src..src + BOARD.w as usize]);
                }
            }
            let strip = Rect::new(BOARD.x, BOARD.y, BOARD.w, 34);
            fb.fill(strip, rgb(0x0a1428));
            let score = format!("Score: {}", self.game.score());
            fonts.bold.draw(fb, strip.x + 6, strip.y + 3, &score, rgb(0xffffff));
            let right = format!(
                "{}  Ball {}  x{}",
                self.game.rank().name(),
                (super::BALLS_PER_GAME + 1 - self.game.balls_left()).min(super::BALLS_PER_GAME),
                self.game.multiplier()
            );
            let x = strip.right() - 6 - fonts.bold.measure(&right);
            fonts.bold.draw(fb, x, strip.y + 3, &right, rgb(0xffc040));
            let mission = if self.game.tilted() {
                "TILT".to_string()
            } else if self.game.phase() == Phase::AwaitingLaunch {
                "Hold Space, let go to launch".to_string()
            } else {
                format!(
                    "Mission: {} ({}){}",
                    self.game.mission_name(),
                    self.game.mission().name(),
                    if self.game.multiball() {
                        "  MULTIBALL"
                    } else if self.game.ball_save_active() {
                        "  ball-save"
                    } else {
                        ""
                    }
                )
            };
            fonts.regular.draw(fb, strip.x + 6, strip.y + 19, &mission, rgb(0x9fd8ff));
            if let Some((text, _)) = &self.message {
                let w = fonts.bold.measure(text) + 16;
                let banner = Rect::new(BOARD.x + (BOARD.w - w) / 2, BOARD.y + 120, w, 22);
                fb.fill(banner, rgb(0x0a1428));
                fb.frame(banner, rgb(0xffc040), rgb(0xffc040));
                fonts.bold.draw(fb, banner.x + 8, banner.y + 5, text, rgb(0xffffff));
            }
            // The plunger charge, up the right edge.
            if self.charge > 0.0 && self.game.phase() == Phase::AwaitingLaunch {
                let h = (self.charge * 120.0) as i32;
                fb.fill(Rect::new(BOARD.right() - 10, BOARD.bottom() - 8 - h, 6, h), rgb(0xe08040));
                fb.frame(Rect::new(BOARD.right() - 10, BOARD.bottom() - 128, 6, 120), rgb(0xc0c8d8), rgb(0xc0c8d8));
            }
            if self.paused && self.overlay.is_none() {
                let text = "Paused - press P to play";
                let w = fonts.bold.measure(text) + 16;
                let banner = Rect::new(BOARD.x + (BOARD.w - w) / 2, BOARD.y + 220, w, 22);
                fb.fill(banner, rgb(0x0a1428));
                fb.frame(banner, rgb(0xffc040), rgb(0xffc040));
                fonts.bold.draw(fb, banner.x + 8, banner.y + 5, text, rgb(0xffffff));
            }
            let c = &theme.colors;
            let status = Rect::new(BOARD.x, BOARD.bottom(), BOARD.w, STATUS_H);
            fb.fill(status, c.face);
            fb.hline(status.x, status.y, status.w, c.shadow);
            let hint = "Z / : flippers   Space: plunger   X . Up: nudge";
            fonts.regular.draw(fb, status.x + 4, status.y + 3, hint, c.text);
            if let Some(overlay) = self.overlay {
                self.paint_overlay(fb, theme, fonts, overlay);
            }
        }

        fn hit(&self, x: i32, y: i32) -> Option<Part> {
            if let Some(i) = self.menus.hit(x, y) {
                return Some(Part::Menu(i));
            }
            [Part::Icon, Part::Minimize, Part::Maximize, Part::Close, Part::Board]
                .into_iter()
                .find(|&part| self.rect(part).is_some_and(|r| r.contains(x, y)))
        }

        fn rect(&self, part: Part) -> Option<Rect> {
            if let Some(button) = button_for(part) {
                return Some(window::title_button_rect(SIZE.0, button));
            }
            match part {
                Part::Icon => Some(Rect::new(window::FRAME + 2, window::FRAME + 1, 16, 16)),
                Part::Menu(i) => self.menus.title_rect(i),
                Part::Board => Some(BOARD),
                _ => None,
            }
        }

        fn enabled(&self, part: Part) -> bool {
            part != Part::Maximize
        }
        fn focus(&self) -> Part {
            Part::Board
        }
        fn set_focus(&mut self, _part: Part) {}
        fn tab_stops(&self) -> Vec<Part> {
            Vec::new()
        }
        fn set_pressed(&mut self, part: Option<Part>) {
            self.pressed = part;
        }
        fn show_keys(&mut self) {}
        fn enter(&self) -> Part {
            Part::Board
        }
        fn escape(&self) -> Part {
            Part::Board
        }

        fn key(&mut self, key: Key, mods: Mods) -> Option<Vec<Effect<Part>>> {
            if key == Key::Escape {
                if self.overlay.take().is_none() && self.game.phase() == Phase::Playing {
                    self.paused = true;
                }
                return Some(Vec::new());
            }
            if !mods.ctrl {
                match key {
                    Key::Other(vk) if vk == u16::from(b'P') => {
                        self.paused = !self.paused;
                        return Some(Vec::new());
                    }
                    Key::Other(vk) if vk == u16::from(b'X') => {
                        self.nudge = Nudge::Left;
                        return Some(Vec::new());
                    }
                    // The '.' key (VK_OEM_PERIOD).
                    Key::Other(0xBE) => {
                        self.nudge = Nudge::Right;
                        return Some(Vec::new());
                    }
                    Key::Up => {
                        self.nudge = Nudge::Up;
                        return Some(Vec::new());
                    }
                    _ => {}
                }
            }
            if let Some(action) = self.menus.key(key, mods) {
                return Some(menu_effect(Some(action)));
            }
            Some(Vec::new())
        }

        fn alt_key(&mut self, key: Key) -> bool {
            if key == Key::Modifier {
                self.menus.keys = true;
            }
            false
        }
        fn access(&mut self, ch: char) -> Vec<Effect<Part>> {
            menu_effect(self.menus.access(ch))
        }
        fn typed(&mut self, ch: char) -> Vec<Effect<Part>> {
            menu_effect(self.menus.typed(ch))
        }
        fn space(&mut self) -> Vec<Effect<Part>> {
            Vec::new()
        }
        fn menu_key(&mut self) -> Vec<Effect<Part>> {
            self.menus.menu_key();
            Vec::new()
        }

        fn press(&mut self, part: Option<Part>, x: i32, _y: i32) -> Press<Part> {
            self.menus.leave();
            if self.overlay.take().is_some() {
                return Press::Done;
            }
            match part {
                Some(Part::Board) => {
                    if self.paused {
                        self.paused = false;
                        return Press::Done;
                    }
                    self.mouse_side = Some(x < BOARD.x + BOARD.w / 2);
                    Press::Grab(Part::Board, 0)
                }
                Some(p @ (Part::Minimize | Part::Close)) => Press::Hold(p),
                Some(p @ (Part::Icon | Part::Menu(_))) => Press::Act(p),
                Some(Part::Maximize) => Press::Done,
                None => Press::Nothing,
                _ => Press::Done,
            }
        }

        fn double_click(&mut self, x: i32, y: i32) -> Option<Vec<Effect<Part>>> {
            if self.hit(x, y) == Some(Part::Icon) {
                return Some(vec![Effect::Close]);
            }
            None
        }

        fn drag(&mut self, _part: Part, _grab_y: i32, _value: i32, x: i32, _y: i32) -> bool {
            let side = Some(x < BOARD.x + BOARD.w / 2);
            let changed = self.mouse_side != side;
            self.mouse_side = side;
            changed
        }

        fn dropped(&mut self, _part: Part, _x: i32, _y: i32) -> Vec<Effect<Part>> {
            self.mouse_side = None;
            Vec::new()
        }

        fn button(&mut self, button: Button, down: bool, x: i32, y: i32) -> Vec<Effect<Part>> {
            if button == Button::Right
                && !down
                && kit::TITLE_ROWS.contains(&y)
                && matches!(self.hit(x, y), None | Some(Part::Icon))
            {
                return vec![Effect::Activate(Part::TitleMenu)];
            }
            Vec::new()
        }

        fn set_active(&mut self, active: bool) {
            self.active = active;
            if !active {
                self.menus.leave();
                self.mouse_side = None;
                if self.started && self.game.phase() != Phase::GameOver {
                    self.paused = true;
                }
            }
        }
        fn hover(&mut self, x: i32, y: i32) -> bool {
            self.menus.hover(x, y, self.era)
        }
        fn pointer_left(&mut self) -> bool {
            self.menus.pointer_left(self.era)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::text::Font;
        use crate::theme;

        fn fonts() -> (Font, Font) {
            (
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px.font")).unwrap(),
                Font::parse(include_str!("../tests/fixtures/ms-sans-serif-11px-bold.font")).unwrap(),
            )
        }

        fn launch(form: &mut PinballWindow) {
            form.set_held(false, false, true);
            for _ in 0..50 {
                form.tick(16);
            }
            assert!(form.charge > 0.8, "the plunger charges while held: {}", form.charge);
            form.set_held(false, false, false);
            form.tick(16);
            assert_eq!(form.game.phase(), Phase::Playing);
            assert!(form.started);
        }

        #[test]
        fn hold_and_release_launches_and_flippers_follow_the_held_keys() {
            let mut form = PinballWindow::new(Era::Win2000, Statistics::default(), true);
            launch(&mut form);
            form.set_held(true, false, false);
            form.tick(16);
            assert!(form.game.table().left_flipper.pressed);
            assert!(!form.game.table().right_flipper.pressed);
            form.set_held(false, true, false);
            form.tick(16);
            assert!(form.game.table().right_flipper.pressed);
            // Pause stops the clock.
            form.key(Key::Other(u16::from(b'P')), Mods::default());
            assert!(form.paused && !form.tick(16));
            form.key(Key::Other(u16::from(b'P')), Mods::default());
            assert!(form.tick(16));
        }

        #[test]
        fn three_quick_nudges_tilt() {
            let mut form = PinballWindow::new(Era::Win2000, Statistics::default(), false);
            launch(&mut form);
            for _ in 0..3 {
                form.key(Key::Other(u16::from(b'X')), Mods::default());
                form.tick(16);
            }
            assert!(form.game.tilted());
        }

        #[test]
        fn statistics_round_trip_and_the_window_paints() {
            let mut form = PinballWindow::new(Era::Win2000, Statistics { high_score: 12_345, games_played: 3 }, false);
            let text = form.settings_merged_into("note = keep\r\nhigh_score = 1\r\n");
            assert!(text.contains("note = keep\r\n") && text.contains("high_score = 12345\r\n"), "{text}");
            let mut other = PinballWindow::new(Era::Win2000, Statistics::default(), true);
            other.apply_settings(&text);
            assert_eq!(other.stats, form.stats);
            assert!(!other.sound);

            let (regular, bold) = fonts();
            let fonts = Fonts { regular: &regular, bold: &bold };
            form.layout(&fonts);
            let mut fb = Framebuffer::new(SIZE.0, SIZE.1, 0);
            form.paint(&mut fb, theme::theme(Era::Win2000), &fonts);
            assert_eq!(form.menu(0).entries.len(), GAME_MENU.len());
            assert_eq!(command_at(0, 0), Some(Command::NewGame));
            assert_eq!(command_at(1, 2), Some(Command::About));
            for size in [16, 32] {
                let icon = program_icon(size);
                assert_eq!((icon.width, icon.height), (size, size));
                assert!(icon.pixels.iter().any(|&p| p >> 24 != 0));
            }
            for cue in [Cue::Launch, Cue::Bumper, Cue::Drain, Cue::GameOver] {
                assert_eq!(&cue.wave()[..4], b"RIFF");
            }
        }
    }
}
