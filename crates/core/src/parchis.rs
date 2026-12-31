//! Pure-Rust, 0%-idle-CPU Moroccan/Spanish 1-die **Parchís** (68-square board, 1v1 diagonally opposite) engine.
//! - Authentic Moroccan rules: 68 outer track squares + 12 safe squares (`★` & start squares), mandatory exit on `5`,
//!   `6` grants an extra roll and counts as `12` once all 4 pieces are out of the nest, mandatory blockade break on `6`,
//!   3 consecutive `6`s sends the last-moved outer piece back to nest, blockades (*barreras*) of 2 same-color pieces
//!   block all traffic, captures award `+20` bonus steps, reaching Goal by exact count awards `+10` bonus steps.
//! - Lightweight heuristic AI (<0.1 ms per decision) with hidden dynamic robot focus + alternating starter rounds.
use serde::{Deserialize, Serialize};

pub const TRACK_LEN: usize = 68;
pub const HOME_LEN: usize = 7;
pub const GOAL_STEP: u8 = 71; // 0..=63 outer track, 64..=70 home stretch, 71 = Goal
pub const PIECES_PER_SIDE: usize = 4;

/// Start square index (`0..68`) on the 68-square counter-clockwise track (1-indexed 18 for Player, 52 for Bot).
pub const PLAYER_START: usize = 17;
pub const BOT_START: usize = 51;

/// Returns true if outer track square `sq` (`0..68`) is one of the 12 safe squares (`★` or Start square).
pub fn is_safe_square(sq: usize) -> bool {
    matches!(sq % 17, 0 | 7 | 12)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Player,
    Bot,
}

impl Side {
    pub fn enemy(self) -> Side {
        match self {
            Side::Player => Side::Bot,
            Side::Bot => Side::Player,
        }
    }

    pub fn start_square(self) -> usize {
        match self {
            Side::Player => PLAYER_START,
            Side::Bot => BOT_START,
        }
    }

    pub fn idx(self) -> usize {
        match self {
            Side::Player => 0,
            Side::Bot => 1,
        }
    }
}

/// Position of a single pawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PawnPos {
    /// Still inside the corner house (needs a 5 to exit).
    #[default]
    Nest,
    /// On the shared 68-square outer track (`step` in `0..=63`, where `0` = own start square, `63` = home entry tip).
    Track(u8),
    /// Inside the private 7-square colored home lane (`lane` in `0..=6`, safe from capture and enemy blockades).
    Home(u8),
    /// Reached the center goal triangle (`step == 71`).
    Goal,
}

impl PawnPos {
    pub fn progress(self) -> Option<u8> {
        match self {
            PawnPos::Nest => None,
            PawnPos::Track(s) => Some(s),
            PawnPos::Home(h) => Some(64 + h),
            PawnPos::Goal => Some(GOAL_STEP),
        }
    }

    pub fn outer_square(self, side: Side) -> Option<usize> {
        match self {
            PawnPos::Track(s) => Some((side.start_square() + s as usize) % TRACK_LEN),
            _ => None,
        }
    }

    fn from_progress(step: u8) -> PawnPos {
        if step <= 63 {
            PawnPos::Track(step)
        } else if step < GOAL_STEP {
            PawnPos::Home(step - 64)
        } else {
            PawnPos::Goal
        }
    }
}

/// A single legal Parchís move for one pawn (`pawn_idx` in `0..4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParchisMove {
    pub pawn: usize,
    pub steps: u8,
    pub dest: PawnPos,
    pub exits_nest: bool,
    pub captures: Option<(Side, usize)>,
    pub reaches_goal: bool,
}

/// Current phase of a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TurnPhase {
    /// Waiting for `turn` to roll the single die (`1..=6`).
    #[default]
    NeedRoll,
    /// Die was rolled (or a `+20` / `+10` bonus is pending) and `turn` must pick one of `legal` pawns.
    ChooseMove,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParchisOutcome {
    #[default]
    Ongoing,
    PlayerWin,
    BotWin,
}

/// Expressive Companion reaction emitted during Parchís.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParchisReaction {
    Calm,
    Thinking,
    Excited,
    Nervous,
    Smug,
    Surprised,
    PlayerWin,
    BotWin,
}

/// Turn metadata returned to the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParchisTurn {
    pub reaction: ParchisReaction,
    pub gaze: (f32, f32),
    pub think_delay_ms: Option<u64>,
    pub finished: bool,
}

/// Persistent Parchís scoreboard saved to `parchis.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParchisScore {
    pub wins: u32,
    pub losses: u32,
}

