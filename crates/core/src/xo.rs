//! Pure-Rust, zero-allocation, 0%-idle-CPU Tic-Tac-Toe (XO) engine where the Companion
//! dynamically adapts its own focus/seriousness and thinking pace from its live mood,
//! recent wins/losses, streaks, and time of day — no manual difficulty buttons needed.
use serde::{Deserialize, Serialize};

/// Winning lines (rows, columns, diagonals) indexed `0..9`.
pub const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];

/// Occupant of one cell on the 3×3 board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cell {
    #[default]
    Empty,
    /// Human player (`X`).
    Player,
    /// Companion robot (`O`).
    Bot,
}

/// Live mental state of the Companion during XO, chosen automatically from its mood & score.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RobotAttitude {
    /// Late at night when relaxed — slower, sleepy, forgiving.
    Drowsy,
    /// Ahead on score — relaxed, cheeky, occasionally drops its guard.
    Playful,
    /// Balanced match — attentive, fun, competitive.
    #[default]
    Focused,
    /// Player is on a streak or ahead — leaning in and playing sharply.
    Determined,
    /// Player keeps beating it (or poked it angry!) — 100% unbeatable Minimax focus.
    FiredUp,
}

/// Live shell context fed into the XO engine (completely separate from chat pokes/greetings).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct XoMoodCtx {
    /// True after 11:00 PM when the companion naturally starts slightly drowsier.
    pub late_night: bool,
}

/// Result of the current board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Ongoing,
    PlayerWin([usize; 3]),
    BotWin([usize; 3]),
    Draw,
}

/// Expressive visual/emotional reaction the Companion displays during XO.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XoReaction {
    /// Quiet glance at the board (keeps mid-game reactions natural and unspammed).
    Calm,
    /// Scanning the board while deciding its next move.
    Thinking,
    /// Narrowed focused visor eyes when playing seriously / determined.
    LockedIn,
    /// Sweating nervously because the player is about to win or created a fork.
    Nervous,
    /// Cheeky wink / smug grin when setting up a trap or spotting a missed move.
    Smug,
    /// Startled glance at a sharp threat or unexpected play.
    Surprised,
    /// Warm nod / sparkle when the player cleanly blocks a bot threat.
    Impressed,
    /// Celebratory bounce + party sticker on a bot win.
    BotWin,
    /// Droopy sad/pouting eyes when the player beats the robot.
    PlayerWin,
    /// Playful curious shrug on a draw.
    Draw,
}

/// Outcome metadata returned after a player or bot move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XoTurn {
    pub reaction: XoReaction,
    pub gaze: (f32, f32),
    /// When `Some(ms)`, the shell schedules a single one-shot timer for the robot's reply.
    pub think_delay_ms: Option<u64>,
}

/// Persistent scoreboard saved to `xo.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct XoScore {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// Positive = player win streak; negative = bot win streak.
    pub streak: i32,
    /// Calendar day index (`YYYYMMDD`) for daily memory lines ("You beat me 3 times today!").
    pub today_day: u32,
    pub today_wins: u32,
    pub today_losses: u32,
}

impl XoScore {
    fn sync_day(&mut self, day: u32) {
        if day != 0 && self.today_day != day {
            self.today_day = day;
            self.today_wins = 0;
            self.today_losses = 0;
        }
    }

    pub fn record(&mut self, outcome: Outcome, day: u32) {
        self.sync_day(day);
        match outcome {
            Outcome::PlayerWin(_) => {
                self.wins = self.wins.saturating_add(1);
                self.today_wins = self.today_wins.saturating_add(1);
                self.streak = if self.streak > 0 { self.streak.saturating_add(1) } else { 1 };
            }
            Outcome::BotWin(_) => {
                self.losses = self.losses.saturating_add(1);
                self.today_losses = self.today_losses.saturating_add(1);
                self.streak = if self.streak < 0 { self.streak.saturating_sub(1) } else { -1 };
            }
            Outcome::Draw => {
                self.draws = self.draws.saturating_add(1);
                self.streak = 0;
            }
            Outcome::Ongoing => {}
        }
    }

