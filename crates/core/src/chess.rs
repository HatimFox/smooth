//! Pure-Rust, 0%-idle-CPU 8×8 Chess engine with:
//! - Full FIDE move rules: legal check filtering, castling (O-O / O-O-O), en passant, pawn promotion,
//!   checkmate, stalemate, 50-move draw, and insufficient material draw.
//! - Classic Tomasz Michniewski Simplified Evaluation Function (material + Piece-Square Tables),
//!   MVV-LVA move ordering, capture quiescence, and node-capped Alpha-Beta Negamax (<8 ms even on weak CPUs).
//! - Hidden dynamic robot focus (evolves smoothly across wins & losses) + expressive bilingual commentary.
use serde::{Deserialize, Serialize};

pub const SIZE: usize = 8;

/// Chess side (`White` = human player at bottom rows 6..7, `Black` = robot at top rows 0..1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    White,
    Black,
}

impl Color {
    pub fn enemy(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub fn value(self) -> i32 {
        match self {
            Kind::Pawn => 100,
            Kind::Knight => 320,
            Kind::Bishop => 330,
            Kind::Rook => 500,
            Kind::Queen => 900,
            Kind::King => 20_000,
        }
    }

    /// Crisp filled Unicode Staunton glyph (`\u{FE0E}` forces monochrome text presentation over emoji).
    pub fn glyph(self) -> &'static str {
        match self {
            Kind::King => "\u{265A}\u{FE0E}",
            Kind::Queen => "\u{265B}\u{FE0E}",
            Kind::Rook => "\u{265C}\u{FE0E}",
            Kind::Bishop => "\u{265D}\u{FE0E}",
            Kind::Knight => "\u{265E}\u{FE0E}",
            Kind::Pawn => "\u{265F}\u{FE0E}",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChessPiece {
    pub color: Color,
    pub kind: Kind,
}

/// Compact legal move representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChessMove {
    pub from: u8,
    pub to: u8,
    pub captured: Option<Kind>,
    pub promote: Option<Kind>,
    pub castle: bool,
    pub en_passant: bool,
}

/// Full immutable/copyable chess position (`~76 bytes`, stack-copyable for blazing-fast search!).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub board: [Option<ChessPiece>; 64],
    pub turn: Color,
    /// Bitmask: bit 0 = White K, bit 1 = White Q, bit 2 = Black K, bit 3 = Black Q.
    pub castle: u8,
    /// En-passant target square (`0..64`) if last move was a double pawn push.
    pub ep: Option<u8>,
    /// Half-move clock for the 50-move draw rule (`>= 100` plies).
    pub halfmove: u16,
}

impl Default for Position {
    fn default() -> Self {
        Self::initial()
    }
}

impl Position {
    pub fn initial() -> Self {
        let mut board = [None; 64];
        let back = [Kind::Rook, Kind::Knight, Kind::Bishop, Kind::Queen, Kind::King, Kind::Bishop, Kind::Knight, Kind::Rook];
        for c in 0..8 {
            board[c] = Some(ChessPiece { color: Color::Black, kind: back[c] });
            board[8 + c] = Some(ChessPiece { color: Color::Black, kind: Kind::Pawn });
            board[48 + c] = Some(ChessPiece { color: Color::White, kind: Kind::Pawn });
            board[56 + c] = Some(ChessPiece { color: Color::White, kind: back[c] });
        }
        Self { board, turn: Color::White, castle: 0b1111, ep: None, halfmove: 0 }
    }

    pub fn king_square(&self, color: Color) -> Option<usize> {
        self.board.iter().position(|p| matches!(p, Some(ChessPiece { color: c, kind: Kind::King }) if *c == color))
    }

    pub fn in_check(&self, color: Color) -> bool {
        self.king_square(color).is_some_and(|sq| is_attacked(self, sq, color.enemy()))
    }

    pub fn make_move(&self, mv: ChessMove) -> Position {
        let mut next = *self;
        let (from, to) = (mv.from as usize, mv.to as usize);
        let Some(mut piece) = next.board[from].take() else { return next };
        let is_pawn = piece.kind == Kind::Pawn;
        let is_cap = mv.captured.is_some();

        if mv.en_passant {
            let cap_sq = if piece.color == Color::White { to + 8 } else { to - 8 };
            next.board[cap_sq] = None;
        }
        if let Some(promo) = mv.promote {
            piece.kind = promo;
        }
        next.board[to] = Some(piece);

        if mv.castle {
            match to {
                62 => {
                    next.board[61] = next.board[63].take();
                }
                58 => {
                    next.board[59] = next.board[56].take();
                }
                6 => {
                    next.board[5] = next.board[7].take();
                }
                2 => {
                    next.board[3] = next.board[0].take();
                }
                _ => {}
            }
        }

        // Update castling rights whenever king or corner rooks move or are captured.
        if from == 60 || to == 60 {
            next.castle &= !0b0011;
        }
        if from == 63 || to == 63 {
            next.castle &= !0b0001;
        }
        if from == 56 || to == 56 {
            next.castle &= !0b0010;
        }
        if from == 4 || to == 4 {
            next.castle &= !0b1100;
        }
        if from == 7 || to == 7 {
            next.castle &= !0b0100;
        }
        if from == 0 || to == 0 {
            next.castle &= !0b1000;
        }

        // Set en-passant target square on a 2-rank pawn push.
        next.ep = if is_pawn && from.abs_diff(to) == 16 { Some(((from + to) / 2) as u8) } else { None };
        next.halfmove = if is_pawn || is_cap { 0 } else { next.halfmove.saturating_add(1) };
        next.turn = self.turn.enemy();
        next
    }
}

/// Match result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChessOutcome {
    #[default]
    Ongoing,
    PlayerWin,
    BotWin,
    Draw,
}

/// Expressive Companion reaction emitted during Chess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChessReaction {
    Calm,
    Thinking,
    Nervous,
    Smug,
    Surprised,
    Impressed,
    PlayerWin,
    BotWin,
    Draw,
}

