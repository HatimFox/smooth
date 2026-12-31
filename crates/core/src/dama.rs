//! Pure-Rust, 0%-idle-CPU Moroccan/Spanish 8×8 Dama (Draughts) engine with:
//! - Authentic 8×8 dark-square setup (12 vs 12, near-left square is light).
//! - Forward-only men (move & capture diagonally forward), crowning on the far row (ending a jump chain).
//! - Flying Kings ("Dama") moving & capturing across any distance along all 4 diagonals.
//! - Mandatory majority capture (must take a chain capturing the maximum number of enemy pieces).
//! - Fast node-capped Alpha-Beta Negamax AI (<5 ms even on weak CPUs) with hidden dynamic robot focus.
use serde::{Deserialize, Serialize};

pub const SIZE: usize = 8;

/// Which side owns a piece or has the current turn.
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
}

/// Occupant of one square on the 8×8 board.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Piece {
    #[default]
    Empty,
    PlayerMan,
    PlayerKing,
    BotMan,
    BotKing,
}

impl Piece {
    pub fn side(self) -> Option<Side> {
        match self {
            Piece::PlayerMan | Piece::PlayerKing => Some(Side::Player),
            Piece::BotMan | Piece::BotKing => Some(Side::Bot),
            Piece::Empty => None,
        }
    }

    pub fn is_king(self) -> bool {
        matches!(self, Piece::PlayerKing | Piece::BotKing)
    }

    pub fn king_of(side: Side) -> Piece {
        match side {
            Side::Player => Piece::PlayerKing,
            Side::Bot => Piece::BotKing,
        }
    }
}

/// A single step or complete multi-jump move sequence on the 8×8 board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamaMove {
    /// Starting square (`0..64`).
    pub from: usize,
    /// Sequence of landing squares (`1..=12` steps; `len() == 1` for quiet moves or single jumps).
    pub steps: Vec<usize>,
    /// Enemy squares captured in order (empty for quiet moves).
    pub captured: Vec<usize>,
    /// True if a man promotes to a Flying King at the end of this move.
    pub promotes: bool,
}

impl DamaMove {
    pub fn to(&self) -> usize {
        *self.steps.last().unwrap_or(&self.from)
    }

    pub fn capture_count(&self) -> usize {
        self.captured.len()
    }
}

/// Result of a Dama match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DamaOutcome {
    #[default]
    Ongoing,
    PlayerWin,
    BotWin,
    Draw,
}

/// Expressive Companion reaction emitted during Dama.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamaReaction {
    Calm,
    Thinking,
    /// Player pulled off a multi-jump or crowned a Dama (King)!
    Nervous,
    /// Robot pulled off a multi-jump or crowned a Dama (King)!
    Smug,
    /// Player captured a piece cleanly.
    Surprised,
    /// Good defensive / tactical move.
    Impressed,
    PlayerWin,
    BotWin,
    Draw,
}

/// Turn metadata returned to the shell for eye gaze, animations, and one-shot bot thinking timer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DamaTurn {
    pub reaction: DamaReaction,
    pub gaze: (f32, f32),
    pub think_delay_ms: Option<u64>,
    pub finished: bool,
}

/// Persistent Dama scoreboard saved to `dama.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DamaScore {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

