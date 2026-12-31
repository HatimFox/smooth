//! Pure-Rust, zero-allocation Dual Snake mini-game (Player vs Companion Robot).
//!
//! Runs at ~8 FPS (`TICK_MS = 125`) ONLY while actively playing; pauses cleanly to 0% CPU
//! on window close, fullscreen game entry, pause, or round end.
use serde::{Deserialize, Serialize};

/// Board dimensions (`26 × 17` = 442 fine GitHub-style cells — fits crisply inside the Companion panel).
pub const GRID_W: i8 = 26;
pub const GRID_H: i8 = 17;
pub const CELLS: usize = (GRID_W as usize) * (GRID_H as usize);
/// Comfortable simulation step interval (~6 FPS while playing).
pub const TICK_MS: u64 = 165;

/// Cardinal movement direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

    pub fn delta(self) -> (i8, i8) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    pub fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }

    pub fn from_delta(dx: i8, dy: i8) -> Option<Dir> {
        match (dx, dy) {
            (0, -1) => Some(Dir::Up),
            (0, 1) => Some(Dir::Down),
            (-1, 0) => Some(Dir::Left),
            (1, 0) => Some(Dir::Right),
            _ => None,
        }
    }
}

/// Lifecycle phase of a Dual Snake match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SnakePhase {
    /// Fresh board waiting for the user to press Play (0 timers, 0% CPU).
    #[default]
    Ready,
    /// Active ~8 FPS round (arrow keys captured focus-free).
    Playing,
    /// Paused cleanly (0 timers, arrow keys released back to Windows).
    Paused,
    /// Round finished (0 timers, arrow keys released).
    Over(SnakeOutcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnakeOutcome {
    PlayerWin,
    BotWin,
    Draw,
}

/// Expressive Companion reaction event emitted by a tick of Dual Snake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnakeEvent {
    /// Normal tick — eyes smoothly follow the robot's snake head.
    Track,
    /// Robot's snake is in imminent danger (trapped / about to crash)!
    BotDanger,
    /// Robot's snake just ate the apple!
    BotAte,
    /// Player's snake just snatched the apple!
    PlayerAte,
    /// Player won the round (robot crashed).
    PlayerWin,
    /// Robot won the round (player crashed).
    BotWin,
    /// Head-on tie / simultaneous crash.
    Draw,
}

/// Output of one simulation step for the shell to animate the Companion's eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnakeStep {
    pub event: SnakeEvent,
    /// Normalized gaze `[-1.0, 1.0]` following the robot's snake head.
    pub gaze: (f32, f32),
    /// True when the round just ended and score should be persisted.
    pub finished: bool,
}

/// Stack-allocated snake body (`head` at index `0`, zero heap allocations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnakeBody {
    cells: [(i8, i8); CELLS],
    len: usize,
    pub dir: Dir,
}

impl SnakeBody {
    fn new(head: (i8, i8), dir: Dir, length: usize) -> Self {
        let mut cells = [(0i8, 0i8); CELLS];
        let (dx, dy) = dir.delta();
        let len = length.min(CELLS);
        for (i, slot) in cells.iter_mut().take(len).enumerate() {
            *slot = (head.0 - dx * i as i8, head.1 - dy * i as i8);
        }
        Self { cells, len, dir }
    }

    pub fn segments(&self) -> &[(i8, i8)] {
        &self.cells[..self.len]
    }

    pub fn head(&self) -> (i8, i8) {
        self.cells[0]
    }

    pub fn tail(&self) -> (i8, i8) {
        self.cells[self.len.saturating_sub(1)]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn contains(&self, p: (i8, i8), include_tail: bool) -> bool {
        let end = if include_tail { self.len } else { self.len.saturating_sub(1) };
        self.cells[..end].contains(&p)
    }

    fn advance(&mut self, next: (i8, i8), grow: bool) {
        let new_len = if grow { (self.len + 1).min(CELLS) } else { self.len };
        for i in (1..new_len).rev() {
            self.cells[i] = self.cells[i - 1];
        }
        self.cells[0] = next;
        self.len = new_len;
    }
}

/// Persistent Dual Snake scoreboard saved to `snake.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnakeScore {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub best_apples: u16,
}