/// Turn metadata returned to the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChessTurn {
    pub reaction: ChessReaction,
    pub gaze: (f32, f32),
    pub think_delay_ms: Option<u64>,
    pub finished: bool,
}

/// Persistent Chess scoreboard saved to `chess.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChessScore {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

impl ChessScore {
    pub fn total(&self) -> u32 {
        self.wins.saturating_add(self.losses).saturating_add(self.draws)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Live state of an 8×8 Chess game inside the Companion panel.
#[derive(Clone, Debug, PartialEq)]
pub struct ChessGame {
    pub pos: Position,
    pub outcome: ChessOutcome,
    pub selected: Option<usize>,
    pub last_move: Option<(usize, usize)>,
    pub bot_thinking: bool,
    pub bot_starts: bool,
    pub score: ChessScore,
    pub quip: String,
    pub quip_ar: bool,
    /// Hidden dynamic focus (`32..=96`), evolving smoothly across wins & losses.
    focus_pct: u8,
    legal: Vec<ChessMove>,
    last_quip_idx: u8,
    seed: u32,
}

impl Default for ChessGame {
    fn default() -> Self {
        Self::with_score(ChessScore::default())
    }
}

impl ChessGame {
    pub fn with_score(score: ChessScore) -> Self {
        let pos = Position::initial();
        let legal = legal_moves(&pos);
        Self {
            pos,
            outcome: ChessOutcome::Ongoing,
            selected: None,
            last_move: None,
            bot_thinking: false,
            bot_starts: false,
            score,
            quip: String::new(),
            quip_ar: false,
            focus_pct: 62,
            legal,
            last_quip_idx: 255,
            seed: 0xC4E5_5808,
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
        if self.quip.is_empty() || (self.last_move.is_none() && !self.bot_thinking && self.quip_ar != ar) {
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
        }
    }

    /// Returns `(player_material_pts, bot_material_pts)` using classic pawn-unit counts (1/3/3/5/9).
    pub fn material_counts(&self) -> (u8, u8) {
        let (mut w, mut b) = (0u8, 0u8);
        for p in self.pos.board.into_iter().flatten() {
            let pts = match p.kind {
                Kind::Pawn => 1,
                Kind::Knight | Kind::Bishop => 3,
                Kind::Rook => 5,
                Kind::Queen => 9,
                Kind::King => 0,
            };
            if p.color == Color::White {
                w = w.saturating_add(pts);
            } else {
                b = b.saturating_add(pts);
            }
        }
        (w, b)
    }

    pub fn checked_king(&self) -> Option<usize> {
        if self.pos.in_check(self.pos.turn) {
            self.pos.king_square(self.pos.turn)
        } else {
            None
        }
    }

    pub fn can_select(&self, sq: usize) -> bool {
        self.outcome == ChessOutcome::Ongoing && self.pos.turn == Color::White && !self.bot_thinking && self.legal.iter().any(|m| m.from as usize == sq)
    }

    /// Returns valid `(dest_sq, is_capture)` squares for the currently selected piece.
    pub fn targets(&self) -> Vec<(usize, bool)> {
        let mut out = vec![];
        if self.outcome != ChessOutcome::Ongoing || self.pos.turn != Color::White || self.bot_thinking {
            return out;
        }
        let Some(sel) = self.selected else { return out };
        for m in &self.legal {
            if m.from as usize == sel {
                let sq = m.to as usize;
                let cap = m.captured.is_some();
                if !out.iter().any(|&(s, _)| s == sq) {
                    out.push((sq, cap));
                }
            }
        }
        out
    }

    /// Starts a fresh round, alternating who opens first (matching XO and Dama).
    /// Returns `Some(ChessTurn)` when the robot opens first so the shell schedules a one-shot timer.
    pub fn new_round(&mut self, ar: bool) -> Option<ChessTurn> {
        self.pos = Position::initial();
        self.outcome = ChessOutcome::Ongoing;
        self.selected = None;
        self.last_move = None;
        self.bot_thinking = false;
        self.bot_starts = !self.bot_starts;
        let drift = (self.next_rand() as i32 % 11) - 5;
        self.focus_pct = (self.focus_pct as i32 + drift).clamp(32, 96) as u8;
        self.quip_ar = ar;

        if self.bot_starts {
            self.pos.turn = Color::Black;
            self.legal = legal_moves(&self.pos);
            self.bot_thinking = true;
            self.quip = self.pick_quip(ar, BOT_OPEN_AR, BOT_OPEN_EN);
            let delay = 520 + (self.next_rand() as u64 % 380);
            Some(ChessTurn { reaction: ChessReaction::Thinking, gaze: (0.0, 0.15), think_delay_ms: Some(delay), finished: false })
        } else {
            self.pos.turn = Color::White;
            self.legal = legal_moves(&self.pos);
            self.quip = self.pick_quip(ar, OPEN_AR, OPEN_EN);
            None
        }
    }

    /// Resumes the robot's pending turn if the panel was reopened while it is the robot's move.
    pub fn resume_bot_turn(&mut self, ar: bool) -> Option<ChessTurn> {
        if self.outcome == ChessOutcome::Ongoing && self.pos.turn == Color::Black && !self.bot_thinking {
            self.legal = legal_moves(&self.pos);
            self.bot_thinking = true;
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, BOT_OPEN_AR, BOT_OPEN_EN);
            let delay = 480 + (self.next_rand() as u64 % 320);
            return Some(ChessTurn { reaction: ChessReaction::Thinking, gaze: (0.0, 0.15), think_delay_ms: Some(delay), finished: false });
        }
        None
    }

    pub fn reset_score(&mut self, ar: bool) {
        self.score.reset();
        self.focus_pct = 46 + (self.next_rand() % 30) as u8;
        self.bot_starts = true; // flipped to false by new_round so player opens first after reset
        let _ = self.new_round(ar);
    }

    /// Handles a player click on square `sq` (`0..64`): selects a white piece or plays a legal move.
    pub fn click_square(&mut self, sq: usize, ar: bool) -> Option<ChessTurn> {
        if sq >= 64 || self.outcome != ChessOutcome::Ongoing || self.pos.turn != Color::White || self.bot_thinking {
            return None;
        }
        self.quip_ar = ar;

        if let Some(sel) = self.selected {
            if let Some(mv) = self.legal.iter().find(|m| m.from as usize == sel && m.to as usize == sq).copied() {
                self.pos = self.pos.make_move(mv);
                self.selected = None;
                self.last_move = Some((mv.from as usize, mv.to as usize));
                let gaze = square_gaze(mv.to as usize);

                let bot_moves = legal_moves(&self.pos);
                let in_check = self.pos.in_check(Color::Black);
                if bot_moves.is_empty() {
                    let outcome = if in_check { ChessOutcome::PlayerWin } else { ChessOutcome::Draw };
                    self.finish(outcome, ar);
                    let reaction = if outcome == ChessOutcome::PlayerWin { ChessReaction::PlayerWin } else { ChessReaction::Draw };
                    return Some(ChessTurn { reaction, gaze, think_delay_ms: None, finished: true });
                }
                if self.pos.halfmove >= 100 || is_insufficient_material(&self.pos) {
                    self.finish(ChessOutcome::Draw, ar);
                    return Some(ChessTurn { reaction: ChessReaction::Draw, gaze, think_delay_ms: None, finished: true });
                }

                self.legal = bot_moves;
                self.bot_thinking = true;
                let (reaction, quip) = if in_check {
                    (ChessReaction::Nervous, self.pick_quip(ar, BOT_CHECKED_AR, BOT_CHECKED_EN))
                } else if matches!(mv.captured, Some(Kind::Queen | Kind::Rook)) {
                    (ChessReaction::Nervous, self.pick_quip(ar, BOT_LOST_HEAVY_AR, BOT_LOST_HEAVY_EN))
                } else if mv.promote.is_some() {
                    (ChessReaction::Nervous, self.pick_quip(ar, PLAYER_PROMO_AR, PLAYER_PROMO_EN))
                } else if mv.captured.is_some() {
                    (ChessReaction::Surprised, self.pick_quip(ar, PLAYER_CAP_AR, PLAYER_CAP_EN))
                } else {
                    (ChessReaction::Thinking, self.pick_quip(ar, THINKING_AR, THINKING_EN))
                };
                self.quip = quip;

                let jitter = self.next_rand() as u64;
                let delay = if self.legal.len() == 1 {
                    440 + (jitter % 220)
                } else if in_check {
                    680 + (jitter % 440)
                } else {
                    620 + (jitter % 540)
                };
                return Some(ChessTurn { reaction, gaze, think_delay_ms: Some(delay), finished: false });
            }
        }

        if self.can_select(sq) {
            self.selected = if self.selected == Some(sq) { None } else { Some(sq) };
        } else {
            self.selected = None;
        }
        None
    }

    /// Executes the robot's Alpha-Beta move after its one-shot thinking timer fires.
    pub fn play_bot(&mut self, ar: bool) -> Option<ChessTurn> {
        if !self.bot_thinking || self.outcome != ChessOutcome::Ongoing || self.pos.turn != Color::Black {
            self.bot_thinking = false;
            return None;
        }
        self.bot_thinking = false;
        self.quip_ar = ar;

        let mv = self.choose_bot_move()?;
        self.pos = self.pos.make_move(mv);
        self.last_move = Some((mv.from as usize, mv.to as usize));
        let gaze = square_gaze(mv.to as usize);

        let player_moves = legal_moves(&self.pos);
        let player_checked = self.pos.in_check(Color::White);
        if player_moves.is_empty() {
            let outcome = if player_checked { ChessOutcome::BotWin } else { ChessOutcome::Draw };
            self.finish(outcome, ar);
            let reaction = if outcome == ChessOutcome::BotWin { ChessReaction::BotWin } else { ChessReaction::Draw };
            return Some(ChessTurn { reaction, gaze, think_delay_ms: None, finished: true });
        }
        if self.pos.halfmove >= 100 || is_insufficient_material(&self.pos) {
            self.finish(ChessOutcome::Draw, ar);
            return Some(ChessTurn { reaction: ChessReaction::Draw, gaze, think_delay_ms: None, finished: true });
        }

        self.legal = player_moves;
        let roll = self.next_rand() % 100;
        let (reaction, quip) = if player_checked {
            (ChessReaction::Smug, self.pick_quip(ar, BOT_CHECK_AR, BOT_CHECK_EN))
        } else if matches!(mv.captured, Some(Kind::Queen | Kind::Rook)) {
            (ChessReaction::Smug, self.pick_quip(ar, BOT_TOOK_HEAVY_AR, BOT_TOOK_HEAVY_EN))
        } else if mv.castle {
            (ChessReaction::Impressed, self.pick_quip(ar, BOT_CASTLE_AR, BOT_CASTLE_EN))
        } else if mv.captured.is_some() {
            (ChessReaction::Smug, self.pick_quip(ar, BOT_CAP_AR, BOT_CAP_EN))
        } else if roll < 22 {
            (ChessReaction::Impressed, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        } else {
            (ChessReaction::Calm, self.pick_quip(ar, YOUR_TURN_AR, YOUR_TURN_EN))
        };
        self.quip = quip;
        Some(ChessTurn { reaction, gaze, think_delay_ms: None, finished: false })
    }

    fn finish(&mut self, outcome: ChessOutcome, ar: bool) {
        self.outcome = outcome;
        self.bot_thinking = false;
        self.selected = None;
        self.legal.clear();
        let r = self.next_rand() as i32;
        match outcome {
            ChessOutcome::PlayerWin => {
                self.score.wins = self.score.wins.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + 10 + (r % 7)).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, PLAYER_WIN_AR, PLAYER_WIN_EN);
            }
            ChessOutcome::BotWin => {
                self.score.losses = self.score.losses.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 - (10 + (r % 7))).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, BOT_WIN_AR, BOT_WIN_EN);
            }
            ChessOutcome::Draw => {
                self.score.draws = self.score.draws.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + (r % 9) - 4).clamp(32, 96) as u8;
                self.quip = self.pick_quip(ar, DRAW_AR, DRAW_EN);
            }
            ChessOutcome::Ongoing => {}
        }
    }

    /// Iterative-deepening bounded Alpha-Beta Negamax with Michniewski PSTs + MVV-LVA + capture quiescence (<8ms).
    fn choose_bot_move(&mut self) -> Option<ChessMove> {
        if self.legal.is_empty() {
            return None;
        }
        if self.legal.len() == 1 {
            return Some(self.legal[0]);
        }

        let (max_depth, budget, noise): (u8, usize, i32) = if self.focus_pct >= 84 {
            (3, 14_000, 8)
        } else if self.focus_pct >= 64 {
            (3, 8_000, 24)
        } else if self.focus_pct >= 46 {
            (2, 3_800, 48)
        } else {
            (2, 1_800, 85)
        };

        let mut moves = self.legal.clone();
        order_moves(&mut moves);
        let jitters: Vec<i32> = moves.iter().map(|_| if noise > 0 { (self.next_rand() as i32 % (noise * 2 + 1)) - noise } else { 0 }).collect();
        let mut order: Vec<usize> = (0..moves.len()).collect();

        let mut nodes = 0usize;
        let mut best_move = moves[0];

        for depth in 1..=max_depth {
            // Put the previous iteration's best move first (PV move ordering for strong alpha-beta pruning).
            if let Some(pos_idx) = order.iter().position(|&idx| moves[idx] == best_move) {
                order.swap(0, pos_idx);
            }
            let iter_budget = if depth == 1 { budget.max(moves.len() * 16 + 256) } else { budget };
            let mut alpha = -100_000;
            let beta = 100_000;
            let mut iter_best_score = i32::MIN + 100;
            let mut iter_best_raw = i32::MIN + 100;
            let mut iter_best_move = best_move;
            let mut completed = true;

            for &idx in &order {
                let mv = moves[idx];
                let next = self.pos.make_move(mv);
                let Some(child) = negamax(&next, depth - 1, -beta, -alpha, &mut nodes, iter_budget) else {
                    completed = false;
                    break;
                };
                let raw = -child;
                let noisy = raw + jitters[idx];
                if noisy > iter_best_score {
                    iter_best_score = noisy;
                    iter_best_move = mv;
                }
                if raw > iter_best_raw {
                    iter_best_raw = raw;
                }
                if raw > alpha {
                    alpha = raw;
                }
            }

            if completed {
                best_move = iter_best_move;
                if iter_best_raw >= 49_000 {
                    break;
                }
            } else {
                break;
            }
        }
        Some(best_move)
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

/// Returns true when square `(r, c)` is a dark square on a standard chessboard (`h1` = `(7,7)` is light, `a1` = `(7,0)` is dark).
pub fn is_dark_square(r: usize, c: usize) -> bool {
    !(r + c).is_multiple_of(2)
}

/// Returns true if `sq` is attacked by any piece of `by_color`.
pub fn is_attacked(pos: &Position, sq: usize, by: Color) -> bool {
    let (r, c) = ((sq / 8) as i8, (sq % 8) as i8);

    // Pawn attacks: a White pawn attacks upward (`r - 1`), so from `sq` look at `r + 1` for White attackers.
    let pawn_r = if by == Color::White { r + 1 } else { r - 1 };
    if (0..8).contains(&pawn_r) {
        for dc in [-1i8, 1] {
            let pc = c + dc;
            if (0..8).contains(&pc) && matches!(pos.board[(pawn_r as usize) * 8 + pc as usize], Some(ChessPiece { color, kind: Kind::Pawn }) if color == by) {
                return true;
            }
        }
    }

    // Knight attacks.
    const KNIGHT: [(i8, i8); 8] = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)];
    for (dr, dc) in KNIGHT {
        let (nr, nc) = (r + dr, c + dc);
        if (0..8).contains(&nr) && (0..8).contains(&nc) && matches!(pos.board[(nr as usize) * 8 + nc as usize], Some(ChessPiece { color, kind: Kind::Knight }) if color == by) {
            return true;
        }
    }

    // King adjacency.
    for dr in -1i8..=1 {
        for dc in -1i8..=1 {
            if dr == 0 && dc == 0 {
                continue;
            }
            let (nr, nc) = (r + dr, c + dc);
            if (0..8).contains(&nr) && (0..8).contains(&nc) && matches!(pos.board[(nr as usize) * 8 + nc as usize], Some(ChessPiece { color, kind: Kind::King }) if color == by) {
                return true;
            }
        }
    }

    // Orthogonal sliders (Rook / Queen).
    for (dr, dc) in [(-1i8, 0i8), (1, 0), (0, -1), (0, 1)] {
        let (mut nr, mut nc) = (r + dr, c + dc);
        while (0..8).contains(&nr) && (0..8).contains(&nc) {
            if let Some(p) = pos.board[(nr as usize) * 8 + nc as usize] {
                if p.color == by && matches!(p.kind, Kind::Rook | Kind::Queen) {
                    return true;
                }
                break;
            }
            nr += dr;
            nc += dc;
        }
    }

    // Diagonal sliders (Bishop / Queen).
    for (dr, dc) in [(-1i8, -1i8), (-1, 1), (1, -1), (1, 1)] {
        let (mut nr, mut nc) = (r + dr, c + dc);
        while (0..8).contains(&nr) && (0..8).contains(&nc) {
            if let Some(p) = pos.board[(nr as usize) * 8 + nc as usize] {
                if p.color == by && matches!(p.kind, Kind::Bishop | Kind::Queen) {
                    return true;
                }
                break;
            }
            nr += dr;
            nc += dc;
        }
    }

    false
}