impl ParchisScore {
    pub fn total(&self) -> u32 {
        self.wins.saturating_add(self.losses)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Live state of a 1v1 Moroccan Parchís match inside the Companion panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ParchisGame {
    /// `[0]` = Player's 4 pawns, `[1]` = Bot's 4 pawns.
    pub pawns: [[PawnPos; PIECES_PER_SIDE]; 2],
    pub turn: Side,
    pub phase: TurnPhase,
    /// Last rolled die value (`1..=6`).
    pub die: u8,
    /// Active step count to move (`1..=6`, `12`, `10`, or `20`).
    pub active_steps: u8,
    /// Whether the current roll of `6` became `12` (Moroccan rule: all 4 pieces out of nest).
    pub six_as_twelve: bool,
    /// Pending bonus (`Some(20)` after capture, `Some(10)` after reaching Goal).
    pub bonus_steps: Option<u8>,
    /// Whether the current side gets an extra roll after finishing this roll (from rolling a 6).
    pub extra_roll: bool,
    /// Consecutive 6s rolled in this turn (3rd consecutive 6 triggers penalty!).
    pub sixes: u8,
    /// Last pawn index moved by the active side during a 6-streak (for the 3-sixes penalty).
    pub last_moved_pawn: Option<usize>,
    /// Legal moves for the current `ChooseMove` phase.
    pub legal: Vec<ParchisMove>,
    /// Last moved `(side, pawn_idx)` for subtle highlight.
    pub last_highlight: Option<(Side, usize)>,
    pub outcome: ParchisOutcome,
    pub bot_thinking: bool,
    pub bot_starts: bool,
    pub score: ParchisScore,
    pub quip: String,
    pub quip_ar: bool,
    /// Hidden dynamic focus (`32..=96`), evolving smoothly across wins & losses.
    focus_pct: u8,
    last_quip_idx: u8,
    seed: u32,
}

impl Default for ParchisGame {
    fn default() -> Self {
        Self::with_score(ParchisScore::default())
    }
}

impl ParchisGame {
    pub fn with_score(score: ParchisScore) -> Self {
        Self {
            pawns: [[PawnPos::Nest; PIECES_PER_SIDE]; 2],
            turn: Side::Player,
            phase: TurnPhase::NeedRoll,
            die: 5,
            active_steps: 0,
            six_as_twelve: false,
            bonus_steps: None,
            extra_roll: false,
            sixes: 0,
            last_moved_pawn: None,
            legal: Vec::new(),
            last_highlight: None,
            outcome: ParchisOutcome::Ongoing,
            bot_thinking: false,
            bot_starts: false,
            score,
            quip: String::new(),
            quip_ar: false,
            focus_pct: 64,
            last_quip_idx: 255,
            seed: 0x5A8C_4151,
        }
    }

    pub fn with_seed(mut self, seed: u32) -> Self {
        self.seed = seed.max(1);
        self.focus_pct = 46 + (self.next_rand() % 30) as u8;
        self
    }

    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    pub fn ensure_greeting(&mut self, ar: bool) {
        if self.quip.is_empty() || (self.last_highlight.is_none() && !self.bot_thinking && self.phase == TurnPhase::NeedRoll && self.quip_ar != ar) {
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
        }
    }

    /// Number of pieces that reached the center Goal for `(player, bot)`.
    pub fn goal_counts(&self) -> (u8, u8) {
        let p = self.pawns[0].iter().filter(|&&x| x == PawnPos::Goal).count() as u8;
        let b = self.pawns[1].iter().filter(|&&x| x == PawnPos::Goal).count() as u8;
        (p, b)
    }

    pub fn can_player_roll(&self) -> bool {
        self.outcome == ParchisOutcome::Ongoing && self.turn == Side::Player && self.phase == TurnPhase::NeedRoll && !self.bot_thinking
    }

    pub fn can_player_pick(&self, pawn: usize) -> bool {
        self.outcome == ParchisOutcome::Ongoing && self.turn == Side::Player && self.phase == TurnPhase::ChooseMove && !self.bot_thinking && self.legal.iter().any(|m| m.pawn == pawn)
    }

    /// Starts a fresh round, alternating who opens first (matching XO, Dama, and Chess).
    pub fn new_round(&mut self, ar: bool) -> Option<ParchisTurn> {
        self.pawns = [[PawnPos::Nest; PIECES_PER_SIDE]; 2];
        self.outcome = ParchisOutcome::Ongoing;
        self.phase = TurnPhase::NeedRoll;
        self.die = 5;
        self.active_steps = 0;
        self.six_as_twelve = false;
        self.bonus_steps = None;
        self.extra_roll = false;
        self.sixes = 0;
        self.last_moved_pawn = None;
        self.legal.clear();
        self.last_highlight = None;
        self.bot_thinking = false;
        self.bot_starts = !self.bot_starts;
        let drift = (self.next_rand() as i32 % 11) - 5;
        self.focus_pct = (self.focus_pct as i32 + drift).clamp(32, 96) as u8;
        self.quip_ar = ar;

        if self.bot_starts {
            self.turn = Side::Bot;
            self.bot_thinking = true;
            self.quip = self.pick_quip(ar, BOT_OPEN_AR, BOT_OPEN_EN);
            let delay = 520 + (self.next_rand() as u64 % 360);
            Some(ParchisTurn { reaction: ParchisReaction::Thinking, gaze: (-0.35, -0.25), think_delay_ms: Some(delay), finished: false })
        } else {
            self.turn = Side::Player;
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
            None
        }
    }

    /// Resumes the robot's pending action if the panel was reopened while it is the robot's turn.
    pub fn resume_bot_turn(&mut self, ar: bool) -> Option<ParchisTurn> {
        if self.outcome == ParchisOutcome::Ongoing && self.turn == Side::Bot && !self.bot_thinking {
            self.bot_thinking = true;
            self.quip_ar = ar;
            let delay = 460 + (self.next_rand() as u64 % 300);
            return Some(ParchisTurn { reaction: ParchisReaction::Thinking, gaze: (0.0, 0.0), think_delay_ms: Some(delay), finished: false });
        }
        None
    }

    pub fn reset_score(&mut self, ar: bool) {
        self.score.reset();
        self.focus_pct = 46 + (self.next_rand() % 30) as u8;
        self.bot_starts = true; // flipped to false by new_round so player opens first after reset
        let _ = self.new_round(ar);
    }

    /// Player clicks the die to roll (`1..=6`).
    pub fn player_roll(&mut self, ar: bool) -> Option<ParchisTurn> {
        if !self.can_player_roll() {
            return None;
        }
        let roll = ((self.next_rand() % 6) + 1) as u8;
        Some(self.apply_roll(roll, ar))
    }

    /// Deterministic roll helper (useful for unit tests and internal logic).
    pub fn apply_roll(&mut self, roll: u8, ar: bool) -> ParchisTurn {
        let side = self.turn;
        self.quip_ar = ar;
        self.die = roll;
        self.bonus_steps = None;
        self.six_as_twelve = false;

        // 1. Check 3 consecutive 6s penalty!
        if roll == 6 {
            self.sixes = self.sixes.saturating_add(1);
            if self.sixes >= 3 {
                let mut sent_back = false;
                if let Some(pidx) = self.last_moved_pawn {
                    if matches!(self.pawns[side.idx()][pidx], PawnPos::Track(_)) {
                        self.pawns[side.idx()][pidx] = PawnPos::Nest;
                        self.last_highlight = Some((side, pidx));
                        sent_back = true;
                    }
                }
                self.quip = if side == Side::Player { self.pick_quip(ar, PLAYER_THREE_SIX_AR, PLAYER_THREE_SIX_EN) } else { self.pick_quip(ar, BOT_THREE_SIX_AR, BOT_THREE_SIX_EN) };
                let react = if side == Side::Player {
                    if sent_back {
                        ParchisReaction::Smug
                    } else {
                        ParchisReaction::Surprised
                    }
                } else {
                    ParchisReaction::Nervous
                };
                return self.pass_turn(react, (0.0, 0.0), ar);
            }
            self.extra_roll = true;
        } else {
            self.sixes = 0;
            self.extra_roll = false;
        }

        // 2. Authentic Moroccan 1-die rule: a 6 counts as 12 when all 4 pieces are already out of the Nest!
        let all_out = self.pawns[side.idx()].iter().all(|&p| p != PawnPos::Nest);
        let steps = if roll == 6 && all_out {
            self.six_as_twelve = true;
            12
        } else {
            roll
        };
        self.active_steps = steps;
        self.legal = legal_moves(&self.pawns, side, roll, steps, false);

        if self.legal.is_empty() {
            if self.extra_roll {
                // Rolled a 6 with no legal moves: still gets the extra roll!
                self.phase = TurnPhase::NeedRoll;
                self.quip = if side == Side::Player { self.pick_quip(ar, NO_MOVE_AGAIN_AR, NO_MOVE_AGAIN_EN) } else { self.pick_quip(ar, BOT_ROLL_AGAIN_AR, BOT_ROLL_AGAIN_EN) };
                if side == Side::Bot {
                    self.bot_thinking = true;
                    let delay = 560 + (self.next_rand() as u64 % 320);
                    return ParchisTurn { reaction: ParchisReaction::Thinking, gaze: (0.0, 0.0), think_delay_ms: Some(delay), finished: false };
                }
                return ParchisTurn { reaction: ParchisReaction::Calm, gaze: (0.0, 0.15), think_delay_ms: None, finished: false };
            }
            self.quip = if side == Side::Player { self.pick_quip(ar, PLAYER_NO_MOVE_AR, PLAYER_NO_MOVE_EN) } else { self.pick_quip(ar, BOT_NO_MOVE_AR, BOT_NO_MOVE_EN) };
            return self.pass_turn(if side == Side::Player { ParchisReaction::Calm } else { ParchisReaction::Nervous }, (0.0, 0.0), ar);
        }

        self.phase = TurnPhase::ChooseMove;
        if side == Side::Player {
            // If only 1 distinct pawn can move (e.g. mandatory exit on 5 when all in Nest, or 1 active pawn),
            // let the player click it — or keep clear prompt!
            self.quip = if self.legal.iter().all(|m| m.exits_nest) {
                self.pick_quip(ar, EXIT_FIVE_AR, EXIT_FIVE_EN)
            } else if self.six_as_twelve {
                self.pick_quip(ar, SIX_TWELVE_AR, SIX_TWELVE_EN)
            } else if roll == 6 {
                self.pick_quip(ar, ROLLED_SIX_AR, ROLLED_SIX_EN)
            } else {
                self.pick_quip(ar, PICK_PAWN_AR, PICK_PAWN_EN)
            };
            let react = if roll == 6 || roll == 5 { ParchisReaction::Surprised } else { ParchisReaction::Calm };
            ParchisTurn { reaction: react, gaze: (0.25, 0.25), think_delay_ms: None, finished: false }
        } else {
            // Bot will choose its move after a short natural pause so the user sees the rolled die first!
            self.bot_thinking = true;
            self.quip = if self.six_as_twelve {
                self.pick_quip(ar, BOT_TWELVE_AR, BOT_TWELVE_EN)
            } else if roll == 6 {
                self.pick_quip(ar, BOT_SIX_AR, BOT_SIX_EN)
            } else {
                self.pick_quip(ar, BOT_THINK_AR, BOT_THINK_EN)
            };
            let delay = 540 + (self.next_rand() as u64 % 360);
            let react = if roll == 6 { ParchisReaction::Excited } else { ParchisReaction::Thinking };
            ParchisTurn { reaction: react, gaze: (0.0, -0.15), think_delay_ms: Some(delay), finished: false }
        }
    }

    /// Player clicks one of their highlighted pawns (`pawn` in `0..4`) to execute its legal move.
    pub fn player_pick(&mut self, pawn: usize, ar: bool) -> Option<ParchisTurn> {
        if !self.can_player_pick(pawn) {
            return None;
        }
        let mv = self.legal.iter().find(|m| m.pawn == pawn).copied()?;
        Some(self.execute_move(mv, ar))
    }

    /// Advances the robot's turn by one crisp step (either rolling the die OR moving the chosen piece).
    pub fn step_bot(&mut self, ar: bool) -> Option<ParchisTurn> {
        if !self.bot_thinking || self.outcome != ParchisOutcome::Ongoing || self.turn != Side::Bot {
            self.bot_thinking = false;
            return None;
        }
        self.bot_thinking = false;
        self.quip_ar = ar;

        match self.phase {
            TurnPhase::NeedRoll => {
                let roll = ((self.next_rand() % 6) + 1) as u8;
                Some(self.apply_roll(roll, ar))
            }
            TurnPhase::ChooseMove => {
                let mv = self.choose_bot_move()?;
                Some(self.execute_move(mv, ar))
            }
        }
    }

    fn execute_move(&mut self, mv: ParchisMove, ar: bool) -> ParchisTurn {
        let side = self.turn;
        self.pawns[side.idx()][mv.pawn] = mv.dest;
        self.last_moved_pawn = Some(mv.pawn);
        self.last_highlight = Some((side, mv.pawn));
        let gaze = pawn_gaze(side, mv.dest);

        if let Some((enemy, ep)) = mv.captures {
            self.pawns[enemy.idx()][ep] = PawnPos::Nest;
        }

        // Check immediate win (all 4 pieces in Goal!).
        if self.pawns[side.idx()].iter().all(|&p| p == PawnPos::Goal) {
            let outcome = if side == Side::Player { ParchisOutcome::PlayerWin } else { ParchisOutcome::BotWin };
            self.finish(outcome, ar);
            let react = if side == Side::Player { ParchisReaction::PlayerWin } else { ParchisReaction::BotWin };
            return ParchisTurn { reaction: react, gaze, think_delay_ms: None, finished: true };
        }

        // Check +20 capture bonus or +10 Goal bonus!
        let bonus = if mv.captures.is_some() {
            Some(20u8)
        } else if mv.reaches_goal {
            Some(10u8)
        } else {
            None
        };

        if let Some(bsteps) = bonus {
            let bonus_moves = legal_moves(&self.pawns, side, bsteps, bsteps, true);
            if !bonus_moves.is_empty() {
                self.bonus_steps = Some(bsteps);
                self.active_steps = bsteps;
                self.legal = bonus_moves;
                self.phase = TurnPhase::ChooseMove;
                let (react, quip) = match (side, bsteps) {
                    (Side::Player, 20) => (ParchisReaction::Nervous, self.pick_quip(ar, PLAYER_CAP_20_AR, PLAYER_CAP_20_EN)),
                    (Side::Player, _) => (ParchisReaction::Surprised, self.pick_quip(ar, PLAYER_HOME_10_AR, PLAYER_HOME_10_EN)),
                    (Side::Bot, 20) => (ParchisReaction::Smug, self.pick_quip(ar, BOT_CAP_20_AR, BOT_CAP_20_EN)),
                    (Side::Bot, _) => (ParchisReaction::Excited, self.pick_quip(ar, BOT_HOME_10_AR, BOT_HOME_10_EN)),
                };
                self.quip = quip;
                if side == Side::Bot {
                    self.bot_thinking = true;
                    let delay = 560 + (self.next_rand() as u64 % 320);
                    return ParchisTurn { reaction: react, gaze, think_delay_ms: Some(delay), finished: false };
                }
                return ParchisTurn { reaction: react, gaze, think_delay_ms: None, finished: false };
            }
        }

        // Clear bonus state and either grant extra roll (from a 6) or pass turn!
        self.bonus_steps = None;
        self.legal.clear();
        self.active_steps = 0;

        let react = if mv.captures.is_some() {
            if side == Side::Player {
                ParchisReaction::Nervous
            } else {
                ParchisReaction::Smug
            }
        } else if mv.reaches_goal {
            if side == Side::Player {
                ParchisReaction::Surprised
            } else {
                ParchisReaction::Excited
            }
        } else {
            ParchisReaction::Calm
        };

        if self.extra_roll {
            self.extra_roll = false;
            self.phase = TurnPhase::NeedRoll;
            self.quip = if side == Side::Player { self.pick_quip(ar, PLAYER_EXTRA_AR, PLAYER_EXTRA_EN) } else { self.pick_quip(ar, BOT_ROLL_AGAIN_AR, BOT_ROLL_AGAIN_EN) };
            if side == Side::Bot {
                self.bot_thinking = true;
                let delay = 560 + (self.next_rand() as u64 % 320);
                return ParchisTurn { reaction: react, gaze, think_delay_ms: Some(delay), finished: false };
            }
            return ParchisTurn { reaction: react, gaze, think_delay_ms: None, finished: false };
        }

        self.quip = if side == Side::Player { self.pick_quip(ar, BOT_TURN_AR, BOT_TURN_EN) } else { self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN) };
        self.pass_turn(react, gaze, ar)
    }

    fn pass_turn(&mut self, reaction: ParchisReaction, gaze: (f32, f32), _ar: bool) -> ParchisTurn {
        self.turn = self.turn.enemy();
        self.phase = TurnPhase::NeedRoll;
        self.bonus_steps = None;
        self.extra_roll = false;
        self.sixes = 0;
        self.last_moved_pawn = None;
        self.legal.clear();
        self.active_steps = 0;
        self.six_as_twelve = false;

        if self.turn == Side::Bot {
            self.bot_thinking = true;
            let delay = 560 + (self.next_rand() as u64 % 360);
            ParchisTurn { reaction, gaze, think_delay_ms: Some(delay), finished: false }
        } else {
            self.bot_thinking = false;
            ParchisTurn { reaction, gaze, think_delay_ms: None, finished: false }
        }
    }

    fn finish(&mut self, outcome: ParchisOutcome, ar: bool) {
        self.outcome = outcome;
        self.bot_thinking = false;
        self.legal.clear();
        self.bonus_steps = None;
        let r = self.next_rand() as i32;
        match outcome {
            ParchisOutcome::PlayerWin => {
                self.score.wins = self.score.wins.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + 10 + (r % 7)).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, PLAYER_WIN_AR, PLAYER_WIN_EN);
            }
            ParchisOutcome::BotWin => {
                self.score.losses = self.score.losses.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 - (10 + (r % 7))).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, BOT_WIN_AR, BOT_WIN_EN);
            }
            ParchisOutcome::Ongoing => {}
        }
    }

    /// Lightweight tactical Parchís heuristic (<0.1 ms, zero allocations) with hidden dynamic focus.
    fn choose_bot_move(&mut self) -> Option<ParchisMove> {
        if self.legal.is_empty() {
            return None;
        }
        if self.legal.len() == 1 {
            return Some(self.legal[0]);
        }

        let noise: i32 = if self.focus_pct >= 84 {
            15
        } else if self.focus_pct >= 62 {
            45
        } else if self.focus_pct >= 45 {
            95
        } else {
            170
        };

        let mut best_score = i32::MIN;
        let mut best_mv = self.legal[0];

        for i in 0..self.legal.len() {
            let mv = self.legal[i];
            let mut s = score_parchis_move(&self.pawns, Side::Bot, mv);
            if noise > 0 {
                let jitter = (self.next_rand() as i32 % (noise * 2 + 1)) - noise;
                s += jitter;
            }
            if s > best_score {
                best_score = s;
                best_mv = mv;
            }
        }
        Some(best_mv)
    }

    fn pick_quip(&mut self, ar: bool, pool_ar: &[&str], pool_en: &[&str]) -> String {
        let pool = if ar { pool_ar } else { pool_en };
        let mut idx = (self.next_rand() as usize) % pool.len();
        if idx as u8 == self.last_quip_idx && pool.len() > 1 {
            idx = (idx + 1) % pool.len();
        }
        self.last_quip_idx = idx as u8;
        pool[idx].to_string()
    }
}