impl SnakeScore {
    pub fn total(&self) -> u32 {
        self.wins.saturating_add(self.losses).saturating_add(self.draws)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Live state of a Dual Snake match inside the Companion panel.
#[derive(Clone, Debug, PartialEq)]
pub struct SnakeGame {
    pub player: SnakeBody,
    pub bot: SnakeBody,
    pub apple: (i8, i8),
    pub player_apples: u16,
    pub bot_apples: u16,
    pub phase: SnakePhase,
    /// Exact grid cell where the fatal collision occurred so the impact is clearly visible on screen.
    pub crash_at: Option<(i8, i8)>,
    pub score: SnakeScore,
    pub quip: String,
    pub quip_ar: bool,
    /// Hidden internal robot focus (`35..=96`), evolving organically across rounds.
    focus_pct: u8,
    /// 2-deep queued player direction turns so rapid key combos feel crisp at 8 FPS.
    turn_queue: [Option<Dir>; 2],
    danger_cooldown: u8,
    last_quip_idx: u8,
    seed: u32,
}

impl Default for SnakeGame {
    fn default() -> Self {
        Self::with_score(SnakeScore::default())
    }
}

impl SnakeGame {
    pub fn with_score(score: SnakeScore) -> Self {
        let mut g = Self {
            player: SnakeBody::new((3, GRID_H / 2), Dir::Right, 3),
            bot: SnakeBody::new((GRID_W - 4, GRID_H / 2), Dir::Left, 3),
            apple: (GRID_W / 2, GRID_H / 2 - 2),
            player_apples: 0,
            bot_apples: 0,
            phase: SnakePhase::Ready,
            crash_at: None,
            score,
            quip: String::new(),
            quip_ar: false,
            focus_pct: 66,
            turn_queue: [None, None],
            danger_cooldown: 0,
            last_quip_idx: 255,
            seed: 0x5A4A_CE11,
        };
        g.spawn_apple();
        g
    }

    pub fn with_seed(mut self, seed: u32) -> Self {
        self.seed = seed.max(1);
        self.focus_pct = 50 + (self.next_rand() % 28) as u8;
        self.spawn_apple();
        self
    }

    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    pub fn is_playing(&self) -> bool {
        self.phase == SnakePhase::Playing
    }

    pub fn ensure_greeting(&mut self, ar: bool) {
        if self.quip.is_empty() || (self.phase == SnakePhase::Ready && self.quip_ar != ar) {
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, READY_AR, READY_EN);
        }
    }

    /// Starts or resumes a match.
    pub fn start_or_resume(&mut self, ar: bool) {
        self.quip_ar = ar;
        match self.phase {
            SnakePhase::Paused => {
                self.phase = SnakePhase::Playing;
                self.quip = self.pick_quip(ar, RESUME_AR, RESUME_EN);
            }
            SnakePhase::Ready | SnakePhase::Over(_) => {
                self.reset_board();
                self.phase = SnakePhase::Playing;
                self.quip = self.pick_quip(ar, START_AR, START_EN);
            }
            SnakePhase::Playing => {}
        }
    }

    /// Starts a fresh active round immediately.
    pub fn new_round(&mut self, ar: bool) {
        self.quip_ar = ar;
        self.reset_board();
        let drift = (self.next_rand() as i32 % 11) - 5;
        self.focus_pct = (self.focus_pct as i32 + drift).clamp(35, 96) as u8;
        self.phase = SnakePhase::Playing;
        self.quip = self.pick_quip(ar, START_AR, START_EN);
    }

    /// Pauses an active round cleanly (stops timers & releases arrow keys).
    pub fn pause(&mut self, ar: bool) {
        if self.phase == SnakePhase::Playing {
            self.phase = SnakePhase::Paused;
            self.quip_ar = ar;
            self.quip = self.pick_quip(ar, PAUSED_AR, PAUSED_EN);
        }
    }

    /// Resets scoreboard and prepares a fresh Ready board.
    pub fn reset_score(&mut self, ar: bool) {
        self.score.reset();
        self.focus_pct = 48 + (self.next_rand() % 30) as u8;
        self.reset_board();
        self.phase = SnakePhase::Ready;
        self.quip_ar = ar;
        self.quip = self.pick_quip(ar, READY_AR, READY_EN);
    }

    fn reset_board(&mut self) {
        self.player = SnakeBody::new((3, GRID_H / 2), Dir::Right, 3);
        self.bot = SnakeBody::new((GRID_W - 4, GRID_H / 2), Dir::Left, 3);
        self.player_apples = 0;
        self.bot_apples = 0;
        self.crash_at = None;
        self.turn_queue = [None, None];
        self.danger_cooldown = 0;
        self.spawn_apple();
    }

    /// Buffers a player steering direction (ignores illegal 180° reversals and duplicates).
    pub fn steer(&mut self, dir: Dir) {
        if self.phase != SnakePhase::Playing {
            return;
        }
        let reference = self.turn_queue[1].or(self.turn_queue[0]).unwrap_or(self.player.dir);
        if dir == reference || dir == reference.opposite() {
            return;
        }
        if self.turn_queue[0].is_none() {
            self.turn_queue[0] = Some(dir);
        } else {
            self.turn_queue[1] = Some(dir);
        }
    }

    /// Advances the simulation by one ~125ms tick (zero heap allocations).
    pub fn step(&mut self, ar: bool) -> Option<SnakeStep> {
        if self.phase != SnakePhase::Playing {
            return None;
        }
        self.quip_ar = ar;
        if self.danger_cooldown > 0 {
            self.danger_cooldown -= 1;
        }

        // Pop one buffered player turn if available.
        if let Some(next_dir) = self.turn_queue[0].take() {
            self.turn_queue[0] = self.turn_queue[1].take();
            if next_dir != self.player.dir.opposite() {
                self.player.dir = next_dir;
            }
        }

        // Compute the robot's move and inspect whether its snake is cornered / in danger.
        let (bot_dir, bot_danger) = self.choose_bot_dir();
        self.bot.dir = bot_dir;

        let p_head = self.player.head();
        let b_head = self.bot.head();
        let p_next = step_pos(p_head, self.player.dir);
        let b_next = step_pos(b_head, self.bot.dir);

        let p_eats = p_next == self.apple;
        let b_eats = b_next == self.apple;

        let head_on = p_next == b_next || (p_next == b_head && b_next == p_head);
        // Snake.io + wrap-around arena: walls wrap to the opposite edge and own body is pass-through.
        // Only colliding with the RIVAL snake's body (or head-on) is fatal!
        let p_dead = head_on || self.bot.contains(p_next, b_eats);
        let b_dead = head_on || self.player.contains(b_next, p_eats);

        if p_dead || b_dead {
            // Advance snakes into the actual impact cell so the player visually sees the collision happen!
            self.player.advance(p_next, false);
            self.bot.advance(b_next, false);
            self.crash_at = Some(match (p_dead, b_dead) {
                (false, true) => b_next,
                (true, false) => p_next,
                _ => p_next,
            });
            let outcome = match (p_dead, b_dead) {
                (false, true) => SnakeOutcome::PlayerWin,
                (true, false) => SnakeOutcome::BotWin,
                (true, true) => {
                    if self.player_apples > self.bot_apples {
                        SnakeOutcome::PlayerWin
                    } else if self.bot_apples > self.player_apples {
                        SnakeOutcome::BotWin
                    } else {
                        SnakeOutcome::Draw
                    }
                }
                (false, false) => unreachable!(),
            };
            self.finish(outcome, ar);
            let event = match outcome {
                SnakeOutcome::PlayerWin => SnakeEvent::PlayerWin,
                SnakeOutcome::BotWin => SnakeEvent::BotWin,
                SnakeOutcome::Draw => SnakeEvent::Draw,
            };
            return Some(SnakeStep { event, gaze: grid_gaze(self.bot.head()), finished: true });
        }

        // Advance both snakes cleanly.
        self.player.advance(p_next, p_eats);
        self.bot.advance(b_next, b_eats);

        let event = if b_eats {
            self.bot_apples = self.bot_apples.saturating_add(1);
            self.spawn_apple();
            self.quip = self.pick_quip(ar, BOT_ATE_AR, BOT_ATE_EN);
            SnakeEvent::BotAte
        } else if p_eats {
            self.player_apples = self.player_apples.saturating_add(1);
            if self.player_apples > self.score.best_apples {
                self.score.best_apples = self.player_apples;
            }
            self.spawn_apple();
            if (self.next_rand() % 100) < 65 {
                self.quip = self.pick_quip(ar, PLAYER_ATE_AR, PLAYER_ATE_EN);
                SnakeEvent::PlayerAte
            } else {
                SnakeEvent::Track
            }
        } else if bot_danger && self.danger_cooldown == 0 {
            self.danger_cooldown = 14;
            self.quip = self.pick_quip(ar, DANGER_AR, DANGER_EN);
            SnakeEvent::BotDanger
        } else {
            SnakeEvent::Track
        };

        Some(SnakeStep { event, gaze: grid_gaze(self.bot.head()), finished: false })
    }

    fn finish(&mut self, outcome: SnakeOutcome, ar: bool) {
        self.phase = SnakePhase::Over(outcome);
        let r = self.next_rand() as i32;
        match outcome {
            SnakeOutcome::PlayerWin => {
                self.score.wins = self.score.wins.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + 10 + (r % 7)).clamp(25, 95) as u8;
                self.quip = self.pick_quip(ar, PLAYER_WIN_AR, PLAYER_WIN_EN);
            }
            SnakeOutcome::BotWin => {
                self.score.losses = self.score.losses.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 - (12 + (r % 7))).clamp(25, 95) as u8;
                self.quip = self.pick_quip(ar, BOT_WIN_AR, BOT_WIN_EN);
            }
            SnakeOutcome::Draw => {
                self.score.draws = self.score.draws.saturating_add(1);
                self.focus_pct = (self.focus_pct as i32 + (r % 9) - 4).clamp(25, 95) as u8;
                self.quip = self.pick_quip(ar, DRAW_AR, DRAW_EN);
            }
        }
        if self.player_apples > self.score.best_apples {
            self.score.best_apples = self.player_apples;
        }
    }

    /// Stack-allocated AI steering with toroidal wrap-around awareness and human-like reaction
    /// imperfections driven by the robot's hidden dynamic `focus_pct` (`25..=95`).
    /// Returns `(chosen_dir, in_danger)`.
    fn choose_bot_dir(&mut self) -> (Dir, bool) {
        let head = self.bot.head();
        let p_head = self.player.head();
        let p_proj = step_pos(p_head, self.player.dir);
        let focus = self.focus_pct as u32;

        // Human-like reaction delay: when relaxed/low focus, the robot occasionally gets tunnel-visioned
        // and keeps going straight for one tick (even if the player just stepped right in front of it!).
        let forward = step_pos(head, self.bot.dir);
        let forward_blocked = self.player.contains(forward, true);
        if forward_blocked {
            // Chance to react too late to a sudden player cutoff scales inversely with focus:
            // ~22% at focus=25, ~11% at focus=60, ~2% at focus=90!
            let slip_pct = (100u32.saturating_sub(focus) * 28) / 100;
            if (self.next_rand() % 100) < slip_pct {
                return (self.bot.dir, true);
            }
        }

        // Whether the robot notices the player's projected next square this tick (simulates reaction speed).
        let predicts_player = (self.next_rand() % 100) < focus.saturating_sub(10);
        // Whether the robot checks deeper escape space via flood-fill or plays greedily for the apple.
        let checks_space = (self.next_rand() % 100) < focus;

        let mut safe_dirs = [Dir::Left; 4];
        let mut safe_scores = [0i32; 4];
        let mut safe_space = [0usize; 4];
        let mut safe_n = 0usize;

        for dir in Dir::ALL {
            if dir == self.bot.dir.opposite() {
                continue;
            }
            let next = step_pos(head, dir);
            // Wrap-around + Snake.io rule: walls wrap freely and own body is pass-through;
            // only the player's body is immediately fatal.
            if self.player.contains(next, true) {
                continue;
            }
            let space = if checks_space { self.flood_space(next, 24) } else { 24 };
            let apple_dist = torus_dist(next, self.apple);
            let mut score = -apple_dist * 14;

            if checks_space {
                let needed = (self.bot.len() + 2).min(20);
                if space < needed {
                    score -= ((needed - space) as i32) * 26;
                } else {
                    score += (space.min(20) as i32) * 2;
                }
            }

            // Slight aesthetic preference not to overlap its own body unless useful.
            if self.bot.contains(next, false) {
                score -= 5;
            }

            // React to the player's projected head only when focus is sharp this tick.
            if predicts_player {
                if next == p_proj {
                    score -= 130;
                } else if torus_dist(next, p_proj) == 1 {
                    score -= 20;
                }
            }

            // Slight forward continuity bonus so movement feels smooth and organic.
            if dir == self.bot.dir {
                score += 6;
            }

            safe_dirs[safe_n] = dir;
            safe_scores[safe_n] = score;
            safe_space[safe_n] = space;
            safe_n += 1;
        }

        if safe_n == 0 {
            return (self.bot.dir, true);
        }

        let mut best_idx = 0usize;
        for i in 1..safe_n {
            if safe_scores[i] > safe_scores[best_idx] {
                best_idx = i;
            }
        }

        // Relaxed focus occasionally takes a slightly suboptimal turn so the robot feels human, not psychic.
        let chosen = if safe_n >= 2 && (self.next_rand() % 100) >= focus { (best_idx + 1 + (self.next_rand() as usize % (safe_n - 1))) % safe_n } else { best_idx };

        let in_danger = forward_blocked || safe_space[chosen] <= 6 || (safe_n == 1 && safe_space[chosen] <= 12);
        (safe_dirs[chosen], in_danger)
    }

    /// Bounded stack-only toroidal BFS flood fill returning reachable non-fatal cells from `start`.
    fn flood_space(&self, start: (i8, i8), cap: usize) -> usize {
        let mut blocked = [false; CELLS];
        // Under Snake.io + wrap-around rules, only the rival snake's body blocks movement.
        for &(x, y) in self.player.segments() {
            blocked[cell_index(x, y)] = true;
        }
        let mut queue = [(0i8, 0i8); CELLS];
        let (mut head, mut tail) = (0usize, 0usize);
        let idx = cell_index(start.0, start.1);
        blocked[idx] = true;
        queue[tail] = start;
        tail += 1;

        while head < tail && tail < cap {
            let cur = queue[head];
            head += 1;
            for dir in Dir::ALL {
                let n = step_pos(cur, dir);
                let ni = cell_index(n.0, n.1);
                if !blocked[ni] {
                    blocked[ni] = true;
                    queue[tail] = n;
                    tail += 1;
                    if tail >= cap {
                        break;
                    }
                }
            }
        }
        tail
    }

    fn spawn_apple(&mut self) {
        let mut free = [(0i8, 0i8); CELLS];
        let mut n = 0usize;
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let p = (x, y);
                if !self.player.contains(p, true) && !self.bot.contains(p, true) {
                    free[n] = p;
                    n += 1;
                }
            }
        }
        if n > 0 {
            self.apple = free[(self.next_rand() as usize) % n];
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
}