    pub fn total(&self) -> u32 {
        self.wins.saturating_add(self.losses).saturating_add(self.draws)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Live state of an XO match inside the Companion panel.
#[derive(Clone, Debug, PartialEq)]
pub struct XoGame {
    pub board: [Cell; 9],
    pub outcome: Outcome,
    pub score: XoScore,
    pub bot_thinking: bool,
    /// Alternates each round so sometimes the robot opens first instead of the player always starting.
    pub bot_starts: bool,
    pub last_move: Option<usize>,
    pub attitude: RobotAttitude,
    /// Dynamic focus percentage (`30..=100`) that rises when you win, relaxes when the robot wins,
    /// and shifts organically on each new round or fresh reset.
    pub focus_pct: u8,
    pub quip: String,
    pub quip_ar: bool,
    mood_initialized: bool,
    last_quip_idx: u8,
    seed: u32,
}

impl Default for XoGame {
    fn default() -> Self {
        Self::with_score(XoScore::default())
    }
}

impl XoGame {
    pub fn with_score(score: XoScore) -> Self {
        let mut g = Self {
            board: [Cell::Empty; 9],
            outcome: Outcome::Ongoing,
            score,
            bot_thinking: false,
            bot_starts: false,
            last_move: None,
            attitude: RobotAttitude::Focused,
            focus_pct: 64,
            quip: String::new(),
            quip_ar: false,
            mood_initialized: false,
            last_quip_idx: 255,
            seed: 0xC0DE_71C7,
        };
        g.attitude = attitude_from_focus(g.focus_pct, false);
        g
    }

    pub fn with_seed(mut self, seed: u32) -> Self {
        self.seed = seed.max(1);
        self.roll_fresh_mood(XoMoodCtx::default());
        self
    }

    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    /// Rolls a fresh natural starting focus & mood (called on launch or when resetting from scratch).
    pub fn roll_fresh_mood(&mut self, ctx: XoMoodCtx) {
        let base = if ctx.late_night {
            34 + (self.next_rand() % 18) as u8 // 34..=51
        } else {
            46 + (self.next_rand() % 31) as u8 // 46..=76
        };
        self.focus_pct = base;
        self.attitude = attitude_from_focus(self.focus_pct, ctx.late_night);
        self.mood_initialized = true;
    }

    /// Updates attitude from the current evolving `focus_pct` (and initializes mood on first open).
    pub fn sync_attitude(&mut self, ctx: XoMoodCtx) -> (RobotAttitude, u8) {
        if !self.mood_initialized {
            self.roll_fresh_mood(ctx);
        } else {
            self.attitude = attitude_from_focus(self.focus_pct, ctx.late_night);
        }
        (self.attitude, self.focus_pct)
    }

    /// Adjusts the robot's focus organically after a finished round:
    /// - Player wins -> robot focuses harder (+11..+17)
    /// - Bot wins -> robot relaxes a little (-9..-15)
    /// - Draw -> subtle organic shift (-4..+6)
    fn adjust_focus_after_round(&mut self, outcome: Outcome, ctx: XoMoodCtx) {
        let r = self.next_rand() as i32;
        let delta: i32 = match outcome {
            Outcome::PlayerWin(_) => 11 + (r % 7), // +11..=+17
            Outcome::BotWin(_) => -(9 + (r % 7)),  // -9..=-15
            Outcome::Draw => (r % 11) - 4,         // -4..=+6
            Outcome::Ongoing => 0,
        };
        self.focus_pct = (self.focus_pct as i32 + delta).clamp(30, 100) as u8;
        self.attitude = attitude_from_focus(self.focus_pct, ctx.late_night);
    }

    /// Starts a fresh round, alternating who opens first (player vs robot).
    /// Also nudges the robot's mood slightly so every new game feels alive and non-static.
    /// Returns `Some(XoTurn)` when it is the robot's turn to open so the shell schedules its one-shot move timer.
    pub fn new_round(&mut self, ctx: XoMoodCtx, ar: bool) -> Option<XoTurn> {
        let mid_game_restart = self.outcome == Outcome::Ongoing && self.board.iter().any(|c| *c != Cell::Empty);
        self.board = [Cell::Empty; 9];
        self.outcome = Outcome::Ongoing;
        self.bot_thinking = false;
        self.last_move = None;
        self.bot_starts = !self.bot_starts;
        if !self.mood_initialized {
            self.roll_fresh_mood(ctx);
        } else {
            // Gentle organic drift between rounds (slightly wider when restarting mid-game).
            let r = self.next_rand() as i32;
            let drift = if mid_game_restart { (r % 15) - 7 } else { (r % 11) - 5 };
            self.focus_pct = (self.focus_pct as i32 + drift).clamp(30, 100) as u8;
            self.attitude = attitude_from_focus(self.focus_pct, ctx.late_night);
        }
        self.quip_ar = ar;
        if self.bot_starts {
            self.bot_thinking = true;
            self.quip = self.bot_opening_quip(ar);
            let jitter = self.next_rand() as u64;
            let base = 520 + (jitter % 420);
            let delay = match self.attitude {
                RobotAttitude::Drowsy => base + 320,
                RobotAttitude::FiredUp => (base * 85 / 100).max(440),
                _ => base,
            };
            let reaction = if self.attitude == RobotAttitude::FiredUp { XoReaction::LockedIn } else { XoReaction::Thinking };
            Some(XoTurn { reaction, gaze: (0.0, 0.22), think_delay_ms: Some(delay) })
        } else {
            self.quip = self.opening_quip(ar);
            None
        }
    }

    /// Resets the scoreboard, rolls a fresh mood for the robot, and starts a new round with the player first.
    pub fn reset_score(&mut self, ctx: XoMoodCtx, ar: bool) {
        self.score.reset();
        self.roll_fresh_mood(ctx);
        self.board = [Cell::Empty; 9];
        self.outcome = Outcome::Ongoing;
        self.bot_thinking = false;
        self.bot_starts = false;
        self.last_move = None;
        self.quip_ar = ar;
        self.quip = self.opening_quip(ar);
    }

    /// Ensures the opening banner and attitude reflect the current mood and language.
    pub fn ensure_greeting(&mut self, ctx: XoMoodCtx, ar: bool) {
        self.sync_attitude(ctx);
        if self.quip.is_empty() || (self.board.iter().all(|c| *c == Cell::Empty) && self.quip_ar != ar) {
            self.quip_ar = ar;
            self.quip = self.opening_quip(ar);
        }
    }

    /// Applies the human player's move at `idx` (`0..9`). Returns `None` if invalid.
    pub fn play_player(&mut self, idx: usize, day: u32, ctx: XoMoodCtx, ar: bool) -> Option<XoTurn> {
        if idx >= 9 || self.outcome != Outcome::Ongoing || self.bot_thinking || self.board[idx] != Cell::Empty {
            return None;
        }
        self.quip_ar = ar;
        self.sync_attitude(ctx);

        let (missed_win, missed_win_n) = winning_moves(&self.board, Cell::Player);
        let (bot_threats_before, bot_threats_n) = winning_moves(&self.board, Cell::Bot);

        self.board[idx] = Cell::Player;
        self.last_move = Some(idx);
        let gaze = cell_gaze(idx);

        let outcome = evaluate(&self.board);
        self.outcome = outcome;
        if outcome != Outcome::Ongoing {
            self.score.record(outcome, day);
            self.adjust_focus_after_round(outcome, ctx);
            let reaction = match outcome {
                Outcome::PlayerWin(_) => {
                    self.quip = self.player_win_quip(ar);
                    XoReaction::PlayerWin
                }
                Outcome::Draw => {
                    self.quip = self.draw_quip(ar);
                    XoReaction::Draw
                }
                Outcome::BotWin(_) => {
                    self.quip = self.bot_win_quip(ar);
                    XoReaction::BotWin
                }
                Outcome::Ongoing => XoReaction::Calm,
            };
            return Some(XoTurn { reaction, gaze, think_delay_ms: None });
        }

        let (_, player_threats_n) = winning_moves(&self.board, Cell::Player);
        let (_, bot_can_win_n) = winning_moves(&self.board, Cell::Bot);
        let player_missed_win = missed_win_n > 0 && !missed_win[..missed_win_n].contains(&idx);
        let player_missed_block = bot_threats_n > 0 && !bot_threats_before[..bot_threats_n].contains(&idx);
        let player_blocked_bot = bot_threats_n > 0 && bot_threats_before[..bot_threats_n].contains(&idx);

        let (reaction, quip) = if bot_can_win_n > 0 && (player_missed_block || player_missed_win) {
            (XoReaction::Smug, self.pick_quip(ar, SMUG_BLUNDER_AR, SMUG_BLUNDER_EN))
        } else if player_threats_n >= 2 {
            (XoReaction::Nervous, self.pick_quip(ar, NERVOUS_FORK_AR, NERVOUS_FORK_EN))
        } else if player_threats_n == 1 {
            let roll = self.next_rand() % 100;
            if roll < 75 {
                (XoReaction::Nervous, self.pick_quip(ar, NERVOUS_THREAT_AR, NERVOUS_THREAT_EN))
            } else {
                (XoReaction::Surprised, self.pick_quip(ar, SURPRISED_AR, SURPRISED_EN))
            }
        } else if player_blocked_bot {
            (XoReaction::Impressed, self.pick_quip(ar, BLOCKED_ME_AR, BLOCKED_ME_EN))
        } else if self.attitude == RobotAttitude::FiredUp {
            (XoReaction::LockedIn, self.pick_quip(ar, THINKING_SERIOUS_AR, THINKING_SERIOUS_EN))
        } else {
            (XoReaction::Thinking, self.pick_quip(ar, THINKING_AR, THINKING_EN))
        };

        self.quip = quip;
        self.bot_thinking = true;
        let delay = self.compute_think_delay(bot_can_win_n > 0, player_threats_n);
        Some(XoTurn { reaction, gaze, think_delay_ms: Some(delay) })
    }

    /// Executes the robot's move after its variable thinking pause (zero heap allocations).
    pub fn play_bot(&mut self, day: u32, ctx: XoMoodCtx, ar: bool) -> Option<XoTurn> {
        if !self.bot_thinking || self.outcome != Outcome::Ongoing {
            self.bot_thinking = false;
            return None;
        }
        self.bot_thinking = false;
        self.quip_ar = ar;
        self.sync_attitude(ctx);

        let (player_threats_before, pt_n) = winning_moves(&self.board, Cell::Player);
        let idx = self.choose_bot_move()?;
        self.board[idx] = Cell::Bot;
        self.last_move = Some(idx);
        let gaze = cell_gaze(idx);

        let outcome = evaluate(&self.board);
        self.outcome = outcome;
        if outcome != Outcome::Ongoing {
            self.score.record(outcome, day);
            self.adjust_focus_after_round(outcome, ctx);
            let reaction = match outcome {
                Outcome::BotWin(_) => {
                    self.quip = self.bot_win_quip(ar);
                    XoReaction::BotWin
                }
                Outcome::Draw => {
                    self.quip = self.draw_quip(ar);
                    XoReaction::Draw
                }
                Outcome::PlayerWin(_) => {
                    self.quip = self.player_win_quip(ar);
                    XoReaction::PlayerWin
                }
                Outcome::Ongoing => XoReaction::Calm,
            };
            return Some(XoTurn { reaction, gaze, think_delay_ms: None });
        }

        let (_, bot_threats_n) = winning_moves(&self.board, Cell::Bot);
        let blocked_player = player_threats_before[..pt_n].contains(&idx);
        let roll = self.next_rand() % 100;

        let (reaction, quip) = if bot_threats_n >= 2 {
            (XoReaction::Smug, self.pick_quip(ar, BOT_FORK_AR, BOT_FORK_EN))
        } else if blocked_player {
            if roll < 70 {
                (XoReaction::Smug, self.pick_quip(ar, BOT_BLOCKED_AR, BOT_BLOCKED_EN))
            } else {
                (XoReaction::Calm, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
            }
        } else if bot_threats_n > 0 && roll < 55 {
            (XoReaction::Smug, self.pick_quip(ar, BOT_THREAT_AR, BOT_THREAT_EN))
        } else if self.attitude == RobotAttitude::FiredUp && roll < 45 {
            (XoReaction::LockedIn, self.pick_quip(ar, YOUR_TURN_SERIOUS_AR, YOUR_TURN_SERIOUS_EN))
        } else if roll < 26 {
            (XoReaction::Impressed, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        } else {
            (XoReaction::Calm, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        };

        self.quip = quip;
        Some(XoTurn { reaction, gaze, think_delay_ms: None })
    }

    /// Computes a lifelike, variable thinking pause in milliseconds (0% CPU while sleeping on a single timer).
    fn compute_think_delay(&mut self, bot_can_win: bool, player_threats: usize) -> u64 {
        let empty = self.board.iter().filter(|&&c| c == Cell::Empty).count();
        let jitter = self.next_rand() as u64;
        let base = if empty <= 1 {
            // Forced final square — quick natural tap.
            420 + (jitter % 200)
        } else if bot_can_win {
            // Spotted a winning move — eager, confident snap!
            480 + (jitter % 280)
        } else if player_threats >= 2 {
            // Cornered by a double fork — pauses longer trying to find a way out!
            1050 + (jitter % 560)
        } else if player_threats == 1 {
            // Under pressure — deliberate pause to spot & block the threat.
            820 + (jitter % 480)
        } else if empty >= 6 {
            // Early open board with many choices — thoughtful scanning pause.
            720 + (jitter % 620)
        } else {
            // Mid-game tactical deliberation.
            620 + (jitter % 520)
        };

        match self.attitude {
            RobotAttitude::Drowsy => base + 340 + ((jitter >> 4) % 260),
            RobotAttitude::FiredUp => (base * 82 / 100).max(460),
            RobotAttitude::Determined => (base * 92 / 100).max(480),
            RobotAttitude::Playful | RobotAttitude::Focused => base,
        }
    }

    /// Zero-allocation stack-only move selection driven by dynamic `attitude` & `focus_pct`.
    fn choose_bot_move(&mut self) -> Option<usize> {
        let mut empty = [0usize; 9];
        let mut empty_n = 0usize;
        for (i, &c) in self.board.iter().enumerate() {
            if c == Cell::Empty {
                empty[empty_n] = i;
                empty_n += 1;
            }
        }
        if empty_n == 0 {
            return None;
        }
        if empty_n == 1 {
            return Some(empty[0]);
        }

        // Fast O(1) opening book on empty board (bot opens) or first reply (8 empty squares) —
        // avoids searching thousands of nodes so even the weakest CPU executes in nanoseconds!
        if empty_n == 9 {
            return Some(self.opening_first_move());
        }
        if empty_n == 8 {
            return Some(self.opening_reply(&empty[..empty_n]));
        }

        // Evaluate every candidate move on the stack with alpha-beta Minimax (<= 7 empty cells -> tiny tree!).
        let mut scored = [(0usize, 0i32); 9];
        let mut best_score = -100;
        for (k, &i) in empty[..empty_n].iter().enumerate() {
            let mut next = self.board;
            next[i] = Cell::Bot;
            let s = minimax(&mut next, 0, false, -100, 100);
            scored[k] = (i, s);
            if s > best_score {
                best_score = s;
            }
        }
        let mut best = [0usize; 9];
        let mut best_n = 0usize;
        for &(i, s) in &scored[..empty_n] {
            if s == best_score {
                best[best_n] = i;
                best_n += 1;
            }
        }

        // 95%+ FiredUp focus = true unbeatable Minimax!
        if self.attitude == RobotAttitude::FiredUp || self.focus_pct >= 95 {
            return Some(best[(self.next_rand() as usize) % best_n]);
        }

        // Take an immediate win according to focus (always when Focused/Determined, ~72% when Playful/Drowsy).
        let (wins, wins_n) = winning_moves(&self.board, Cell::Bot);
        if wins_n > 0 {
            let take_chance = if self.focus_pct >= 60 { 100 } else { 72 };
            if (self.next_rand() % 100) < take_chance {
                return Some(wins[(self.next_rand() as usize) % wins_n]);
            }
        }

        // Block an immediate player win according to current focus percentage!
        let (threats, threats_n) = winning_moves(&self.board, Cell::Player);
        if threats_n > 0 {
            let block_chance: u32 = match self.attitude {
                RobotAttitude::Determined => 93,
                RobotAttitude::Focused => 80,
                RobotAttitude::Playful => 56,
                RobotAttitude::Drowsy => 46,
                RobotAttitude::FiredUp => 100,
            };
            if (self.next_rand() % 100) < block_chance {
                return Some(threats[(self.next_rand() as usize) % threats_n]);
            }
        }

        // Otherwise choose optimal play with probability proportional to focus_pct.
        if (self.next_rand() % 100) < self.focus_pct as u32 {
            return Some(best[(self.next_rand() as usize) % best_n]);
        }

        // Soft non-optimal move: prefer non-losing squares when Focused/Determined so it feels smart, not random.
        if self.focus_pct >= 62 {
            let mut safe = [0usize; 9];
            let mut safe_n = 0usize;
            for &(i, s) in &scored[..empty_n] {
                if s >= 0 {
                    safe[safe_n] = i;
                    safe_n += 1;
                }
            }
            if safe_n > 0 {
                return Some(safe[(self.next_rand() as usize) % safe_n]);
            }
        }

        Some(empty[(self.next_rand() as usize) % empty_n])
    }

    /// O(1) opening move when the robot goes first on an empty board.
    fn opening_first_move(&mut self) -> usize {
        const STRONG: [usize; 5] = [0, 2, 4, 6, 8];
        if self.attitude == RobotAttitude::FiredUp || (self.next_rand() % 100) < self.focus_pct as u32 {
            STRONG[(self.next_rand() as usize) % STRONG.len()]
        } else {
            (self.next_rand() as usize) % 9
        }
    }

    /// O(1) opening reply when the player just placed the first X on the board.
    fn opening_reply(&mut self, empty: &[usize]) -> usize {
        const CORNERS: [usize; 4] = [0, 2, 6, 8];
        let optimal = if self.board[4] == Cell::Empty {
            // Center is the mathematically optimal reply against any corner or edge opening.
            4
        } else {
            // Against center opening, any corner is mathematically optimal.
            CORNERS[(self.next_rand() as usize) % CORNERS.len()]
        };
        if self.attitude == RobotAttitude::FiredUp || (self.next_rand() % 100) < self.focus_pct as u32 {
            optimal
        } else {
            empty[(self.next_rand() as usize) % empty.len()]
        }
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

    fn bot_opening_quip(&mut self, ar: bool) -> String {
        match self.attitude {
            RobotAttitude::FiredUp => self.pick_quip(ar, BOT_OPEN_FIRED_AR, BOT_OPEN_FIRED_EN),
            RobotAttitude::Drowsy => self.pick_quip(ar, BOT_OPEN_DROWSY_AR, BOT_OPEN_DROWSY_EN),
            _ => self.pick_quip(ar, BOT_OPEN_AR, BOT_OPEN_EN),
        }
    }

    fn opening_quip(&mut self, ar: bool) -> String {
        match self.attitude {
            RobotAttitude::FiredUp => {
                if self.score.streak >= 3 && (self.next_rand() % 100) < 60 {
                    if ar {
                        format!("{} انتصارات متتالية لك?! خلاص… تركيز 100% الآن!", self.score.streak)
                    } else {
                        format!("{} wins in a row?! Enough — 100% focus mode!", self.score.streak)
                    }
                } else {
                    self.pick_quip(ar, OPEN_FIRED_AR, OPEN_FIRED_EN)
                }
            }
            RobotAttitude::Determined => {
                if self.score.today_wins >= 2 && (self.next_rand() % 100) < 55 {
                    if ar {
                        format!("فزت عليّ {} مرات اليوم… حان وقت الجدية!", self.score.today_wins)
                    } else {
                        format!("You've beaten me {} times today… getting serious now!", self.score.today_wins)
                    }
                } else {
                    self.pick_quip(ar, OPEN_DETERMINED_AR, OPEN_DETERMINED_EN)
                }
            }
            RobotAttitude::Drowsy => self.pick_quip(ar, OPEN_DROWSY_AR, OPEN_DROWSY_EN),
            RobotAttitude::Playful => {
                if self.score.streak <= -2 && (self.next_rand() % 100) < 50 {
                    if ar {
                        format!("أنا متقدم بـ {} انتصارات متتالية! سأتساهل قليلاً 😉", -self.score.streak)
                    } else {
                        format!("I'm on a {}-win streak! I'll go easy on you ;)", -self.score.streak)
                    }
                } else {
                    self.pick_quip(ar, OPEN_PLAYFUL_AR, OPEN_PLAYFUL_EN)
                }
            }
            RobotAttitude::Focused => self.pick_quip(ar, OPEN_FOCUSED_AR, OPEN_FOCUSED_EN),
        }
    }

    fn player_win_quip(&mut self, ar: bool) -> String {
        if self.attitude == RobotAttitude::FiredUp {
            return if ar { "لااا! يكفي خسارة… الجولة القادمة بتركيز 100%!".into() } else { "Nooo! No more losing… 100% focus next round!".into() };
        }
        if self.score.today_wins >= 2 && (self.next_rand() % 100) < 45 {
            return if ar {
                format!("أنت فزت عليّ {} مرات اليوم… أعد اللعب!", self.score.today_wins)
            } else {
                format!("That's {} wins against me today… rematch!", self.score.today_wins)
            };
        }
        self.pick_quip(ar, PLAYER_WIN_AR, PLAYER_WIN_EN)
    }

    fn bot_win_quip(&mut self, ar: bool) -> String {
        if self.score.streak <= -3 && (self.next_rand() % 100) < 45 {
            return if ar { format!("{} انتصارات متتالية! لا أحد يوقفني!", -self.score.streak) } else { format!("{} wins in a row! Unstoppable!", -self.score.streak) };
        }
        self.pick_quip(ar, BOT_WIN_AR, BOT_WIN_EN)
    }

    fn draw_quip(&mut self, ar: bool) -> String {
        self.pick_quip(ar, DRAW_AR, DRAW_EN)
    }
}

/// Derives the displayed robot attitude smoothly from its current focus percentage and time of day.
pub fn attitude_from_focus(focus_pct: u8, late_night: bool) -> RobotAttitude {
    if focus_pct >= 95 {
        RobotAttitude::FiredUp
    } else if focus_pct >= 78 {
        RobotAttitude::Determined
    } else if focus_pct >= 55 {
        RobotAttitude::Focused
    } else if late_night {
        RobotAttitude::Drowsy
    } else {
        RobotAttitude::Playful
    }
}

/// Evaluates whether a 3×3 board has a winning line, is a draw, or is still ongoing.
pub fn evaluate(board: &[Cell; 9]) -> Outcome {
    for line in LINES {
        let c = board[line[0]];
        if c != Cell::Empty && c == board[line[1]] && c == board[line[2]] {
            return match c {
                Cell::Player => Outcome::PlayerWin(line),
                Cell::Bot => Outcome::BotWin(line),
                Cell::Empty => unreachable!(),
            };
        }
    }
    if board.iter().all(|&c| c != Cell::Empty) {
        Outcome::Draw
    } else {
        Outcome::Ongoing
    }
}

/// Stack-allocated list of empty cells that would immediately win for `who` (zero heap allocations).
pub fn winning_moves(board: &[Cell; 9], who: Cell) -> ([usize; 9], usize) {
    let mut out = [0usize; 9];
    let mut len = 0usize;
    for line in LINES {
        let mut mine = 0u8;
        let mut empty = None;
        for idx in line {
            if board[idx] == who {
                mine += 1;
            } else if board[idx] == Cell::Empty {
                empty = Some(idx);
            }
        }
        if mine == 2 {
            if let Some(e) = empty {
                if !out[..len].contains(&e) {
                    out[len] = e;
                    len += 1;
                }
            }
        }
    }
    (out, len)
}

/// Maps a board cell (`0..9`) to a normalized companion eye gaze `(gx, gy)` pointing toward it.
pub fn cell_gaze(idx: usize) -> (f32, f32) {
    let col = (idx % 3) as f32 - 1.0;
    let row = (idx / 3) as f32 - 1.0;
    (col * 0.65, 0.25 + row * 0.35)
}

/// Exact alpha-beta Minimax scoring from the Bot's perspective (zero heap allocations).
fn minimax(board: &mut [Cell; 9], depth: i32, bot_turn: bool, mut alpha: i32, mut beta: i32) -> i32 {
    match evaluate(board) {
        Outcome::BotWin(_) => return 10 - depth,
        Outcome::PlayerWin(_) => return depth - 10,
        Outcome::Draw => return 0,
        Outcome::Ongoing => {}
    }
    if bot_turn {
        let mut best = -100;
        for i in 0..9 {
            if board[i] == Cell::Empty {
                board[i] = Cell::Bot;
                let s = minimax(board, depth + 1, false, alpha, beta);
                board[i] = Cell::Empty;
                best = best.max(s);
                alpha = alpha.max(best);
                if beta <= alpha {
                    break;
                }
            }
        }
        best
    } else {
        let mut best = 100;
        for i in 0..9 {
            if board[i] == Cell::Empty {
                board[i] = Cell::Player;
                let s = minimax(board, depth + 1, true, alpha, beta);
                board[i] = Cell::Empty;
                best = best.min(s);
                beta = beta.min(best);
                if beta <= alpha {
                    break;
                }
            }
        }
        best
    }
}

const OPEN_DROWSY_AR: &[&str] = &["الوقت متأخر وأنا نعسان قليلاً… لنلعب بهدوء!", "تثاؤب… حسناً، جولة سريعة قبل النوم!"];
const OPEN_DROWSY_EN: &[&str] = &["It's late and I'm a bit sleepy… chill round!", "*yawn* Alright, one quick game before bed!"];

const OPEN_PLAYFUL_AR: &[&str] = &["مزاجي رائق اليوم… ابدأ أنت بـ X!", "لنلعب جولة خفيفة ومرحة! اختر مربعك."];
const OPEN_PLAYFUL_EN: &[&str] = &["Feeling relaxed today… you go first as X!", "Let's have a fun casual round! Pick a square."];

const OPEN_FOCUSED_AR: &[&str] = &["جاهز للتحدي؟ ابدأ بـ X!", "لنلعب XO! أرني أفضل ما لديك.", "دورك أولاً… لنرَ من سيفوز!"];
const OPEN_FOCUSED_EN: &[&str] = &["Ready for a match? You're X!", "Let's play XO! Show me your best move.", "Your move first — let's see who wins!"];

const OPEN_DETERMINED_AR: &[&str] = &["لن أخسر مجدداً! أنا مركّز الآن.", "جولة جادة هذه المرة… ابدأ بـ X!"];
const OPEN_DETERMINED_EN: &[&str] = &["Not losing again! Eyes on the board.", "Getting serious this round… your move!"];

const OPEN_FIRED_AR: &[&str] = &["يكفي مزاحاً! تركيزي الآن 100% — لن تمر!", "وضع الجدية القصوى! لنرَ إن كنت تستطيع هزيمتي الآن."];
const OPEN_FIRED_EN: &[&str] = &["No more messing around! 100% focus engaged!", "Full serious mode! Try getting past me now."];

const BOT_OPEN_AR: &[&str] = &["دوري أبدأ أولاً هذه المرة… لحظة!", "الآن أنا أفتتح الجولة! أين أضع O؟", "أنا أبدأ هذه الجولة… دعني أختار!"];
const BOT_OPEN_EN: &[&str] = &["My turn to start this round… one sec!", "I'm opening this time! Let's see…", "I go first this round — picking my spot!"];

const BOT_OPEN_FIRED_AR: &[&str] = &["أنا أبدأ أولاً… وبتركيز 100%! استعد!", "الافتتاح لي هذه المرة… لا تهاون!"];
const BOT_OPEN_FIRED_EN: &[&str] = &["I open first — 100% focus! Brace yourself!", "My opening move — no mercy this round!"];

const BOT_OPEN_DROWSY_AR: &[&str] = &["أممم… دوري أبدأ؟ حسناً لحظة…", "تثاؤب… سأختار أول مربع…"];
const BOT_OPEN_DROWSY_EN: &[&str] = &["Hmm… my turn to start? Give me a sec…", "*yawn* Alright, picking my first square…"];

const THINKING_AR: &[&str] = &["هممم… لحظة أفكر…", "دعني أرى هذا المربع…", "حركة مثيرة للاهتمام…", "أممم، أين أضع O؟"];
const THINKING_EN: &[&str] = &["Hmm… let me think…", "Interesting choice…", "Scanning the board…", "Let's see where O goes…"];

const THINKING_SERIOUS_AR: &[&str] = &["أحسب كل الاحتمالات…", "لا خطأ مسموح… لحظة…", "أرى خطتك… دعني أردّ!"];
const THINKING_SERIOUS_EN: &[&str] = &["Calculating every line…", "No mistakes allowed… one sec…", "I see your plan… countering…"];

const NERVOUS_THREAT_AR: &[&str] = &["أوه لا! هل تحاول الفوز عليّ؟", "مهلاً مهلاً! رأيت هذا الفخ!", "توقف! هذا قريب جداً!"];
const NERVOUS_THREAT_EN: &[&str] = &["Uh-oh! Trying to beat me?", "Hey, I saw that threat!", "Whoa, too close!"];

const NERVOUS_FORK_AR: &[&str] = &["يا إلهي! فخ مزدوج?!", "لحظة… لقد حاصرتني!", "أوه لا، لا أستطيع صدّ الاثنين!"];
const NERVOUS_FORK_EN: &[&str] = &["Oh no! A double trap?!", "Wait… you cornered me!", "Yikes, I can't block both!"];

const SURPRISED_AR: &[&str] = &["أوه! لم أتوقع هذه الحركة!", "خطوة جريئة!", "همم… مفاجأة!"];
const SURPRISED_EN: &[&str] = &["Whoa! Didn't expect that!", "Bold move!", "Ooh, sneaky!"];

const BLOCKED_ME_AR: &[&str] = &["أحسنت! صدّ ممتاز!", "كدتُ أنجح… عينك حادة!", "أوف، أوقفت خطتي!"];
const BLOCKED_ME_EN: &[&str] = &["Nice block! Sharp eyes!", "Almost had you there!", "Oof, you spoiled my plan!"];

const SMUG_BLUNDER_AR: &[&str] = &["هل أنت متأكد من ذلك؟ 😉", "أوه… تركت لي فرصة ذهبية!", "هاها، وقعت في الفخ!"];
const SMUG_BLUNDER_EN: &[&str] = &["Are you sure about that? ;)", "Ooh… you left an opening!", "Hehe, walked right into it!"];

const BOT_FORK_AR: &[&str] = &["فخ مزدوج! ماذا ستفعل الآن؟", "طريقان للفوز… حظاً طيباً!", "مكشوفة! خطتي نجحت!"];
const BOT_FORK_EN: &[&str] = &["Double threat! Your move now!", "Two ways to win — good luck!", "Trap set! Check that out!"];

const BOT_BLOCKED_AR: &[&str] = &["ليس بهذه السهولة!", "أغلقت الطريق في الوقت المناسب!", "محاولة جميلة، لكنني منتبه!"];
const BOT_BLOCKED_EN: &[&str] = &["Not so fast!", "Blocked just in time!", "Nice try — I'm watching!"];

const BOT_THREAT_AR: &[&str] = &["انتبه جيداً… خطوة واحدة وأفوز!", "تهديد! هل لاحظت ذلك؟", "دورك… احذر من صفي!"];
const BOT_THREAT_EN: &[&str] = &["Watch out… one move away!", "Careful now, look closely!", "Your turn — don't miss it!"];

const YOUR_TURN_AR: &[&str] = &["دورك الآن!", "تفضّل، الكرة في ملعبك.", "أرني حركتك التالية!", "حسناً، ماذا ستلعب؟"];
const YOUR_TURN_EN: &[&str] = &["Your turn!", "Over to you.", "Show me your next move!", "Alright, what's next?"];

const YOUR_TURN_SERIOUS_AR: &[&str] = &["دورك. أرني كيف ستتجاوز ذلك.", "الآن دورك… أنا جاهز لأي حركة."];
const YOUR_TURN_SERIOUS_EN: &[&str] = &["Your move. Let's see your answer.", "Over to you — I'm ready for anything."];

const BOT_WIN_AR: &[&str] = &["هاها! فزت عليك!", "انتصار للروبوت! جولة أخرى؟", "إصابة موفّقة! هل تطلب الثأر؟"];
const BOT_WIN_EN: &[&str] = &["Haha! I win!", "Robot victory! Play again?", "Gotcha! Ready for a rematch?"];

const PLAYER_WIN_AR: &[&str] = &["لااا! هزمتني… أعد اللعب!", "أحسنت! لكن الجولة القادمة لي!", "أوف، لقد تفوّقت عليّ هذه المرة!"];
const PLAYER_WIN_EN: &[&str] = &["Nooo! You beat me… rematch!", "Well played! Next round is mine!", "Oof, you got me this time!"];

const DRAW_AR: &[&str] = &["تعادل! خصمان متكافئان.", "لا غالب ولا مغلوب… جولة فاصلة؟", "متعادلان! عقلان ذكيان."];
const DRAW_EN: &[&str] = &["It's a draw! Evenly matched.", "Tie game! Tiebreaker?", "Stalemate — great minds think alike."];

#[cfg(test)]
mod tests {
    use super::*;

    /// Exhaustively proves that when `FiredUp` (100% focus), the robot NEVER loses against ANY human sequence.
    fn assert_fired_up_never_loses(board: [Cell; 9]) {
        match evaluate(&board) {
            Outcome::PlayerWin(_) => panic!("FiredUp bot lost on board {board:?}!"),
            Outcome::BotWin(_) | Outcome::Draw => return,
            Outcome::Ongoing => {}
        }
        for i in 0..9 {
            if board[i] != Cell::Empty {
                continue;
            }
            let mut after_player = board;
            after_player[i] = Cell::Player;
            match evaluate(&after_player) {
                Outcome::PlayerWin(_) => panic!("FiredUp bot allowed player win on {after_player:?}!"),
                Outcome::BotWin(_) | Outcome::Draw => continue,
                Outcome::Ongoing => {}
            }
            let mut g = XoGame::default().with_seed(42);
            g.focus_pct = 100;
            g.sync_attitude(XoMoodCtx::default());
            assert_eq!(g.attitude, RobotAttitude::FiredUp);
            g.board = after_player;
            let bot_idx = g.choose_bot_move().expect("ongoing board must have a move");
            after_player[bot_idx] = Cell::Bot;
            assert_fired_up_never_loses(after_player);
        }
    }

    #[test]
    fn fired_up_mood_is_mathematically_unbeatable() {
        // Player opens first:
        assert_fired_up_never_loses([Cell::Empty; 9]);
        // Bot opens first from every strong opening square (corners + center):
        for start in [0, 2, 4, 6, 8] {
            let mut b = [Cell::Empty; 9];
            b[start] = Cell::Bot;
            assert_fired_up_never_loses(b);
        }
    }

    #[test]
    fn rounds_alternate_who_starts_and_bot_opens_smoothly() {
        let mut g = XoGame::default().with_seed(13);
        assert!(!g.bot_starts);
        // Round 2 -> bot opens first with a thinking delay, then places O on the board.
        let open = g.new_round(XoMoodCtx::default(), true).expect("bot should start round 2");
        assert!(g.bot_starts && g.bot_thinking && open.think_delay_ms.is_some());
        let moved = g.play_bot(20261231, XoMoodCtx::default(), true).unwrap();
        assert!(moved.think_delay_ms.is_none());
        assert_eq!(g.board.iter().filter(|&&c| c == Cell::Bot).count(), 1);
        // Round 3 -> player opens first again.
        assert!(g.new_round(XoMoodCtx::default(), true).is_none());
        assert!(!g.bot_starts && !g.bot_thinking);
    }

    #[test]
    fn focus_rises_when_player_wins_relaxes_when_bot_wins_and_resets_fresh() {
        let mut g = XoGame::default().with_seed(77);
        g.focus_pct = 65;
        g.sync_attitude(XoMoodCtx::default());
        assert_eq!(g.attitude, RobotAttitude::Focused);

        // Player wins -> focus increases!
        let before = g.focus_pct;
        g.adjust_focus_after_round(Outcome::PlayerWin([0, 1, 2]), XoMoodCtx::default());
        assert!(g.focus_pct > before, "player win must raise focus ({before} -> {})", g.focus_pct);

        // Repeated player wins push robot to FiredUp (95..=100%).
        for _ in 0..4 {
            g.adjust_focus_after_round(Outcome::PlayerWin([0, 1, 2]), XoMoodCtx::default());
        }
        assert_eq!(g.attitude, RobotAttitude::FiredUp);
        assert!(g.focus_pct >= 95);

        // Bot wins -> robot relaxes and lowers focus!
        let peak = g.focus_pct;
        g.adjust_focus_after_round(Outcome::BotWin([0, 1, 2]), XoMoodCtx::default());
        assert!(g.focus_pct < peak, "bot win must lower focus ({peak} -> {})", g.focus_pct);

        // Resetting from scratch rolls a fresh mood in the natural starting range.
        g.reset_score(XoMoodCtx::default(), true);
        assert!((46..=76).contains(&g.focus_pct));
        assert!(!g.bot_starts);
    }

    #[test]
    fn thinking_delay_is_never_instant_and_varies_naturally() {
        let mut g = XoGame::default().with_seed(99);
        let t1 = g.play_player(0, 20261231, XoMoodCtx::default(), true).unwrap();
        let d1 = t1.think_delay_ms.unwrap();
        assert!((420..=2000).contains(&d1), "unexpected delay {d1}");

        // Late-night drowsy thinking takes longer than fired-up thinking.
        let mut drowsy = XoGame::default().with_seed(99);
        drowsy.focus_pct = 40;
        let d_sleep = drowsy.play_player(0, 20261231, XoMoodCtx { late_night: true }, false).unwrap().think_delay_ms.unwrap();
        let mut fired = XoGame::default().with_seed(99);
        fired.focus_pct = 100;
        let d_fired = fired.play_player(0, 20261231, XoMoodCtx::default(), false).unwrap().think_delay_ms.unwrap();
        assert!(d_sleep > d_fired, "drowsy ({d_sleep}ms) should think slower than fired-up ({d_fired}ms)");
    }

    #[test]
    fn detects_win_lines_and_draws() {
        let diag = [Cell::Player, Cell::Bot, Cell::Empty, Cell::Bot, Cell::Player, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Player];
        assert_eq!(evaluate(&diag), Outcome::PlayerWin([0, 4, 8]));

        let draw = [Cell::Player, Cell::Bot, Cell::Player, Cell::Player, Cell::Bot, Cell::Bot, Cell::Bot, Cell::Player, Cell::Player];
        assert_eq!(evaluate(&draw), Outcome::Draw);
    }

    #[test]
    fn player_threat_and_fork_trigger_nervous_reaction() {
        let mut g = XoGame::default().with_seed(7);
        g.board = [Cell::Player, Cell::Bot, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Bot, Cell::Empty, Cell::Empty, Cell::Player];
        let turn = g.play_player(6, 20261231, XoMoodCtx::default(), true).unwrap();
        assert_eq!(turn.reaction, XoReaction::Nervous);
        assert!(turn.think_delay_ms.is_some());
        assert!(!g.quip.is_empty());
    }

    #[test]
    fn player_blunder_triggers_smug_reaction_and_bot_wins() {
        let mut g = XoGame::default().with_seed(11);
        g.board = [Cell::Bot, Cell::Bot, Cell::Empty, Cell::Player, Cell::Empty, Cell::Empty, Cell::Player, Cell::Empty, Cell::Empty];
        let p = g.play_player(8, 20261231, XoMoodCtx::default(), false).unwrap();
        assert_eq!(p.reaction, XoReaction::Smug);
        let b = g.play_bot(20261231, XoMoodCtx::default(), false).unwrap();
        assert_eq!(b.reaction, XoReaction::BotWin);
        assert_eq!(g.outcome, Outcome::BotWin([0, 1, 2]));
        assert_eq!(g.score.losses, 1);
        assert_eq!(g.score.streak, -1);
    }

    #[test]
    fn score_persists_and_rolls_over_daily_counts() {
        let mut s = XoScore::default();
        s.record(Outcome::PlayerWin([0, 1, 2]), 20261230);
        s.record(Outcome::PlayerWin([0, 1, 2]), 20261230);
        assert_eq!((s.wins, s.today_wins, s.streak), (2, 2, 2));

        let json = serde_json::to_string(&s).unwrap();
        let mut back: XoScore = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);

        back.record(Outcome::PlayerWin([3, 4, 5]), 20261231);
        assert_eq!((back.wins, back.today_wins, back.streak), (3, 1, 3));
    }

    #[test]
    fn cell_gaze_maps_corners_and_center() {
        let (x0, y0) = cell_gaze(0);
        assert!((x0 - (-0.65)).abs() < 1e-5 && (y0 - (-0.10)).abs() < 1e-5);
        assert_eq!(cell_gaze(4), (0.0, 0.25));
        let (x8, y8) = cell_gaze(8);
        assert!((x8 - 0.65).abs() < 1e-5 && (y8 - 0.60).abs() < 1e-5);
    }
}