/// Counts `(same_side_count, enemy_count, first_enemy_pawn)` on outer square `sq` (`0..68`).
fn occupants(pawns: &[[PawnPos; PIECES_PER_SIDE]; 2], side: Side, sq: usize) -> (u8, u8, Option<usize>) {
    let mut own = 0u8;
    let mut foe = 0u8;
    let mut foe_idx = None;
    for p in pawns[side.idx()] {
        if p.outer_square(side) == Some(sq) {
            own += 1;
        }
    }
    let enemy = side.enemy();
    for (i, &p) in pawns[enemy.idx()].iter().enumerate() {
        if p.outer_square(enemy) == Some(sq) {
            foe += 1;
            if foe_idx.is_none() {
                foe_idx = Some(i);
            }
        }
    }
    (own, foe, foe_idx)
}

/// True if outer track square `sq` has a blockade (2 pieces of the same color).
fn is_blockade(pawns: &[[PawnPos; PIECES_PER_SIDE]; 2], sq: usize) -> bool {
    let (p, b, _) = occupants(pawns, Side::Player, sq);
    p >= 2 || b >= 2
}

/// Generates all strictly legal Parchís moves for `side` given `raw_roll` and effective `steps`.
pub fn legal_moves(pawns: &[[PawnPos; PIECES_PER_SIDE]; 2], side: Side, raw_roll: u8, steps: u8, is_bonus: bool) -> Vec<ParchisMove> {
    let mine = pawns[side.idx()];

    // 1. Mandatory exit from Nest on rolling 5 (unless own Start square already has 2 of our own pieces).
    if !is_bonus && raw_roll == 5 {
        if let Some(nest_idx) = mine.iter().position(|&p| p == PawnPos::Nest) {
            let start_sq = side.start_square();
            let (own, foe, foe_idx) = occupants(pawns, side, start_sq);
            if own < 2 {
                // Classic Moroccan Parchís rule: if 2 pieces already occupy your start square and at least 1 is enemy,
                // exiting captures the enemy piece! If 1 enemy is there and total < 2, both coexist safely on Start.
                let captures = if own + foe >= 2 { foe_idx.map(|i| (side.enemy(), i)) } else { None };
                return vec![ParchisMove { pawn: nest_idx, steps: 5, dest: PawnPos::Track(0), exits_nest: true, captures, reaches_goal: false }];
            }
        }
    }

    // 2. Collect all legal advances of active pawns (blocking on any blockade along or at destination).
    let mut all = Vec::with_capacity(PIECES_PER_SIDE);
    for (idx, &pos) in mine.iter().enumerate() {
        let Some(cur) = pos.progress() else { continue };
        if cur == GOAL_STEP {
            continue;
        }
        let target_step = cur.saturating_add(steps);
        if target_step > GOAL_STEP {
            continue;
        }

        // Check every intermediate and destination outer track square for blockades!
        let mut blocked = false;
        let last_outer = target_step.min(63);
        if cur < 63 || target_step <= 63 {
            let start_check = cur + 1;
            for step in start_check..=last_outer {
                let sq = (side.start_square() + step as usize) % TRACK_LEN;
                if is_blockade(pawns, sq) {
                    blocked = true;
                    break;
                }
            }
        }
        if blocked {
            continue;
        }

        let dest = PawnPos::from_progress(target_step);
        let mut captures = None;
        if let PawnPos::Track(_) = dest {
            let sq = dest.outer_square(side).unwrap();
            let (own, foe, foe_idx) = occupants(pawns, side, sq);
            if is_safe_square(sq) {
                // Safe square: max 2 pieces total, never captures.
                if own + foe >= 2 {
                    continue;
                }
            } else {
                // Unsafe square: 1 enemy piece gets captured! (2 enemies would already be caught by is_blockade).
                if foe == 1 && own == 0 {
                    captures = foe_idx.map(|i| (side.enemy(), i));
                } else if own + foe >= 2 {
                    continue;
                }
            }
        }

        all.push(ParchisMove { pawn: idx, steps, dest, exits_nest: false, captures, reaches_goal: dest == PawnPos::Goal });
    }

    // 3. Classic rule: on rolling 6, if you currently hold a blockade on the outer track and can break it, you MUST!
    if !is_bonus && raw_roll == 6 {
        let breaks: Vec<ParchisMove> = all.iter().copied().filter(|m| mine[m.pawn].outer_square(side).is_some_and(|sq| occupants(pawns, side, sq).0 >= 2)).collect();
        if !breaks.is_empty() {
            return breaks;
        }
    }

    all
}