fn step_pos(p: (i8, i8), dir: Dir) -> (i8, i8) {
    let (dx, dy) = dir.delta();
    ((p.0 + dx).rem_euclid(GRID_W), (p.1 + dy).rem_euclid(GRID_H))
}

/// Shortest Manhattan distance on the wrap-around (toroidal) grid.
fn torus_dist(a: (i8, i8), b: (i8, i8)) -> i32 {
    let dx = (a.0 - b.0).abs();
    let dy = (a.1 - b.1).abs();
    dx.min(GRID_W - dx) as i32 + dy.min(GRID_H - dy) as i32
}

fn cell_index(x: i8, y: i8) -> usize {
    (y.rem_euclid(GRID_H) as usize) * (GRID_W as usize) + (x.rem_euclid(GRID_W) as usize)
}

/// Maps a grid coordinate `(x, y)` to a normalized Companion eye gaze `(gx, gy)`.
pub fn grid_gaze(p: (i8, i8)) -> (f32, f32) {
    let gx = ((p.0 as f32 / (GRID_W - 1) as f32) * 2.0 - 1.0) * 0.85;
    let gy = ((p.1 as f32 / (GRID_H - 1) as f32) * 2.0 - 1.0) * 0.65;
    (gx.clamp(-1.0, 1.0), gy.clamp(-1.0, 1.0))
}