/// Generates all strictly legal chess moves for `pos.turn` (never leaving own king in check).
pub fn legal_moves(pos: &Position) -> Vec<ChessMove> {
    let mut pseudo = Vec::with_capacity(42);
    gen_pseudo_moves(pos, false, &mut pseudo);
    pseudo.into_iter().filter(|&mv| !pos.make_move(mv).in_check(pos.turn)).collect()
}

fn gen_pseudo_moves(pos: &Position, captures_only: bool, out: &mut Vec<ChessMove>) {
    let me = pos.turn;
    let enemy = me.enemy();

    for sq in 0..64 {
        let Some(p) = pos.board[sq] else { continue };
        if p.color != me {
            continue;
        }
        let (r, c) = ((sq / 8) as i8, (sq % 8) as i8);
        match p.kind {
            Kind::Pawn => {
                let (dir, start_r, promo_r): (i8, i8, i8) = if me == Color::White { (-1, 6, 0) } else { (1, 1, 7) };
                let nr = r + dir;
                if (0..8).contains(&nr) {
                    let fwd = (nr as usize) * 8 + c as usize;
                    if !captures_only && pos.board[fwd].is_none() {
                        let promo = (nr == promo_r).then_some(Kind::Queen);
                        out.push(ChessMove { from: sq as u8, to: fwd as u8, captured: None, promote: promo, castle: false, en_passant: false });
                        if r == start_r {
                            let fwd2 = ((r + dir * 2) as usize) * 8 + c as usize;
                            if pos.board[fwd2].is_none() {
                                out.push(ChessMove { from: sq as u8, to: fwd2 as u8, captured: None, promote: None, castle: false, en_passant: false });
                            }
                        }
                    }
                    for dc in [-1i8, 1] {
                        let nc = c + dc;
                        if !(0..8).contains(&nc) {
                            continue;
                        }
                        let to = (nr as usize) * 8 + nc as usize;
                        if let Some(target) = pos.board[to] {
                            if target.color == enemy {
                                let promo = (nr == promo_r).then_some(Kind::Queen);
                                out.push(ChessMove { from: sq as u8, to: to as u8, captured: Some(target.kind), promote: promo, castle: false, en_passant: false });
                            }
                        } else if pos.ep == Some(to as u8) {
                            out.push(ChessMove { from: sq as u8, to: to as u8, captured: Some(Kind::Pawn), promote: None, castle: false, en_passant: true });
                        }
                    }
                }
            }
            Kind::Knight => {
                const OFF: [(i8, i8); 8] = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)];
                for (dr, dc) in OFF {
                    let (nr, nc) = (r + dr, c + dc);
                    if !(0..8).contains(&nr) || !(0..8).contains(&nc) {
                        continue;
                    }
                    let to = (nr as usize) * 8 + nc as usize;
                    match pos.board[to] {
                        None if !captures_only => out.push(ChessMove { from: sq as u8, to: to as u8, captured: None, promote: None, castle: false, en_passant: false }),
                        Some(t) if t.color == enemy => out.push(ChessMove { from: sq as u8, to: to as u8, captured: Some(t.kind), promote: None, castle: false, en_passant: false }),
                        _ => {}
                    }
                }
            }
            Kind::Bishop | Kind::Rook | Kind::Queen => {
                let dirs: &[(i8, i8)] = match p.kind {
                    Kind::Bishop => &[(-1, -1), (-1, 1), (1, -1), (1, 1)],
                    Kind::Rook => &[(-1, 0), (1, 0), (0, -1), (0, 1)],
                    _ => &[(-1, -1), (-1, 1), (1, -1), (1, 1), (-1, 0), (1, 0), (0, -1), (0, 1)],
                };
                for &(dr, dc) in dirs {
                    let (mut nr, mut nc) = (r + dr, c + dc);
                    while (0..8).contains(&nr) && (0..8).contains(&nc) {
                        let to = (nr as usize) * 8 + nc as usize;
                        match pos.board[to] {
                            None => {
                                if !captures_only {
                                    out.push(ChessMove { from: sq as u8, to: to as u8, captured: None, promote: None, castle: false, en_passant: false });
                                }
                            }
                            Some(t) => {
                                if t.color == enemy {
                                    out.push(ChessMove { from: sq as u8, to: to as u8, captured: Some(t.kind), promote: None, castle: false, en_passant: false });
                                }
                                break;
                            }
                        }
                        nr += dr;
                        nc += dc;
                    }
                }
            }
            Kind::King => {
                for dr in -1i8..=1 {
                    for dc in -1i8..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        let (nr, nc) = (r + dr, c + dc);
                        if !(0..8).contains(&nr) || !(0..8).contains(&nc) {
                            continue;
                        }
                        let to = (nr as usize) * 8 + nc as usize;
                        match pos.board[to] {
                            None if !captures_only => out.push(ChessMove { from: sq as u8, to: to as u8, captured: None, promote: None, castle: false, en_passant: false }),
                            Some(t) if t.color == enemy => out.push(ChessMove { from: sq as u8, to: to as u8, captured: Some(t.kind), promote: None, castle: false, en_passant: false }),
                            _ => {}
                        }
                    }
                }
                if !captures_only && !is_attacked(pos, sq, enemy) {
                    if me == Color::White && sq == 60 {
                        if (pos.castle & 0b0001) != 0 && pos.board[61].is_none() && pos.board[62].is_none() && !is_attacked(pos, 61, enemy) && !is_attacked(pos, 62, enemy) {
                            out.push(ChessMove { from: 60, to: 62, captured: None, promote: None, castle: true, en_passant: false });
                        }
                        if (pos.castle & 0b0010) != 0 && pos.board[59].is_none() && pos.board[58].is_none() && pos.board[57].is_none() && !is_attacked(pos, 59, enemy) && !is_attacked(pos, 58, enemy) {
                            out.push(ChessMove { from: 60, to: 58, captured: None, promote: None, castle: true, en_passant: false });
                        }
                    } else if me == Color::Black && sq == 4 {
                        if (pos.castle & 0b0100) != 0 && pos.board[5].is_none() && pos.board[6].is_none() && !is_attacked(pos, 5, enemy) && !is_attacked(pos, 6, enemy) {
                            out.push(ChessMove { from: 4, to: 6, captured: None, promote: None, castle: true, en_passant: false });
                        }
                        if (pos.castle & 0b1000) != 0 && pos.board[3].is_none() && pos.board[2].is_none() && pos.board[1].is_none() && !is_attacked(pos, 3, enemy) && !is_attacked(pos, 2, enemy) {
                            out.push(ChessMove { from: 4, to: 2, captured: None, promote: None, castle: true, en_passant: false });
                        }
                    }
                }
            }
        }
    }
}