/// Evaluates how dangerous an outer track square `sq` is for `side` (enemy pawns 1..=6 or 12 squares behind).
fn danger_at(pawns: &[[PawnPos; PIECES_PER_SIDE]; 2], side: Side, sq: usize) -> i32 {
    if is_safe_square(sq) {
        return 0;
    }
    let enemy = side.enemy();
    let mut threats = 0i32;
    for &ep in &pawns[enemy.idx()] {
        let Some(esq) = ep.outer_square(enemy) else { continue };
        let dist = (sq + TRACK_LEN - esq) % TRACK_LEN;
        if (1..=6).contains(&dist) || (dist == 12 && pawns[enemy.idx()].iter().all(|&x| x != PawnPos::Nest)) {
            threats += 1;
        }
    }
    threats
}

/// Fast tactical Parchís heuristic: captures, goal finishes, safe squares, blockades, and threat avoidance.
fn score_parchis_move(pawns: &[[PawnPos; PIECES_PER_SIDE]; 2], side: Side, mv: ParchisMove) -> i32 {
    let mut score = 0i32;
    let cur = pawns[side.idx()][mv.pawn];

    if mv.reaches_goal {
        let already_goal = pawns[side.idx()].iter().filter(|&&p| p == PawnPos::Goal).count();
        if already_goal == PIECES_PER_SIDE - 1 {
            return 100_000; // Winning move!
        }
        score += 950;
    }
    if let Some((enemy, ep)) = mv.captures {
        let foe_prog = pawns[enemy.idx()][ep].progress().unwrap_or(0) as i32;
        score += 460 + foe_prog * 5;
    }
    if mv.exits_nest {
        score += 320;
    }

    // Reward entering private Home Stretch (permanently safe!).
    if matches!(cur, PawnPos::Track(_)) && matches!(mv.dest, PawnPos::Home(_)) {
        score += 290;
    }

    // Danger escaped vs danger entered.
    if let Some(old_sq) = cur.outer_square(side) {
        let old_d = danger_at(pawns, side, old_sq);
        let old_prog = cur.progress().unwrap_or(0) as i32;
        if old_d > 0 {
            score += old_d * (65 + old_prog * 2);
        }
        // Slight penalty for breaking a useful safe square if moving into danger.
        if is_safe_square(old_sq) && matches!(mv.dest, PawnPos::Track(_)) {
            score -= 22;
        }
    }

    if let Some(new_sq) = mv.dest.outer_square(side) {
        if is_safe_square(new_sq) {
            score += 150;
        } else {
            let new_d = danger_at(pawns, side, new_sq);
            let new_prog = mv.dest.progress().unwrap_or(0) as i32;
            score -= new_d * (80 + new_prog * 2);
        }
        // Forming a friendly blockade (especially on a safe square or ahead of an enemy).
        if occupants(pawns, side, new_sq).0 == 1 {
            score += 95;
        }
    }

    // Steady race progress bonus (prefer advancing pieces closer to home).
    let prog = mv.dest.progress().unwrap_or(0) as i32;
    score += prog * 3;
    score
}