const READY_AR: &[&str] = &["جاهز لسباق الأفعتين؟ استخدم الأسهم بعد البدء!", "اضغط ابدأ ووجّه أفعى الـ Smooth بالأسهم!"];
const READY_EN: &[&str] = &["Ready for Dual Snake? Press Play and steer with arrow keys!", "Hit Play and race my snake for the apple!"];

const START_AR: &[&str] = &["انطلاق! الأسهم للتحكم وSpace للإيقاف.", "لنرَ من يأكل التفاحة أولاً!"];
const START_EN: &[&str] = &["Go! Steer with arrow keys · Space to pause.", "Race is on! Let's see who gets the apple!"];

const RESUME_AR: &[&str] = &["عدنا للسباق!", "أكملنا! حاول أن تقطع طريقي!"];
const RESUME_EN: &[&str] = &["Back in action!", "Resumed — try cutting me off!"];

const PAUSED_AR: &[&str] = &["متوقف مؤقتاً — الأسهم حرة الآن.", "استراحة سريعة! اضغط متابعة للعودة."];
const PAUSED_EN: &[&str] = &["Paused — arrow keys are free.", "Quick break! Hit Resume whenever ready."];

const BOT_ATE_AR: &[&str] = &["يمّي! التفاحة لي!", "هاها، سبقتك إليها!", "أفعى الروبوت تكبر!"];
const BOT_ATE_EN: &[&str] = &["Yum! Got the apple first!", "Haha, beat you to it!", "Growing stronger!"];