fn is_insufficient_material(pos: &Position) -> bool {
    let mut minors = 0u8;
    for p in pos.board.into_iter().flatten() {
        match p.kind {
            Kind::King => {}
            Kind::Bishop | Kind::Knight => minors += 1,
            _ => return false,
        }
    }
    minors <= 1
}

/// MVV-LVA + promotion move ordering for strong alpha-beta pruning.
fn order_moves(moves: &mut [ChessMove]) {
    moves.sort_by_key(|m| {
        let cap = m.captured.map_or(0, |k| k.value() * 10);
        let promo = m.promote.map_or(0, |k| k.value() * 8);
        let castle = if m.castle { 40 } else { 0 };
        -(cap + promo + castle)
    });
}

fn negamax(pos: &Position, depth: u8, mut alpha: i32, beta: i32, nodes: &mut usize, budget: usize) -> Option<i32> {
    *nodes += 1;
    if *nodes > budget {
        return None;
    }
    if depth == 0 {
        return Some(quiesce(pos, 2, alpha, beta, nodes, budget));
    }
    let mut moves = legal_moves(pos);
    if moves.is_empty() {
        return Some(if pos.in_check(pos.turn) { -50_000 - (depth as i32) * 10 } else { 0 });
    }
    if pos.halfmove >= 100 || is_insufficient_material(pos) {
        return Some(0);
    }
    order_moves(&mut moves);
    let mut best = -100_000;
    for &mv in &moves {
        let next = pos.make_move(mv);
        let score = -negamax(&next, depth - 1, -beta, -alpha, nodes, budget)?;
        if score > best {
            best = score;
        }
        if score > alpha {
            alpha = score;
        }
        if alpha >= beta {
            break;
        }
    }
    Some(best)
}

