//! 3D Pinball "Space Cadet" recreation: deterministic 2D physics, a minimal
//! playable table defined as data, missions/ranks, and schematic painting.
//!
//! This is an original recreation inspired by the classic Space Cadet table.
//! No Microsoft/Maxis binary, code, art, sound or table data is downloaded,
//! embedded or copied: the geometry, physics constants, mission ladder and
//! painting below were written for Bevel Frutivia. Art by code and recreated
//! sounds are future fronts; [`Game::step`] returns [`Event`]s so a host can
//! attach its own sound/UI without the core knowing about either.
//!
//! Coordinates (documented for the future UI): table space is normalized,
//! `x` in `0.0..=1.0` left to right, `y` in `0.0..=1.6` top to bottom
//! (screen orientation), so gravity pulls towards `+y`. Distances are in
//! table widths, speeds in table widths per second. The main playfield sits
//! between `x = 0.04` and the launch-lane divider at `x = 0.88`; the plunger
//! lane is `0.88..0.96`. [`Game::paint`] maps this space into any pixel
//! buffer, preserving aspect ratio.
//!
//! Integration: the coordinator registers `pub mod pinball;` in `lib.rs`;
//! this file deliberately depends on nothing else in the crate so it can be
//! tested on its own (`rustc --edition 2024 --test core/src/pinball.rs`).
//!
//! Honest limits versus the original: the table is a schematic 2D layout,
//! not the original 3D-rendered playfield; there is one rail ramp instead of
//! the full set of ramps/wireforms, missions are a simplified state machine
//! (not the original mission tree), and there is no ball-save, no multiball
//! and no stuck-ball watchdog (a nudge is the player's way out).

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
            Captain => Some(Commander),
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
    fn next(self) -> Mission {
        match self {
            Mission::LaunchRamp => Mission::LightBumpers,
            Mission::LightBumpers => Mission::HitTargets,
            Mission::HitTargets => Mission::Orbit,
            Mission::Orbit => Mission::LaunchRamp,
        }
    }
}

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
    multiplier: u32,
    balls_left: u32,
    extra_ball_next: u64,
    rank: Rank,
    mission: Mission,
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
            multiplier: 1,
            balls_left: BALLS_PER_GAME,
            extra_ball_next: EXTRA_BALL_STEP,
            rank: Rank::Cadet,
            mission: Mission::LaunchRamp,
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
        vec![Event::Launched { charge }]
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
        if self.ball.pos.x > 0.885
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
        self.tilted = false;
        self.tilt_meter = 0.0;
        self.multiplier = 1;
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
        self.score += points;
        events.push(Event::Score { points, total: self.score });
        while self.score >= self.extra_ball_next {
            self.extra_ball_next += EXTRA_BALL_STEP;
            self.balls_left += 1;
            events.push(Event::ExtraBall { balls_left: self.balls_left });
        }
    }

    fn complete_mission(&mut self, events: &mut Vec<Event>) {
        let mission = self.mission;
        let bonus = 5_000 * u64::from(self.multiplier);
        events.push(Event::MissionComplete { mission, bonus });
        self.add_score(5_000, events);
        self.missions_completed += 1;
        self.multiplier = (self.multiplier + 1).min(5);
        if self.missions_completed % 2 == 0 {
            if let Some(next) = self.rank.next() {
                self.rank = next;
                events.push(Event::RankUp { rank: next });
            }
        }
        self.mission = mission.next();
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
        assert_eq!(game.mission(), Mission::LaunchRamp);
        let entrance = game.table().ramp_path[0];
        game.place_ball(entrance, Vec2::new(0.0, -1.5));
        let events = step_n(&mut game, 10, Input::default());
        assert!(events.iter().any(|e| matches!(e, Event::RampEntered)));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::MissionComplete { mission: Mission::LaunchRamp, .. }
        )));
        assert_eq!(game.mission(), Mission::LightBumpers);
        assert_eq!(game.multiplier(), 2);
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
    fn extra_ball_is_awarded_at_the_score_threshold() {
        let mut game = Game::new_cadet();
        game.score = EXTRA_BALL_STEP - 50;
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