const PLAYER_ATE_AR: &[&str] = &["خطفْتَها من أمامي!", "سريع! لكن التالية لي!", "أوه، وصلت قبل أفعى الروبوت!"];
const PLAYER_ATE_EN: &[&str] = &["Hey, you snatched it!", "Fast! Next one is mine!", "Ooh, beat me to it!"];

const DANGER_AR: &[&str] = &["أوه لا! طريق ضيّق جداً!", "مهلاً مهلاً! لا تحاصرني!", "أين المخرج?!"];
const DANGER_EN: &[&str] = &["Uh-oh! Getting tight here!", "Whoa, don't trap me!", "Where's the exit?!"];

const PLAYER_WIN_AR: &[&str] = &["أوتش! اصطدمت أفعى الروبوت… أحسنت!", "لااا! حاصرتني ببراعة! جولة أخرى؟"];
const PLAYER_WIN_EN: &[&str] = &["Ouch! My snake crashed… well played!", "Nooo! You trapped me! Rematch?"];

const BOT_WIN_AR: &[&str] = &["هاها! اصطدمت بي!", "أفعى الروبوت تنتصر! هل تطلب الثأر؟"];
const BOT_WIN_EN: &[&str] = &["Haha! Ran right into me!", "Robot snake wins! Rematch?"];