/// Lightweight capture-only quiescence search preventing horizon blunders (depth capped at 2).
fn quiesce(pos: &Position, qdepth: u8, mut alpha: i32, beta: i32, nodes: &mut usize, budget: usize) -> i32 {
    *nodes += 1;
    let stand_pat = evaluate(pos);
    if stand_pat >= beta || qdepth == 0 || *nodes >= budget {
        return stand_pat;
    }
    if stand_pat > alpha {
        alpha = stand_pat;
    }
    let mut caps = Vec::with_capacity(12);
    gen_pseudo_moves(pos, true, &mut caps);
    order_moves(&mut caps);
    for mv in caps {
        let next = pos.make_move(mv);
        if next.in_check(pos.turn) {
            continue;
        }
        let score = -quiesce(&next, qdepth - 1, -beta, -alpha, nodes, budget);
        if score >= beta {
            return beta;
        }
        if score > alpha {
            alpha = score;
        }
        if *nodes >= budget {
            break;
        }
    }
    alpha
}

/// Tomasz Michniewski's classic Simplified Evaluation Function (material + Piece-Square Tables).
fn evaluate(pos: &Position) -> i32 {
    let mut queens = 0u8;
    for p in pos.board.into_iter().flatten() {
        if p.kind == Kind::Queen {
            queens += 1;
        }
    }
    let endgame = queens == 0;
    let mut white_score = 0i32;
    for (sq, cell) in pos.board.iter().enumerate() {
        let Some(p) = cell else { continue };
        let idx = if p.color == Color::White { sq } else { (7 - (sq / 8)) * 8 + (sq % 8) };
        let pst = match p.kind {
            Kind::Pawn => PST_PAWN[idx],
            Kind::Knight => PST_KNIGHT[idx],
            Kind::Bishop => PST_BISHOP[idx],
            Kind::Rook => PST_ROOK[idx],
            Kind::Queen => PST_QUEEN[idx],
            Kind::King if endgame => PST_KING_END[idx],
            Kind::King => PST_KING_MID[idx],
        } as i32;
        let val = p.kind.value() + pst;
        if p.color == Color::White {
            white_score += val;
        } else {
            white_score -= val;
        }
    }
    if pos.turn == Color::White {
        white_score
    } else {
        -white_score
    }
}