fn pawn_gaze(side: Side, pos: PawnPos) -> (f32, f32) {
    match pos {
        PawnPos::Nest => {
            if side == Side::Player {
                (0.55, 0.45)
            } else {
                (-0.55, -0.45)
            }
        }
        PawnPos::Goal => (0.0, 0.0),
        PawnPos::Home(_) => {
            if side == Side::Player {
                (0.0, 0.35)
            } else {
                (0.0, -0.35)
            }
        }
        PawnPos::Track(_) => {
            let sq = pos.outer_square(side).unwrap_or(0);
            match sq / 17 {
                0 => (-0.45, 0.35),
                1 => (0.45, 0.35),
                2 => (0.45, -0.35),
                _ => (-0.45, -0.35),
            }
        }
    }
}

const OPEN_AR: &[&str] = &["أهلاً في البارتشي المغربي! ارمِ النرد لتخرج بـ 5!", "جاهز للبارتشي؟ ارمِ النرد وابدأ السباق!"];
const OPEN_EN: &[&str] = &["Welcome to Moroccan Parchís! Roll a 5 to exit!", "Ready for Parchís? Roll the die to start!"];

const BOT_OPEN_AR: &[&str] = &["دوري أبدأ هذه الجولة! سأرمي النرد الآن…", "سأفتتح سباق البارتشي هذه المرة…"];
const BOT_OPEN_EN: &[&str] = &["My turn to open! Rolling the die…", "I'll kick off this Parchís round…"];