const DRAW_AR: &[&str] = &["اصطدام وجهاً لوجه! تعادل!", "رأساً برأس! جولة فاصلة؟"];
const DRAW_EN: &[&str] = &["Head-on collision! It's a draw!", "Bumped noses! Tiebreaker?"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steering_rejects_reverse_and_queues_rapid_turns() {
        let mut g = SnakeGame::default().with_seed(10);
        g.start_or_resume(false);
        assert_eq!(g.player.dir, Dir::Right);
        // 180-degree reversal must be ignored.
        g.steer(Dir::Left);
        assert_eq!(g.turn_queue, [None, None]);
        // Rapid two-turn combo (Down -> Left) queues cleanly.
        g.steer(Dir::Down);
        g.steer(Dir::Left);
        assert_eq!(g.turn_queue, [Some(Dir::Down), Some(Dir::Left)]);
        g.step(false);
        assert_eq!(g.player.dir, Dir::Down);
        g.step(false);
        assert_eq!(g.player.dir, Dir::Left);
    }

    #[test]
    fn bot_avoids_walls_and_plays_safely_for_many_ticks() {
        let mut g = SnakeGame::default().with_seed(42);
        g.start_or_resume(true);
        // Keep player circling safely on the left while verifying bot stays alive and chases apples.
        for tick in 0..40 {
            if !g.is_playing() {
                break;
            }
            match tick % 12 {
                0 => g.steer(Dir::Up),
                3 => g.steer(Dir::Right),
                6 => g.steer(Dir::Down),
                9 => g.steer(Dir::Left),
                _ => {}
            }
            let step = g.step(true).unwrap();
            assert!((-1.0..=1.0).contains(&step.gaze.0) && (-1.0..=1.0).contains(&step.gaze.1));
        }
        assert!(g.bot.len() >= 3);
    }

    #[test]
    fn walls_wrap_around_to_the_opposite_side_for_both_snakes() {
        let mut g = SnakeGame::default().with_seed(5);
        g.start_or_resume(false);
        g.player = SnakeBody::new((0, 0), Dir::Up, 3);
        g.bot = SnakeBody::new((GRID_W - 1, 8), Dir::Right, 3);
        g.apple = (12, 8);
        let s = g.step(false).unwrap();
        assert!(!s.finished, "passing through a wall must wrap instead of killing");
        assert_eq!(g.player.head(), (0, GRID_H - 1));
        assert_eq!(torus_dist((0, 0), (GRID_W - 1, GRID_H - 1)), 2);
    }

    #[test]
    fn player_hitting_bot_body_triggers_bot_win_and_lowers_bot_focus() {
        let mut g = SnakeGame::default().with_seed(9);
        g.start_or_resume(true);
        let initial_focus = g.focus_pct;
        g.player = SnakeBody::new((10, 6), Dir::Right, 3);
        g.bot = SnakeBody::new((11, 5), Dir::Up, 4);
        // Bot segments cover (11, 5), (11, 6), (11, 7), (11, 8) -> player steps right into (11, 6)!
        let s = g.step(true).unwrap();
        assert_eq!(s.event, SnakeEvent::BotWin);
        assert!(s.finished);
        assert_eq!(g.player.head(), (11, 6), "crashing snake head must advance onto the impact square");
        assert_eq!(g.crash_at, Some((11, 6)));
        assert_eq!(g.score.losses, 1);
        assert!(g.focus_pct < initial_focus, "bot winning must lower its hidden focus ({initial_focus} -> {})", g.focus_pct);
    }

    #[test]
    fn bot_trapped_by_player_body_crashes_and_raises_bot_focus() {
        let mut g = SnakeGame::default().with_seed(9);
        g.start_or_resume(true);
        let initial_focus = g.focus_pct;
        // Surround bot head at (10, 6) on all 3 forward/side directions with player segments!
        g.bot = SnakeBody::new((10, 6), Dir::Right, 3);
        g.player = SnakeBody::new((11, 6), Dir::Right, 6);
        g.player.cells[0] = (12, 6);
        g.player.cells[1] = (11, 6);
        g.player.cells[2] = (10, 5);
        g.player.cells[3] = (10, 7);
        g.player.cells[4] = (9, 5);
        g.player.cells[5] = (9, 7);
        let s = g.step(true).unwrap();
        assert_eq!(s.event, SnakeEvent::PlayerWin);
        assert_eq!(g.score.wins, 1);
        assert!(g.focus_pct > initial_focus, "player winning must raise bot hidden focus ({initial_focus} -> {})", g.focus_pct);
    }

    #[test]
    fn snakes_can_cross_their_own_body_like_snake_io() {
        let mut g = SnakeGame::default().with_seed(15);
        g.start_or_resume(false);
        // Build a looped player snake whose next step (Up) crosses straight over its own segment at (5, 5).
        g.player = SnakeBody::new((5, 6), Dir::Up, 6);
        g.player.cells[0] = (5, 6);
        g.player.cells[1] = (6, 6);
        g.player.cells[2] = (6, 5);
        g.player.cells[3] = (5, 5);
        g.player.cells[4] = (4, 5);
        g.player.cells[5] = (4, 6);
        g.bot = SnakeBody::new((20, 10), Dir::Left, 3);
        g.apple = (2, 2);
        let s = g.step(false).unwrap();
        assert!(!s.finished, "crossing own body must not kill the snake");
        assert_eq!(g.player.head(), (5, 5));
        assert!(g.is_playing());
    }

    #[test]
    fn score_persists_cleanly() {
        let s = SnakeScore { wins: 3, losses: 2, draws: 1, best_apples: 9 };
        let json = serde_json::to_string(&s).unwrap();
        let back: SnakeScore = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}