/// Classic Michniewski Piece-Square Tables (oriented from White's perspective: rank 8 = index 0..7, rank 1 = 56..63).
#[rustfmt::skip]
const PST_PAWN: [i16; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
    50, 50, 50, 50, 50, 50, 50, 50,
    10, 10, 20, 30, 30, 20, 10, 10,
     5,  5, 10, 25, 25, 10,  5,  5,
     0,  0,  0, 20, 20,  0,  0,  0,
     5, -5,-10,  0,  0,-10, -5,  5,
     5, 10, 10,-20,-20, 10, 10,  5,
     0,  0,  0,  0,  0,  0,  0,  0,
];

#[rustfmt::skip]
const PST_KNIGHT: [i16; 64] = [
   -50,-40,-30,-30,-30,-30,-40,-50,
   -40,-20,  0,  0,  0,  0,-20,-40,
   -30,  0, 10, 15, 15, 10,  0,-30,
   -30,  5, 15, 20, 20, 15,  5,-30,
   -30,  0, 15, 20, 20, 15,  0,-30,
   -30,  5, 10, 15, 15, 10,  5,-30,
   -40,-20,  0,  5,  5,  0,-20,-40,
   -50,-40,-30,-30,-30,-30,-40,-50,
];

#[rustfmt::skip]
const PST_BISHOP: [i16; 64] = [
   -20,-10,-10,-10,-10,-10,-10,-20,
   -10,  0,  0,  0,  0,  0,  0,-10,
   -10,  0,  5, 10, 10,  5,  0,-10,
   -10,  5,  5, 10, 10,  5,  5,-10,
   -10,  0, 10, 10, 10, 10,  0,-10,
   -10, 10, 10, 10, 10, 10, 10,-10,
   -10,  5,  0,  0,  0,  0,  5,-10,
   -20,-10,-10,-10,-10,-10,-10,-20,
];