const EXIT_FIVE_AR: &[&str] = &["5! أخرج بيدقاً من البيت إلى الميدان!", "حصلت على 5 — اضغط على بيتك لإخراج بيدق!"];
const EXIT_FIVE_EN: &[&str] = &["Rolled a 5! Click your house to bring a piece out!", "5! Mandatory exit — tap your piece to enter!"];

const SIX_TWELVE_AR: &[&str] = &["6 = 12! كل بيادقك خارج البيت — اختر بيدقاً!", "يا سلام! 6 تُحسب 12 مع دور إضافي!"];
const SIX_TWELVE_EN: &[&str] = &["6 counts as 12! All pieces out — pick one to move!", "Nice! 6 → 12 plus an extra roll!"];

const ROLLED_SIX_AR: &[&str] = &["6 ودور إضافي! اختر البيدق الذي ستحركه.", "حصلت على 6! حرّك بيدقاً ثم ارمِ مجدداً."];
const ROLLED_SIX_EN: &[&str] = &["Rolled a 6 + extra turn! Pick a piece to move.", "6! Move a piece, then roll again."];

const PICK_PAWN_AR: &[&str] = &["اختر البيدق الذي تريد تحريكه!", "أي بيدق ستحرّك بهذه النقلة؟"];
const PICK_PAWN_EN: &[&str] = &["Pick a highlighted piece to move!", "Which piece are you moving?"];