impl DamaScore {
    pub fn total(&self) -> u32 {
        self.wins.saturating_add(self.losses).saturating_add(self.draws)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Tracks an in-progress player multi-jump chain so the player can step through each jump cleanly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveChain {
    /// Current square of the jumping piece.
    pub at: usize,
    /// Squares already jumped this turn (cannot be jumped twice; removed once the chain completes).
    pub captured: Vec<usize>,
    /// Remaining complete legal moves matching the prefix played so far (at `step_idx`).
    pub step_idx: usize,
    pub candidates: Vec<DamaMove>,
}

/// Live state of an 8×8 Moroccan Dama game inside the Companion panel.
#[derive(Clone, Debug, PartialEq)]
pub struct DamaGame {
    pub board: [Piece; 64],
    pub turn: Side,
    pub outcome: DamaOutcome,
    pub selected: Option<usize>,
    pub chain: Option<ActiveChain>,
    pub last_move: Option<(usize, usize)>,
    pub bot_thinking: bool,
    pub bot_starts: bool,
    pub score: DamaScore,
    pub quip: String,
    pub quip_ar: bool,
    /// Consecutive quiet plies (no capture, no man move) for 60-ply draw rule.
    quiet_plies: u16,
    /// Hidden internal focus (`32..=96`), evolving organically across games.
    focus_pct: u8,
    /// Cached legal moves for the current side to keep UI clicks & highlighting instant.
    legal: Vec<DamaMove>,
    last_quip_idx: u8,
    seed: u32,
}

impl Default for DamaGame {
    fn default() -> Self {
        Self::with_score(DamaScore::default())
    }
}

impl DamaGame {
    pub fn with_score(score: DamaScore) -> Self {
        let board = initial_board();
        let legal = legal_moves(&board, Side::Player);
        Self {
            board,
            turn: Side::Player,
            outcome: DamaOutcome::Ongoing,
            selected: None,
            chain: None,
            last_move: None,
            bot_thinking: false,
            bot_starts: false,
            score,
            quip: String::new(),
            quip_ar: false,
            quiet_plies: 0,
            focus_pct: 64,
            legal,
            last_quip_idx: 255,
            seed: 0xDA4A_8812,
        }
    }

    pub fn with_seed(mut self, seed: u32) -> Self {
        self.seed = seed.max(1);
        self.focus_pct = 48 + (self.next_rand() % 30) as u8;
        self
    }

    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    pub fn ensure_greeting(&mut self, ar: bool) {
        if self.quip.is_empty() || (self.last_move.is_none() && !self.bot_thinking && self.quip_ar != ar) {
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
        }
    }

    /// Returns `(player_count, bot_count)` currently on the board.
    pub fn piece_counts(&self) -> (u8, u8) {
        let (mut p, mut b) = (0u8, 0u8);
        for &sq in &self.board {
            match sq.side() {
                Some(Side::Player) => p += 1,
                Some(Side::Bot) => b += 1,
                None => {}
            }
        }
        (p, b)
    }

    /// True when the current player turn has mandatory captures.
    pub fn must_capture(&self) -> bool {
        self.turn == Side::Player && self.outcome == DamaOutcome::Ongoing && self.legal.first().is_some_and(|m| !m.captured.is_empty())
    }

    /// True if square `sq` belongs to a player piece that can legally move right now.
    pub fn can_select(&self, sq: usize) -> bool {
        if self.outcome != DamaOutcome::Ongoing || self.turn != Side::Player || self.bot_thinking {
            return false;
        }
        if let Some(ch) = &self.chain {
            return sq == ch.at;
        }
        self.legal.iter().any(|m| m.from == sq)
    }

    /// Returns all currently valid target squares `(dest_sq, is_capture)` for the selected piece (or active multi-jump).
    pub fn targets(&self) -> Vec<(usize, bool)> {
        let mut out = vec![];
        if self.outcome != DamaOutcome::Ongoing || self.turn != Side::Player || self.bot_thinking {
            return out;
        }
        if let Some(ch) = &self.chain {
            for m in &ch.candidates {
                if let Some(&sq) = m.steps.get(ch.step_idx) {
                    if !out.iter().any(|&(s, _)| s == sq) {
                        out.push((sq, true));
                    }
                }
            }
            return out;
        }
        let Some(sel) = self.selected else { return out };
        for m in &self.legal {
            if m.from == sel {
                let sq = m.steps[0];
                let cap = !m.captured.is_empty();
                if !out.iter().any(|&(s, _)| s == sq) {
                    out.push((sq, cap));
                }
            }
        }
        out
    }

    /// Starts a fresh round, alternating who opens first.
    /// Returns `Some(DamaTurn)` when the robot opens first so the shell schedules a one-shot timer.
    pub fn new_round(&mut self, ar: bool) -> Option<DamaTurn> {
        self.board = initial_board();
        self.outcome = DamaOutcome::Ongoing;
        self.selected = None;
        self.chain = None;
        self.last_move = None;
        self.bot_thinking = false;
        self.quiet_plies = 0;
        self.bot_starts = !self.bot_starts;
        let drift = (self.next_rand() as i32 % 11) - 5;
        self.focus_pct = (self.focus_pct as i32 + drift).clamp(32, 96) as u8;
        self.quip_ar = ar;

        if self.bot_starts {
            self.turn = Side::Bot;
            self.legal = legal_moves(&self.board, Side::Bot);
            self.bot_thinking = true;
            self.quip = self.pick_quip(ar, BOT_OPEN_AR, BOT_OPEN_EN);
            let delay = 520 + (self.next_rand() as u64 % 380);
            Some(DamaTurn { reaction: DamaReaction::Thinking, gaze: (0.0, 0.15), think_delay_ms: Some(delay), finished: false })
        } else {
            self.turn = Side::Player;
            self.legal = legal_moves(&self.board, Side::Player);
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
            None
        }
    }

    /// Resets the scoreboard and starts a fresh round with the player opening first.
    pub fn reset_score(&mut self, ar: bool) {
        self.score.reset();
        self.focus_pct = 48 + (self.next_rand() % 30) as u8;
        self.bot_starts = true; // flipped to false by new_round
        let _ = self.new_round(ar);
    }

    /// Handles a player click on square `sq` (`0..64`): selects a piece, executes a move, or advances a multi-jump!
    /// Returns `Some(DamaTurn)` when a move completes (or a jump step happens); `None` when just changing selection.
    pub fn click_square(&mut self, sq: usize, ar: bool) -> Option<DamaTurn> {
        if sq >= 64 || self.outcome != DamaOutcome::Ongoing || self.turn != Side::Player || self.bot_thinking {
            return None;
        }
        self.quip_ar = ar;

        // 1. If in the middle of a multi-jump chain, advance one step toward the clicked landing square.
        if let Some(ch) = self.chain.clone() {
            let matching: Vec<DamaMove> = ch.candidates.into_iter().filter(|m| m.steps.get(ch.step_idx) == Some(&sq)).collect();
            if matching.is_empty() {
                return None;
            }
            let cap_sq = matching[0].captured[ch.step_idx];
            // Move the jumping piece visually to `sq`; captured pieces stay dimmed until the chain ends (Moroccan Dama rule!).
            let mover = self.board[ch.at];
            self.board[ch.at] = Piece::Empty;
            self.board[sq] = mover;
            let mut captured = ch.captured;
            captured.push(cap_sq);
            let next_idx = ch.step_idx + 1;

            if matching.len() == 1 && matching[0].steps.len() == next_idx {
                // Multi-jump chain completed!
                let done = matching[0].clone();
                self.finish_player_chain(done, captured, ar)
            } else {
                // More jumps remain in this chain!
                self.selected = Some(sq);
                self.chain = Some(ActiveChain { at: sq, captured, step_idx: next_idx, candidates: matching });
                self.quip = self.pick_quip(ar, MULTI_CONTINUE_AR, MULTI_CONTINUE_EN);
                Some(DamaTurn { reaction: DamaReaction::Nervous, gaze: square_gaze(sq), think_delay_ms: None, finished: false })
            }
        } else {
            // 2. If a piece is already selected and `sq` is a valid destination, play the move (or start multi-jump).
            if let Some(sel) = self.selected {
                let matching: Vec<DamaMove> = self.legal.iter().filter(|m| m.from == sel && m.steps[0] == sq).cloned().collect();
                if !matching.is_empty() {
                    if matching[0].steps.len() > 1 {
                        // Start a multi-jump chain!
                        let cap_sq = matching[0].captured[0];
                        let mover = self.board[sel];
                        self.board[sel] = Piece::Empty;
                        self.board[sq] = mover;
                        self.selected = Some(sq);
                        self.chain = Some(ActiveChain { at: sq, captured: vec![cap_sq], step_idx: 1, candidates: matching });
                        self.quip = self.pick_quip(ar, MULTI_CONTINUE_AR, MULTI_CONTINUE_EN);
                        return Some(DamaTurn { reaction: DamaReaction::Nervous, gaze: square_gaze(sq), think_delay_ms: None, finished: false });
                    }
                    let mv = matching[0].clone();
                    let was_man = !self.board[mv.from].is_king();
                    apply_move(&mut self.board, &mv);
                    return Some(self.after_player_move(&mv, was_man, ar));
                }
            }

            // 3. Otherwise select a legal player piece (or clear selection).
            if self.can_select(sq) {
                self.selected = if self.selected == Some(sq) { None } else { Some(sq) };
            } else if self.board[sq].side() == Some(Side::Player) && self.must_capture() {
                // Friendly hint when clicking a non-capturing piece while a mandatory capture exists.
                self.quip = self.pick_quip(ar, MUST_CAPTURE_AR, MUST_CAPTURE_EN);
                self.selected = None;
            } else {
                self.selected = None;
            }
            None
        }
    }

    fn finish_player_chain(&mut self, mv: DamaMove, captured: Vec<usize>, ar: bool) -> Option<DamaTurn> {
        let to = mv.to();
        let was_man = !self.board[to].is_king();
        for c in captured {
            self.board[c] = Piece::Empty;
        }
        if mv.promotes {
            self.board[to] = Piece::PlayerKing;
        }
        self.chain = None;
        self.selected = None;
        Some(self.after_player_move(&mv, was_man, ar))
    }

    fn after_player_move(&mut self, mv: &DamaMove, was_man: bool, ar: bool) -> DamaTurn {
        self.selected = None;
        self.chain = None;
        self.last_move = Some((mv.from, mv.to()));
        if !mv.captured.is_empty() || was_man {
            self.quiet_plies = 0;
        } else {
            self.quiet_plies = self.quiet_plies.saturating_add(1);
        }

        let gaze = square_gaze(mv.to());
        let bot_moves = legal_moves(&self.board, Side::Bot);
        if bot_moves.is_empty() {
            self.finish(DamaOutcome::PlayerWin, ar);
            return DamaTurn { reaction: DamaReaction::PlayerWin, gaze, think_delay_ms: None, finished: true };
        }
        if self.quiet_plies >= 60 {
            self.finish(DamaOutcome::Draw, ar);
            return DamaTurn { reaction: DamaReaction::Draw, gaze, think_delay_ms: None, finished: true };
        }

        self.turn = Side::Bot;
        self.legal = bot_moves;
        self.bot_thinking = true;

        let (reaction, quip) = if mv.captured.len() >= 2 {
            (DamaReaction::Nervous, self.pick_quip(ar, PLAYER_MULTI_AR, PLAYER_MULTI_EN))
        } else if mv.promotes {
            (DamaReaction::Nervous, self.pick_quip(ar, PLAYER_KING_AR, PLAYER_KING_EN))
        } else if !mv.captured.is_empty() {
            (DamaReaction::Surprised, self.pick_quip(ar, PLAYER_CAP_AR, PLAYER_CAP_EN))
        } else {
            (DamaReaction::Thinking, self.pick_quip(ar, THINKING_AR, THINKING_EN))
        };
        self.quip = quip;

        // Variable lifelike thinking pause (quicker when forced, deeper when many choices).
        let jitter = self.next_rand() as u64;
        let delay = if self.legal.len() == 1 {
            420 + (jitter % 220)
        } else if !self.legal[0].captured.is_empty() {
            620 + (jitter % 420)
        } else {
            680 + (jitter % 520)
        };
        DamaTurn { reaction, gaze, think_delay_ms: Some(delay), finished: false }
    }

    /// Executes the robot's chosen Alpha-Beta move after its one-shot thinking timer fires.
    pub fn play_bot(&mut self, ar: bool) -> Option<DamaTurn> {
        if !self.bot_thinking || self.outcome != DamaOutcome::Ongoing || self.turn != Side::Bot {
            self.bot_thinking = false;
            return None;
        }
        self.bot_thinking = false;
        self.quip_ar = ar;

        let mv = self.choose_bot_move()?;
        let was_man = !self.board[mv.from].is_king();
        apply_move(&mut self.board, &mv);
        self.last_move = Some((mv.from, mv.to()));
        if !mv.captured.is_empty() || was_man {
            self.quiet_plies = 0;
        } else {
            self.quiet_plies = self.quiet_plies.saturating_add(1);
        }

        let gaze = square_gaze(mv.to());
        let player_moves = legal_moves(&self.board, Side::Player);
        if player_moves.is_empty() {
            self.finish(DamaOutcome::BotWin, ar);
            return Some(DamaTurn { reaction: DamaReaction::BotWin, gaze, think_delay_ms: None, finished: true });
        }
        if self.quiet_plies >= 60 {
            self.finish(DamaOutcome::Draw, ar);
            return Some(DamaTurn { reaction: DamaReaction::Draw, gaze, think_delay_ms: None, finished: true });
        }

        self.turn = Side::Player;
        self.legal = player_moves;

        let roll = self.next_rand() % 100;
        let (reaction, quip) = if mv.captured.len() >= 2 {
            (DamaReaction::Smug, self.pick_quip(ar, BOT_MULTI_AR, BOT_MULTI_EN))
        } else if mv.promotes {
            (DamaReaction::Smug, self.pick_quip(ar, BOT_KING_AR, BOT_KING_EN))
        } else if !mv.captured.is_empty() {
            (DamaReaction::Smug, self.pick_quip(ar, BOT_CAP_AR, BOT_CAP_EN))
        } else if !self.legal[0].captured.is_empty() {
            (DamaReaction::Nervous, self.pick_quip(ar, MUST_CAPTURE_HINT_AR, MUST_CAPTURE_HINT_EN))
        } else if roll < 25 {
            (DamaReaction::Impressed, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        } else {
            (DamaReaction::Calm, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        };
        self.quip = quip;
        Some(DamaTurn { reaction, gaze, think_delay_ms: None, finished: false })
    }

    fn finish(&mut self, outcome: DamaOutcome, ar: bool) {
        self.outcome = outcome;
        self.bot_thinking = false;
        self.selected = None;
        self.chain = None;
        self.legal.clear();
        let r = self.next_rand() as i32;
        match outcome {
            DamaOutcome::PlayerWin => {
                self.score.wins = self.score.wins.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + 10 + (r % 7)).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, PLAYER_WIN_AR, PLAYER_WIN_EN);
            }
            DamaOutcome::BotWin => {
                self.score.losses = self.score.losses.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 - (10 + (r % 7))).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, BOT_WIN_AR, BOT_WIN_EN);
            }
            DamaOutcome::Draw => {
                self.score.draws = self.score.draws.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + (r % 9) - 4).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, DRAW_AR, DRAW_EN);
            }
            DamaOutcome::Ongoing => {}
        }
    }

    /// Bounded Alpha-Beta Negamax search (<5ms even on weak CPUs) scaled by hidden `focus_pct`.
    fn choose_bot_move(&mut self) -> Option<DamaMove> {
        if self.legal.is_empty() {
            return None;
        }
        if self.legal.len() == 1 {
            return Some(self.legal[0].clone());
        }

        let (depth, budget, noise): (u8, usize, i32) = if self.focus_pct >= 85 {
            (5, 11_000, 6)
        } else if self.focus_pct >= 65 {
            (4, 6_000, 18)
        } else if self.focus_pct >= 46 {
            (3, 2_800, 36)
        } else {
            (2, 1_200, 60)
        };

        let mut moves = self.legal.clone();
        order_moves(&mut moves);

        let mut nodes = 0usize;
        let mut best_score = i32::MIN + 100;
        let mut best_idx = 0usize;
        let mut alpha = -100_000;
        let beta = 100_000;

        for (i, mv) in moves.iter().enumerate() {
            let mut next = self.board;
            apply_move(&mut next, mv);
            let mut score = -negamax(&next, Side::Player, depth.saturating_sub(1), -beta, -alpha, &mut nodes, budget);
            if noise > 0 {
                let jitter = (self.next_rand() as i32 % (noise * 2 + 1)) - noise;
                score += jitter;
            }
            if score > best_score {
                best_score = score;
                best_idx = i;
            }
            if score > alpha {
                alpha = score;
            }
            if nodes >= budget {
                break;
            }
        }
        Some(moves.swap_remove(best_idx))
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

/// Returns true if `(r, c)` is a playable dark square in Moroccan/Spanish 8×8 Dama
/// (near-left corner `(7, 0)` is light; near-right corner `(7, 7)` is dark).
pub fn is_dark_square(r: usize, c: usize) -> bool {
    (r + c).is_multiple_of(2)
}

/// Creates the standard starting 8×8 Moroccan Dama board (12 Bot men top, 12 Player men bottom).
pub fn initial_board() -> [Piece; 64] {
    let mut b = [Piece::Empty; 64];
    for r in 0..3 {
        for c in 0..SIZE {
            if is_dark_square(r, c) {
                b[r * SIZE + c] = Piece::BotMan;
            }
        }
    }
    for r in 5..8 {
        for c in 0..SIZE {
            if is_dark_square(r, c) {
                b[r * SIZE + c] = Piece::PlayerMan;
            }
        }
    }
    b
}

/// Applies a complete `DamaMove` cleanly onto `board`.
pub fn apply_move(board: &mut [Piece; 64], mv: &DamaMove) {
    let mut p = board[mv.from];
    board[mv.from] = Piece::Empty;
    for &cap in &mv.captured {
        board[cap] = Piece::Empty;
    }
    if mv.promotes {
        if let Some(side) = p.side() {
            p = Piece::king_of(side);
        }
    }
    board[mv.to()] = p;
}

/// Generates all legal moves for `side` enforcing **mandatory majority capture** (Moroccan Dama).
pub fn legal_moves(board: &[Piece; 64], side: Side) -> Vec<DamaMove> {
    let mut caps = vec![];
    let mut max_cap = 0usize;

    for sq in 0..64 {
        let p = board[sq];
        if p.side() != Some(side) {
            continue;
        }
        let mut work = *board;
        let mut steps = vec![];
        let mut captured = vec![];
        let mut found = vec![];
        if p.is_king() {
            gen_king_captures(&mut work, side, sq, sq, 0u64, &mut steps, &mut captured, &mut found);
        } else {
            gen_man_captures(&mut work, side, sq, sq, 0u64, &mut steps, &mut captured, &mut found);
        }
        for m in found {
            let n = m.captured.len();
            if n > max_cap {
                max_cap = n;
                caps.clear();
                caps.push(m);
            } else if n == max_cap && n > 0 {
                caps.push(m);
            }
        }
    }

    if max_cap > 0 {
        return caps;
    }

    // No captures exist -> generate quiet moves.
    let mut quiet = vec![];
    for sq in 0..64 {
        let p = board[sq];
        if p.side() != Some(side) {
            continue;
        }
        let (r, c) = ((sq / SIZE) as i8, (sq % SIZE) as i8);
        if p.is_king() {
            for (dr, dc) in [(-1i8, -1i8), (-1, 1), (1, -1), (1, 1)] {
                let (mut nr, mut nc) = (r + dr, c + dc);
                while (0..8).contains(&nr) && (0..8).contains(&nc) {
                    let to = (nr as usize) * SIZE + (nc as usize);
                    if board[to] != Piece::Empty {
                        break;
                    }
                    quiet.push(DamaMove { from: sq, steps: vec![to], captured: vec![], promotes: false });
                    nr += dr;
                    nc += dc;
                }
            }
        } else {
            let dr: i8 = if side == Side::Player { -1 } else { 1 };
            let promo_row: i8 = if side == Side::Player { 0 } else { 7 };
            for dc in [-1i8, 1] {
                let (nr, nc) = (r + dr, c + dc);
                if (0..8).contains(&nr) && (0..8).contains(&nc) {
                    let to = (nr as usize) * SIZE + (nc as usize);
                    if board[to] == Piece::Empty {
                        quiet.push(DamaMove { from: sq, steps: vec![to], captured: vec![], promotes: nr == promo_row });
                    }
                }
            }
        }
    }
    quiet
}

/// Recursive forward-only capture generator for regular men.
/// In Moroccan/Spanish Dama, landing on the promotion row ends the sequence immediately and crowns.
#[allow(clippy::too_many_arguments)]
fn gen_man_captures(board: &mut [Piece; 64], side: Side, origin: usize, at: usize, taken_mask: u64, steps: &mut Vec<usize>, captured: &mut Vec<usize>, out: &mut Vec<DamaMove>) {
    let (r, c) = ((at / SIZE) as i8, (at % SIZE) as i8);
    let dr: i8 = if side == Side::Player { -1 } else { 1 };
    let promo_row: i8 = if side == Side::Player { 0 } else { 7 };
    let enemy = side.enemy();
    let mut extended = false;

    for dc in [-1i8, 1] {
        let (mr, mc) = (r + dr, c + dc);
        let (lr, lc) = (r + dr * 2, c + dc * 2);
        if !(0..8).contains(&lr) || !(0..8).contains(&lc) {
            continue;
        }
        let mid = (mr as usize) * SIZE + (mc as usize);
        let land = (lr as usize) * SIZE + (lc as usize);
        if board[mid].side() == Some(enemy) && (taken_mask & (1u64 << mid)) == 0 && board[land] == Piece::Empty {
            extended = true;
            let mover = board[at];
            board[at] = Piece::Empty;
            board[land] = mover;
            steps.push(land);
            captured.push(mid);
            if lr == promo_row {
                // Moroccan/Spanish rule: reaching the king row mid-capture crowns and ends the turn immediately.
                out.push(DamaMove { from: origin, steps: steps.clone(), captured: captured.clone(), promotes: true });
            } else {
                gen_man_captures(board, side, origin, land, taken_mask | (1u64 << mid), steps, captured, out);
            }
            captured.pop();
            steps.pop();
            board[land] = Piece::Empty;
            board[at] = mover;
        }
    }

    if !extended && !captured.is_empty() {
        out.push(DamaMove { from: origin, steps: steps.clone(), captured: captured.clone(), promotes: false });
    }
}

/// Recursive flying-king capture generator (captures from any distance along any diagonal, landing on any empty square beyond).
#[allow(clippy::too_many_arguments)]
fn gen_king_captures(board: &mut [Piece; 64], side: Side, origin: usize, at: usize, taken_mask: u64, steps: &mut Vec<usize>, captured: &mut Vec<usize>, out: &mut Vec<DamaMove>) {
    let (r, c) = ((at / SIZE) as i8, (at % SIZE) as i8);
    let enemy = side.enemy();
    let mut extended = false;

    for (dr, dc) in [(-1i8, -1i8), (-1, 1), (1, -1), (1, 1)] {
        let (mut nr, mut nc) = (r + dr, c + dc);
        // Slide over empty squares until hitting the first occupied square.
        while (0..8).contains(&nr) && (0..8).contains(&nc) {
            let sq = (nr as usize) * SIZE + (nc as usize);
            if board[sq] != Piece::Empty {
                // Can only jump an un-captured enemy piece!
                if board[sq].side() == Some(enemy) && (taken_mask & (1u64 << sq)) == 0 {
                    let mid = sq;
                    let (mut lr, mut lc) = (nr + dr, nc + dc);
                    while (0..8).contains(&lr) && (0..8).contains(&lc) {
                        let land = (lr as usize) * SIZE + (lc as usize);
                        if board[land] != Piece::Empty {
                            break;
                        }
                        extended = true;
                        let mover = board[at];
                        board[at] = Piece::Empty;
                        board[land] = mover;
                        steps.push(land);
                        captured.push(mid);
                        gen_king_captures(board, side, origin, land, taken_mask | (1u64 << mid), steps, captured, out);
                        captured.pop();
                        steps.pop();
                        board[land] = Piece::Empty;
                        board[at] = mover;
                        lr += dr;
                        lc += dc;
                    }
                }
                break;
            }
            nr += dr;
            nc += dc;
        }
    }

    if !extended && !captured.is_empty() {
        out.push(DamaMove { from: origin, steps: steps.clone(), captured: captured.clone(), promotes: false });
    }
}

fn order_moves(moves: &mut [DamaMove]) {
    moves.sort_by_key(|m| {
        let to = m.to();
        let (r, c) = (to / SIZE, to % SIZE);
        let center = i32::from((2..=5).contains(&r) && (2..=5).contains(&c));
        -(m.captured.len() as i32 * 100 + i32::from(m.promotes) * 60 + center * 5)
    });
}

fn negamax(board: &[Piece; 64], side: Side, depth: u8, mut alpha: i32, beta: i32, nodes: &mut usize, budget: usize) -> i32 {
    *nodes += 1;
    let mut moves = legal_moves(board, side);
    if moves.is_empty() {
        return -50_000 - (depth as i32) * 10;
    }
    let has_capture = !moves[0].captured.is_empty();
    if (depth == 0 && !has_capture) || *nodes >= budget {
        return evaluate(board, side);
    }
    order_moves(&mut moves);
    let next_depth = if depth == 0 { 0 } else { depth - 1 };
    let mut best = -100_000;
    for mv in &moves {
        let mut next = *board;
        apply_move(&mut next, mv);
        let s = -negamax(&next, side.enemy(), next_depth, -beta, -alpha, nodes, budget);
        if s > best {
            best = s;
        }
        if s > alpha {
            alpha = s;
        }
        if alpha >= beta || *nodes >= budget {
            break;
        }
    }
    best
}

/// Fast positional evaluation from `side`'s perspective.
fn evaluate(board: &[Piece; 64], side: Side) -> i32 {
    let mut score = 0i32;
    for (sq, &p) in board.iter().enumerate() {
        if p == Piece::Empty {
            continue;
        }
        let (r, c) = ((sq / SIZE) as i32, (sq % SIZE) as i32);
        let center = if (2..=5).contains(&c) && (2..=5).contains(&r) { 10 } else { 0 };
        let val = match p {
            Piece::BotMan => {
                let back = if r == 0 { 14 } else { 0 };
                100 + r * 8 + center + back
            }
            Piece::BotKing => 330 + center * 2,
            Piece::PlayerMan => {
                let back = if r == 7 { 14 } else { 0 };
                -(100 + (7 - r) * 8 + center + back)
            }
            Piece::PlayerKing => -(330 + center * 2),
            Piece::Empty => 0,
        };
        score += val;
    }
    if side == Side::Bot {
        score
    } else {
        -score
    }
}

/// Maps a board square (`0..64`) to a normalized Companion eye gaze `(gx, gy)`.
pub fn square_gaze(sq: usize) -> (f32, f32) {
    let col = (sq % SIZE) as f32;
    let row = (sq / SIZE) as f32;
    let gx = ((col / 7.0) * 2.0 - 1.0) * 0.75;
    let gy = ((row / 7.0) * 2.0 - 1.0) * 0.55;
    (gx.clamp(-1.0, 1.0), gy.clamp(-1.0, 1.0))
}

const OPEN_AR: &[&str] = &["جاهز لضاما 8×8؟ ابدأ بحركة قطرية!", "لنلعب الضاما! الأكل إجباري والدامة تطير!"];
const OPEN_EN: &[&str] = &["Ready for 8×8 Dama? Move diagonally forward!", "Let's play Dama! Captures are mandatory and Kings fly!"];

const BOT_OPEN_AR: &[&str] = &["دوري أفتتح هذه الجولة… لحظة!", "أنا أبدأ هذه المرة! لنرَ خطتك."];
const BOT_OPEN_EN: &[&str] = &["I'll open this round… one sec!", "My turn first this time — let's see your plan!"];

const THINKING_AR: &[&str] = &["هممم… أقرأ الرقعة…", "حركة ذكية… لحظة أفكر…", "أممم، ما أفضل رد هنا؟"];
const THINKING_EN: &[&str] = &["Hmm… reading the board…", "Clever move… let me think…", "Let's see the best reply…"];

const MUST_CAPTURE_AR: &[&str] = &["الأكل إجباري في الضاما! اختر القطعة التي تأكل.", "لديك أكل إجباري على الرقعة!"];
const MUST_CAPTURE_EN: &[&str] = &["Capture is mandatory in Dama! Pick a capturing piece.", "You have a mandatory capture!"];

const MUST_CAPTURE_HINT_AR: &[&str] = &["أوه… تركت لك أكلاً إجبارياً!", "دورك… لديك أكل على الرقعة!"];
const MUST_CAPTURE_HINT_EN: &[&str] = &["Uh-oh… left you a capture!", "Your turn — capture awaits!"];

const MULTI_CONTINUE_AR: &[&str] = &["أكمل القفز! لا تزال هناك قطعة أخرى!", "يا إلهي، قفزة أخرى في الطريق!"];
const MULTI_CONTINUE_EN: &[&str] = &["Keep jumping! Another capture is available!", "Whoa, another jump left!"];

const PLAYER_MULTI_AR: &[&str] = &["يا إلهي! ضربة متعددة رائعة!", "أوتش! أكلت أكثر من قطعة دفعة واحدة!"];
const PLAYER_MULTI_EN: &[&str] = &["Whoa! Brutal multi-jump!", "Ouch! Multiple pieces gone at once!"];

const PLAYER_KING_AR: &[&str] = &["أوه لا! أصبحت لديك دامة تطير!", "تحذير! وصلت للصف الأخير وصنعت دامة!"];
const PLAYER_KING_EN: &[&str] = &["Uh-oh! You crowned a flying Dama!", "Watch out — a new flying King!"];

const PLAYER_CAP_AR: &[&str] = &["أوف! أخذت قطعتي… لحظة أردّ!", "صيد جميل! لنرَ ردي."];
const PLAYER_CAP_EN: &[&str] = &["Oof! Took my piece… my turn!", "Nice capture! Let's see my reply."];

const BOT_MULTI_AR: &[&str] = &["هاها! ضربة مزدوجة متقنة!", "بوم! قفزة متعددة من الروبوت!"];
const BOT_MULTI_EN: &[&str] = &["Haha! Clean multi-jump!", "Boom! Double capture!"];

const BOT_KING_AR: &[&str] = &["دامة!! الآن أطير على الرقعة كلها!", "تُوّجت دامة! احذر من الأقطار!"];
const BOT_KING_EN: &[&str] = &["Crowned a Dama!! Flying across the board now!", "King me! Watch those diagonals!"];

const BOT_CAP_AR: &[&str] = &["أكلت قطعتك! دورك الآن.", "هذه القطعة لي! ماذا ستلعب؟"];
const BOT_CAP_EN: &[&str] = &["Got your piece! Your move.", "That one's mine! What's next?"];

const YOUR_TURN_AR: &[&str] = &["دورك الآن!", "حركتك التالية؟", "الرقعة لك!"];
const YOUR_TURN_EN: &[&str] = &["Your turn!", "Your next move?", "Over to you!"];

const PLAYER_WIN_AR: &[&str] = &["أحسنت! هزمتني في الضاما… جولة ثانية؟", "انتصار مستحق! سأركز أكثر في الجولة القادمة."];
const PLAYER_WIN_EN: &[&str] = &["Well played! You beat me at Dama… rematch?", "Fair win! I'll focus harder next round."];

const BOT_WIN_AR: &[&str] = &["هاها! الروبوت يفوز بالضاما!", "سيطرة كاملة على الرقعة! جولة للثأر؟"];
const BOT_WIN_EN: &[&str] = &["Haha! Robot wins at Dama!", "Board conquered! Ready for a rematch?"];

const DRAW_AR: &[&str] = &["تعادل! لعبة متكافئة جداً.", "لا غالب ولا مغلوب… نعيدها؟"];
const DRAW_EN: &[&str] = &["It's a draw! Tightly played.", "Stalemate! Care for another round?"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_board_has_12_vs_12_and_light_near_left_corner() {
        let b = initial_board();
        assert!(!is_dark_square(7, 0), "Moroccan/Spanish Dama has light bottom-left corner");
        assert!(is_dark_square(7, 7));
        assert_eq!(b.iter().filter(|&&p| p == Piece::PlayerMan).count(), 12);
        assert_eq!(b.iter().filter(|&&p| p == Piece::BotMan).count(), 12);
        let moves = legal_moves(&b, Side::Player);
        assert_eq!(moves.len(), 7, "opening position has exactly 7 legal quiet moves");
    }

    #[test]
    fn enforces_mandatory_majority_capture() {
        let mut b = [Piece::Empty; 64];
        // Player man A at (6, 0) can capture only 1 bot man at (5, 1) -> (4, 2).
        b[6 * 8] = Piece::PlayerMan;
        b[5 * 8 + 1] = Piece::BotMan;
        // Player man B at (5, 7) can double-jump (4, 6) -> (3, 5) -> (2, 4) -> (1, 3)!
        b[5 * 8 + 7] = Piece::PlayerMan;
        b[4 * 8 + 6] = Piece::BotMan;
        b[2 * 8 + 4] = Piece::BotMan;

        let moves = legal_moves(&b, Side::Player);
        assert_eq!(moves.len(), 1, "must ONLY offer the 2-piece majority capture");
        assert_eq!(moves[0].from, 5 * 8 + 7);
        assert_eq!(moves[0].captured, vec![4 * 8 + 6, 2 * 8 + 4]);
        assert_eq!(moves[0].steps, vec![3 * 8 + 5, 8 + 3]);
    }

    #[test]
    fn flying_king_slides_and_captures_from_distance() {
        let mut b = [Piece::Empty; 64];
        b[7 * 8 + 7] = Piece::PlayerKing;
        b[4 * 8 + 4] = Piece::BotMan;
        // Flying king at (7, 7) must jump over (4, 4) and can land on (3, 3), (2, 2), (1, 1), or (0, 0)!
        let moves = legal_moves(&b, Side::Player);
        assert_eq!(moves.len(), 4);
        assert!(moves.iter().all(|m| m.captured == vec![4 * 8 + 4]));
    }

    #[test]
    fn man_crowns_and_stops_on_far_row_mid_capture() {
        let mut b = [Piece::Empty; 64];
        b[2 * 8 + 2] = Piece::PlayerMan;
        b[8 + 3] = Piece::BotMan;
        b[8 + 5] = Piece::BotMan; // Would be jumpable if it continued as king, but Moroccan Dama stops on crowning!
        let moves = legal_moves(&b, Side::Player);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].steps, vec![4]); // (0, 4)
        assert!(moves[0].promotes);
        assert_eq!(moves[0].captured.len(), 1);
    }

    #[test]
    fn bot_ai_computes_fast_move_and_respects_rules() {
        let mut g = DamaGame::default().with_seed(17);
        // Play a valid opening move for Player, then let Bot reply.
        let first = g.legal[0].clone();
        assert!(g.click_square(first.from, true).is_none());
        let p_turn = g.click_square(first.to(), true).unwrap();
        assert!(p_turn.think_delay_ms.is_some());
        let b_turn = g.play_bot(true).unwrap();
        assert!(!b_turn.finished);
        assert_eq!(g.turn, Side::Player);
    }
}