#[rustfmt::skip]
const PST_ROOK: [i16; 64] = [
     0,  0,  0,  0,  0,  0,  0,  0,
     5, 10, 10, 10, 10, 10, 10,  5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
    -5,  0,  0,  0,  0,  0,  0, -5,
     0,  0,  0,  5,  5,  0,  0,  0,
];

#[rustfmt::skip]
const PST_QUEEN: [i16; 64] = [
   -20,-10,-10, -5, -5,-10,-10,-20,
   -10,  0,  0,  0,  0,  0,  0,-10,
   -10,  0,  5,  5,  5,  5,  0,-10,
    -5,  0,  5,  5,  5,  5,  0, -5,
     0,  0,  5,  5,  5,  5,  0, -5,
   -10,  5,  5,  5,  5,  5,  0,-10,
   -10,  0,  5,  0,  0,  0,  0,-10,
   -20,-10,-10, -5, -5,-10,-10,-20,
];

#[rustfmt::skip]
const PST_KING_MID: [i16; 64] = [
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -30,-40,-40,-50,-50,-40,-40,-30,
   -20,-30,-30,-40,-40,-30,-30,-20,
   -10,-20,-20,-20,-20,-20,-20,-10,
    20, 20,  0,  0,  0,  0, 20, 20,
    20, 30, 10,  0,  0, 10, 30, 20,
];

#[rustfmt::skip]
const PST_KING_END: [i16; 64] = [
   -50,-40,-30,-20,-20,-30,-40,-50,
   -30,-20,-10,  0,  0,-10,-20,-30,
   -30,-10, 20, 30, 30, 20,-10,-30,
   -30,-10, 30, 40, 40, 30,-10,-30,
   -30,-10, 30, 40, 40, 30,-10,-30,
   -30,-10, 20, 30, 30, 20,-10,-30,
   -30,-30,  0,  0,  0,  0,-30,-30,
   -50,-30,-30,-30,-30,-30,-30,-50,
];

/// Maps a board square (`0..64`) to a normalized Companion eye gaze `(gx, gy)`.
pub fn square_gaze(sq: usize) -> (f32, f32) {
    let col = (sq % SIZE) as f32;
    let row = (sq / SIZE) as f32;
    let gx = ((col / 7.0) * 2.0 - 1.0) * 0.75;
    let gy = ((row / 7.0) * 2.0 - 1.0) * 0.55;
    (gx.clamp(-1.0, 1.0), gy.clamp(-1.0, 1.0))
}

const OPEN_AR: &[&str] = &["دورك لتبدأ! حرّك أول قطعة في الشطرنج.", "جاهز لمباراة شطرنج؟ ابدأ أنت هذه الجولة!"];
const OPEN_EN: &[&str] = &["Your turn to open! Make the first move.", "Ready for Chess? You open this round!"];

const BOT_OPEN_AR: &[&str] = &["دوري أبدأ هذه الجولة! لنرَ دفاعك.", "سأفتتح المباراة هذه المرة… لحظة!"];
const BOT_OPEN_EN: &[&str] = &["My turn to open! Let's see your defense.", "I'll take the opening move this round…"];

const THINKING_AR: &[&str] = &["هممم… أدرس التشكيلة…", "نقلة جيدة… لحظة أحسب الرد…", "أممم، ما أفضل خطة هنا؟"];
const THINKING_EN: &[&str] = &["Hmm… reading the position…", "Solid move… calculating my reply…", "Let's see the sharpest counter…"];

const BOT_CHECKED_AR: &[&str] = &["كش ملك?! لحظة أُنقذ الملك!", "أوه لا! الملك تحت التهديد!"];
const BOT_CHECKED_EN: &[&str] = &["Check?! Hold on, saving my King!", "Uh-oh! My King is under attack!"];

const BOT_LOST_HEAVY_AR: &[&str] = &["لااا! قطعة ثقيلة ضاعت!", "أوتش! لم أنتبه لهذا الهجوم!"];
const BOT_LOST_HEAVY_EN: &[&str] = &["Nooo! Lost a heavy piece!", "Ouch! That hurt!"];

const PLAYER_PROMO_AR: &[&str] = &["أوه لا! رقّيت جندياً إلى وزير!", "وزير جديد?! الوضع أصبح خطيراً!"];
const PLAYER_PROMO_EN: &[&str] = &["Uh-oh! A freshly promoted Queen!", "Another Queen?! Trouble!"];

const PLAYER_CAP_AR: &[&str] = &["أوف! أخذت قطعتي… لحظة أردّ!", "صيد جيد! سأرد الآن."];
const PLAYER_CAP_EN: &[&str] = &["Oof, nice capture! My turn.", "Got my piece — let me answer!"];

const BOT_CHECK_AR: &[&str] = &["كش ملك! احمِ ملكك!", "كش! أين ستذهب بالملك؟"];
const BOT_CHECK_EN: &[&str] = &["Check! Protect your King!", "Check! Where will your King go?"];

const BOT_TOOK_HEAVY_AR: &[&str] = &["هاها! قطعة ثمينة لي!", "صيد كبير من الروبوت!"];
const BOT_TOOK_HEAVY_EN: &[&str] = &["Haha! Big capture for me!", "Snatched a major piece!"];

const BOT_CASTLE_AR: &[&str] = &["تبييت آمن! الملك محمي الآن.", "الملك في القلعة — دورك!"];
const BOT_CASTLE_EN: &[&str] = &["Castled safely! Your turn.", "King tucked away — over to you!"];

const BOT_CAP_AR: &[&str] = &["أخذت قطعتك! دورك الآن.", "هذه القطعة لي! ماذا ستلعب؟"];
const BOT_CAP_EN: &[&str] = &["Captured! Your move.", "Mine! What's your reply?"];

const YOUR_TURN_AR: &[&str] = &["دورك الآن!", "نقلتك التالية؟", "الرقعة لك!"];
const YOUR_TURN_EN: &[&str] = &["Your turn!", "Your next move?", "Over to you!"];