const PLAYER_NO_MOVE_AR: &[&str] = &["لا توجد حركة ممكنة — الدور للروبوت!", "ما من نقلة متاحة الآن، جاء دوري!"];
const PLAYER_NO_MOVE_EN: &[&str] = &["No legal moves — my turn!", "Stuck for now — passing to Bot!"];

const NO_MOVE_AGAIN_AR: &[&str] = &["لا حركة لـ 6، لكن لديك رمية إضافية!", "ارمِ النرد مجدداً بسبب الـ 6!"];
const NO_MOVE_AGAIN_EN: &[&str] = &["No move on 6, but you still get the extra roll!", "Roll again for that 6!"];

const BOT_NO_MOVE_AR: &[&str] = &["أوف! لا حركة لي… دورك لترمي النرد!", "لم أستطع التحرك — حظك! ارمِ النرد."];
const BOT_NO_MOVE_EN: &[&str] = &["No move for me… your roll!", "Blocked! Go ahead and roll."];

const BOT_THINK_AR: &[&str] = &["هممم… أي بيدق أُحرّك؟", "لحظة أختار أفضل خطوة…"];
const BOT_THINK_EN: &[&str] = &["Hmm… which piece should I move?", "Picking my sharpest step…"];

const BOT_SIX_AR: &[&str] = &["هاها! 6 لي ودور إضافي!", "نعم! حصلت على 6!"];
const BOT_SIX_EN: &[&str] = &["Haha! Rolled a 6 plus another roll!", "Sweet 6 for me!"];

const BOT_TWELVE_AR: &[&str] = &["6 تُحسب 12 للروبوت! استعد!", "كل بيادقي بالخارج — 12 خطوة!"];
const BOT_TWELVE_EN: &[&str] = &["6 counts as 12 for me! Watch out!", "All pieces out — advancing 12!"];

const BOT_ROLL_AGAIN_AR: &[&str] = &["دوري الإضافي من الـ 6! أرمي مجدداً…", "رمية إضافية للروبوت…"];
const BOT_ROLL_AGAIN_EN: &[&str] = &["Bonus roll from 6! Rolling again…", "My extra roll coming up…"];

const PLAYER_EXTRA_AR: &[&str] = &["لديك رمية إضافية من الـ 6! ارمِ النرد!", "ارمِ النرد مجدداً!"];
const PLAYER_EXTRA_EN: &[&str] = &["Extra roll from your 6! Roll again!", "Your bonus roll — click the die!"];

const PLAYER_CAP_20_AR: &[&str] = &["أوتش! أكلت بيدقي! خذ مكافأة +20 خطوة!", "لااا! عدت للبيت — اختر بيدقاً لـ +20!"];
const PLAYER_CAP_20_EN: &[&str] = &["Ouch! You captured me — pick a piece for +20!", "Sent back to nest! Take your +20 bonus!"];

const PLAYER_HOME_10_AR: &[&str] = &["بيدقك وصل للهدف! اختر بيدقاً لـ +10!", "رائع! مكافأة +10 خطوات لبيدق آخر!"];
const PLAYER_HOME_10_EN: &[&str] = &["Piece reached Goal! Pick another for +10!", "Nice finish — take your +10 bonus!"];

const BOT_CAP_20_AR: &[&str] = &["هاها! أكلت بيدقك! +20 خطوة للروبوت!", "عد إلى البيت! سآخذ مكافأة +20!"];
const BOT_CAP_20_EN: &[&str] = &["Haha! Got your piece — taking +20!", "Back to nest! Enjoying my +20 bonus!"];

const BOT_HOME_10_AR: &[&str] = &["وصل بيدقي للهدف! +10 خطوات أخرى!", "نقطة للروبوت ومكافأة +10!"];
const BOT_HOME_10_EN: &[&str] = &["My piece is home! Taking +10 bonus!", "Goal reached — advancing +10!"];

const PLAYER_THREE_SIX_AR: &[&str] = &["ثلاث ستات متتالية! عاد آخر بيدق إلى البيت!", "أوه لا! قاعدة الـ 3 ستات — الدور للروبوت!"];
const PLAYER_THREE_SIX_EN: &[&str] = &["Three 6s in a row! Last piece sent back to nest!", "Triple-6 penalty — turn passes to Bot!"];

const BOT_THREE_SIX_AR: &[&str] = &["لااا! ثلاث ستات متتالية للروبوت! عاد بيدقي للبيت!", "حظ عاثر! ثلاث ستات — دورك لترمي!"];
const BOT_THREE_SIX_EN: &[&str] = &["Nooo! Three 6s in a row — back to nest for me!", "Triple-6 curse! Your turn to roll."];

const BOT_TURN_AR: &[&str] = &["دور الروبوت ليرمي النرد…", "لحظة أرمي النرد…"];
const BOT_TURN_EN: &[&str] = &["Bot's turn to roll…", "Rolling the die…"];

const YOUR_TURN_AR: &[&str] = &["دورك! اضغط على النرد للرمي.", "ارمِ النرد الآن!"];
const YOUR_TURN_EN: &[&str] = &["Your turn! Click the die to roll.", "Roll the die!"];