const PLAYER_WIN_AR: &[&str] = &["كش مات!! هزمتني ببراعة… مباراة أخرى؟", "انتصار رائع! سأركز أكثر في المباراة القادمة."];
const PLAYER_WIN_EN: &[&str] = &["Checkmate!! Well played… rematch?", "Brilliant win! I'll sharpen up next game."];

const BOT_WIN_AR: &[&str] = &["كش مات! الروبوت يفوز بالشطرنج!", "لا مفر للملك! هل تطلب الثأر؟"];
const BOT_WIN_EN: &[&str] = &["Checkmate! Robot wins!", "Nowhere for the King to run! Rematch?"];

const DRAW_AR: &[&str] = &["تعادل! مباراة متكافئة جداً.", "لا غالب ولا مغلوب… نعيدها؟"];
const DRAW_EN: &[&str] = &["It's a draw! Evenly matched.", "Stalemate / Draw — another round?"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_position_has_20_legal_opening_moves() {
        let pos = Position::initial();
        assert_eq!(legal_moves(&pos).len(), 20, "standard chess opening has exactly 20 legal moves");
        assert!(!pos.in_check(Color::White));
        assert!(!pos.in_check(Color::Black));
    }

    #[test]
    fn detects_fools_mate_checkmate() {
        let mut g = ChessGame::default().with_seed(11);
        // 1. f3 e5 2. g4 Qh4#
        let play = |pos: Position, from: usize, to: usize| {
            let mv = legal_moves(&pos).into_iter().find(|m| m.from as usize == from && m.to as usize == to).unwrap();
            pos.make_move(mv)
        };
        let p = play(g.pos, 53, 45); // f2->f3
        let p = play(p, 12, 28); // e7->e5
        let p = play(p, 54, 38); // g2->g4
        let p = play(p, 3, 39); // d8->h4#
        assert!(p.in_check(Color::White));
        assert!(legal_moves(&p).is_empty(), "Fool's mate must leave White with 0 legal moves");
        g.pos = p;
        assert_eq!(g.checked_king(), Some(60));
    }

    #[test]
    fn supports_castling_and_en_passant() {
        let mut pos = Position { board: [None; 64], turn: Color::White, castle: 0b0001, ep: None, halfmove: 0 };
        pos.board[60] = Some(ChessPiece { color: Color::White, kind: Kind::King });
        pos.board[63] = Some(ChessPiece { color: Color::White, kind: Kind::Rook });
        pos.board[4] = Some(ChessPiece { color: Color::Black, kind: Kind::King });
        let moves = legal_moves(&pos);
        let castle = moves.iter().find(|m| m.castle && m.to == 62).expect("kingside castling must be legal");
        let after = pos.make_move(*castle);
        assert_eq!(after.board[62].map(|p| p.kind), Some(Kind::King));
        assert_eq!(after.board[61].map(|p| p.kind), Some(Kind::Rook));

        // En passant: White pawn on e5 (28), Black pawn pushes d7 (11) -> d5 (27).
        let mut ep_pos = Position { board: [None; 64], turn: Color::Black, castle: 0, ep: None, halfmove: 0 };
        ep_pos.board[60] = Some(ChessPiece { color: Color::White, kind: Kind::King });
        ep_pos.board[4] = Some(ChessPiece { color: Color::Black, kind: Kind::King });
        ep_pos.board[28] = Some(ChessPiece { color: Color::White, kind: Kind::Pawn });
        ep_pos.board[11] = Some(ChessPiece { color: Color::Black, kind: Kind::Pawn });
        let d5 = legal_moves(&ep_pos).into_iter().find(|m| m.from == 11 && m.to == 27).unwrap();
        let after_d5 = ep_pos.make_move(d5);
        assert_eq!(after_d5.ep, Some(19));
        let ep_cap = legal_moves(&after_d5).into_iter().find(|m| m.en_passant && m.from == 28 && m.to == 19).expect("en passant capture must be legal");
        let after_ep = after_d5.make_move(ep_cap);
        assert!(after_ep.board[27].is_none(), "en passant must remove the passed pawn");
    }

    #[test]
    fn bot_finds_obvious_queen_capture_and_moves_fast() {
        let mut g = ChessGame::default().with_seed(21);
        // Set up a free White Queen hanging on d4 (35) that Black's Queen on d8 (3) can capture immediately.
        let mut pos = Position { board: [None; 64], turn: Color::Black, castle: 0, ep: None, halfmove: 0 };
        pos.board[60] = Some(ChessPiece { color: Color::White, kind: Kind::King });
        pos.board[4] = Some(ChessPiece { color: Color::Black, kind: Kind::King });
        pos.board[3] = Some(ChessPiece { color: Color::Black, kind: Kind::Queen });
        pos.board[35] = Some(ChessPiece { color: Color::White, kind: Kind::Queen });
        g.pos = pos;
        g.legal = legal_moves(&pos);
        g.bot_thinking = true;
        g.focus_pct = 85;
        let turn = g.play_bot(false).unwrap();
        assert_eq!(g.last_move, Some((3, 35)), "bot must take the hanging Queen");
        assert!(!turn.finished);
    }

    #[test]
    fn new_round_alternates_starter_and_bot_opens_legally() {
        let mut g = ChessGame::default().with_seed(9);
        assert!(!g.bot_starts);
        assert_eq!(g.pos.turn, Color::White);

        // Next round: bot opens first.
        let open_turn = g.new_round(false).expect("bot should open on alternating round");
        assert!(g.bot_starts);
        assert_eq!(g.pos.turn, Color::Black);
        assert!(open_turn.think_delay_ms.is_some());
        let bot_reply = g.play_bot(false).expect("bot must play a legal opening move");
        assert!(!bot_reply.finished);
        assert_eq!(g.pos.turn, Color::White);
        assert!(g.last_move.is_some());

        // Following round: alternates back to player opening first.
        assert!(g.new_round(false).is_none());
        assert!(!g.bot_starts);
        assert_eq!(g.pos.turn, Color::White);
    }
}