const PLAYER_WIN_AR: &[&str] = &["مبروك! وصلت جميع بيادقك للهدف — فوز مستحق!", "أحسنت! هزمتني في البارتشي المغربي!"];
const PLAYER_WIN_EN: &[&str] = &["You win! All 4 pieces reached Goal!", "Well played — you beat me at Parchís!"];

const BOT_WIN_AR: &[&str] = &["فاز الروبوت بالبارتشي! جولة انتقام؟", "كل بيادقي وصلت الهدف أولاً! نعيد؟"];
const BOT_WIN_EN: &[&str] = &["Bot wins Parchís! Ready for a rematch?", "All 4 robot pieces made it home first!"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mandatory_five_exit_and_six_counts_as_twelve_when_all_out() {
        let mut g = ParchisGame::default().with_seed(7);
        // Rolling 4 with all pawns in Nest yields no moves.
        let t4 = g.apply_roll(4, false);
        assert!(g.legal.is_empty());
        assert_eq!(g.turn, Side::Bot);
        assert!(t4.think_delay_ms.is_some());

        // Reset back to player and roll 5 -> mandatory exit onto PLAYER_START (step 0).
        g.turn = Side::Player;
        g.phase = TurnPhase::NeedRoll;
        g.bot_thinking = false;
        g.apply_roll(5, false);
        assert_eq!(g.legal.len(), 1);
        assert!(g.legal[0].exits_nest);
        assert_eq!(g.legal[0].dest, PawnPos::Track(0));

        // Put all 4 player pawns out on the track -> Moroccan rule: rolling 6 counts as 12!
        g.pawns[0] = [PawnPos::Track(2), PawnPos::Track(10), PawnPos::Track(20), PawnPos::Track(30)];
        g.turn = Side::Player;
        g.phase = TurnPhase::NeedRoll;
        g.sixes = 0;
        g.apply_roll(6, false);
        assert!(g.six_as_twelve);
        assert_eq!(g.active_steps, 12);
        assert!(g.legal.iter().all(|m| m.steps == 12));
    }

    #[test]
    fn blockade_blocks_passing_and_capture_awards_plus_twenty() {
        let mut g = ParchisGame::default().with_seed(11);
        // Bot forms a blockade at outer square (PLAYER_START + 4) % 68 -> step 4 for Player.
        let block_sq = (PLAYER_START + 4) % TRACK_LEN;
        let bot_step = ((block_sq + TRACK_LEN - BOT_START) % TRACK_LEN) as u8;
        g.pawns[0][0] = PawnPos::Track(1);
        g.pawns[1][0] = PawnPos::Track(bot_step);
        g.pawns[1][1] = PawnPos::Track(bot_step);

        // Moving 5 steps (from 1 to 6) must be blocked by the blockade at step 4!
        let moves = legal_moves(&g.pawns, Side::Player, 5, 5, false);
        // Since pawn 1 is still in Nest, roll 5 exits Nest; test with all out instead:
        g.pawns[0] = [PawnPos::Track(1), PawnPos::Goal, PawnPos::Goal, PawnPos::Goal];
        let blocked_moves = legal_moves(&g.pawns, Side::Player, 5, 5, false);
        assert!(blocked_moves.is_empty(), "blockade must stop passing over it");
        assert!(!moves.is_empty());

        // Single enemy on non-safe square (step 3 -> outer square (17+3)%68 = 20, 20%17=3 not safe) -> capture + 20!
        let foe_sq = (PLAYER_START + 3) % TRACK_LEN;
        let foe_bot_step = ((foe_sq + TRACK_LEN - BOT_START) % TRACK_LEN) as u8;
        g.pawns[0] = [PawnPos::Track(1), PawnPos::Track(10), PawnPos::Goal, PawnPos::Goal];
        g.pawns[1] = [PawnPos::Track(foe_bot_step), PawnPos::Nest, PawnPos::Nest, PawnPos::Nest];
        g.turn = Side::Player;
        g.phase = TurnPhase::NeedRoll;
        g.apply_roll(2, false);
        let cap_mv = g.legal.iter().find(|m| m.pawn == 0).unwrap();
        assert_eq!(cap_mv.captures, Some((Side::Bot, 0)));
        g.player_pick(0, false).unwrap();
        assert_eq!(g.pawns[1][0], PawnPos::Nest, "captured enemy must return to Nest");
        assert_eq!(g.bonus_steps, Some(20), "capture must grant +20 bonus move");
        assert_eq!(g.phase, TurnPhase::ChooseMove);
    }

    #[test]
    fn three_sixes_penalty_sends_last_moved_piece_back_to_nest() {
        let mut g = ParchisGame::default().with_seed(13);
        g.pawns[0] = [PawnPos::Track(10), PawnPos::Nest, PawnPos::Nest, PawnPos::Nest];
        g.turn = Side::Player;
        g.phase = TurnPhase::NeedRoll;
        g.apply_roll(6, false);
        g.player_pick(0, false).unwrap();
        assert_eq!(g.sixes, 1);
        g.apply_roll(6, false);
        g.player_pick(0, false).unwrap();
        assert_eq!(g.sixes, 2);
        // 3rd consecutive 6 sends pawn 0 back to Nest and passes turn to Bot!
        g.apply_roll(6, false);
        assert_eq!(g.pawns[0][0], PawnPos::Nest);
        assert_eq!(g.turn, Side::Bot);
    }

    #[test]
    fn new_round_alternates_starter_and_bot_plays_cleanly() {
        let mut g = ParchisGame::default().with_seed(19);
        assert!(!g.bot_starts);
        assert_eq!(g.turn, Side::Player);
        let open = g.new_round(false).expect("bot should open alternating round");
        assert!(g.bot_starts);
        assert_eq!(g.turn, Side::Bot);
        assert!(open.think_delay_ms.is_some());
        let step1 = g.step_bot(false).expect("bot must roll cleanly");
        assert!(!step1.finished);
    }
}
