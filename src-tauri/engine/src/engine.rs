//! The `dmx-render` thread and the handle the rest of the app uses.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::offstage::Aside;
use crate::output::{self, Connection, Outbox, OutputSelection, Mirror, MirrorStatus, NetworkSelection, OutputConfig};
use crate::rig::{CheckStep, FixtureView, Live, Prepared, Rig, Saved, StageNow};
use crate::show::{Action, Show, Values};
use crate::{FRAME_RATE, UNIVERSE_SIZE, color};

/// The screen needs no more than this many frames between updates (20 a second).
const VIEW_EVERY: u32 = 2;
/// Far more than people and panels send; only a runaway sender reaches it.
const COMMANDS_PER_FRAME: usize = 200;
const COMMAND_CAPACITY: usize = 4096;
pub(crate) const BUSY: &str = "HouseLights is busy; try again";

// Blackout is a function on a bool: identity, toggle, off, or on. Compose it
// atomically so even a flood of toggles uses constant space and preserves parity.
const BLACKOUT_MASK: u8 = 3;
const TOGGLE: u8 = 1;
const OFF: u8 = 2;
const ON: u8 = 3;
const PANIC: u8 = 4;
const PENDING: u8 = 8;

#[derive(Default)]
struct Emergencies(AtomicU8);

impl Emergencies {
    fn submit(&self, action: &Action) -> bool {
        match action {
            Action::Panic => {
                // Panic resets blackout and supersedes earlier emergency actions.
                self.0.store(PENDING | PANIC, Ordering::Relaxed);
            }
            Action::Blackout { on } => {
                let _ = self.0.try_update(Ordering::Relaxed, Ordering::Relaxed, |state| {
                    let blackout = match on {
                        Some(false) => OFF,
                        Some(true) => ON,
                        None => (state & BLACKOUT_MASK) ^ 1,
                    };
                    Some((state & !BLACKOUT_MASK) | PENDING | blackout)
                });
            }
            _ => return false,
        }
        true
    }

    fn pending(&self) -> bool {
        self.0.load(Ordering::Relaxed) & PENDING != 0
    }

    fn apply(&self, rig: &mut Rig, now: Instant) -> bool {
        let state = self.0.swap(0, Ordering::Relaxed);
        if state & PENDING == 0 {
            return false;
        }
        if state & PANIC != 0 {
            rig.perform(&Action::Panic, now);
        }
        let on = match state & BLACKOUT_MASK {
            TOGGLE => None,
            OFF => Some(false),
            ON => Some(true),
            _ => return true,
        };
        rig.perform(&Action::Blackout { on }, now);
        true
    }
}

/// A queued command, with how many Panics had been sent when it was queued.
type Queued = (u64, Command);

struct CommandQueue {
    sender: SyncSender<Queued>,
    emergencies: Emergencies,
    /// Panics sent so far. A look change queued before the latest Panic is skipped, so a backlog cannot
    /// bring the lights back after it.
    panics: AtomicU64,
    dropped: AtomicU64,
    /// A command taken from the queue that has to wait for the next frame. Only the render thread uses it.
    held: Mutex<Option<Queued>>,
}

impl CommandQueue {
    fn new() -> (Arc<Self>, Receiver<Queued>) {
        let (sender, inbox) = sync_channel(COMMAND_CAPACITY);
        (Arc::new(Self {
            sender,
            emergencies: Emergencies::default(),
            panics: AtomicU64::new(0),
            held: Mutex::new(None),
            dropped: AtomicU64::new(0),
        }), inbox)
    }

    fn send(&self, command: Command) -> bool {
        // Panic and Blackout go to their mailbox, done on the next frame, from a remote too.
        if let Command::Perform(action) | Command::PerformBy(action, _, _) = &command {
            if matches!(action, Action::Panic) {
                self.panics.fetch_add(1, Ordering::Relaxed);
            }
            if self.emergencies.submit(action) {
                if let Command::PerformBy(_, _, done) = &command {
                    let _ = done.try_send(true);
                }
                return true;
            }
        }
        match self.sender.try_send((self.panics.load(Ordering::Relaxed), command)) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }
}

const PANIC_ON: &str = "Panic is on, so nothing was started";

/// Why nothing may start by itself now, if so.
pub(crate) fn held_back(panic: bool, by_hand: bool) -> Option<&'static str> {
    if panic { Some(PANIC_ON) } else { by_hand.then_some("Only by hand is on, so nothing was started") }
}

fn changes_look(command: &Command) -> bool {
    matches!(command, Command::Perform(_) | Command::PerformBy(..) | Command::ByItself(..) | Command::Unpressed(_) | Command::SetValues(..) | Command::SetColor(..) | Command::Test(..) | Command::Check(_) | Command::Put(_))
}

fn drain_commands(rig: &mut Rig, inbox: &Receiver<Queued>, queue: &CommandQueue, now: Instant) {
    let mut held = lock(&queue.held);
    if queue.emergencies.pending() {
        // First bring in show changes made before the latest Panic, so it acts on the newest patch and a show edit
        // waiting in the queue cannot undo it a frame later. Look changes from before it are dropped; anything sent
        // after it waits for the next frame, so the emergency gets its own frame first.
        let cutoff = queue.panics.load(Ordering::Relaxed);
        for _ in 0..COMMANDS_PER_FRAME {
            let Some((panics, command)) = held.take().or_else(|| inbox.try_recv().ok()) else { break };
            if panics >= cutoff {
                *held = Some((panics, command));
                break;
            }
            if !changes_look(&command) {
                run(rig, command, now);
            }
        }
        queue.emergencies.apply(rig, now);
        return;
    }
    for _ in 0..COMMANDS_PER_FRAME {
        let Some((panics, command)) = held.take().or_else(|| inbox.try_recv().ok()) else { break };
        if changes_look(&command) && panics < queue.panics.load(Ordering::Relaxed) {
            continue;
        }
        run(rig, command, now);
    }
    drop(held);
    // Also catch emergencies submitted while ordinary work was being processed.
    queue.emergencies.apply(rig, now);
}

pub(crate) enum Command {
    Show(Arc<Show>),
    Replace(Arc<Show>),
    Perform(Action),
    /// A remote's press, done only if the engine reaches it before this time: after it, the remote has said it failed.
    /// Whether it was done is sent back, so the remote is only told "done" when it was.
    PerformBy(Action, Instant, SyncSender<bool>),
    /// What nobody pressed (a set time, a rule for ProPresenter): not while Panic or "Only by hand" is on, or was when it
    /// fell due. Answers why not.
    ByItself(Action, Instant, SyncSender<Result<(), &'static str>>),
    /// The same for what comes in numbers and waits for no answer: MIDI from a program, the tempo heard. Panic does not stop it.
    Unpressed(Action),
    /// Only what somebody presses changes the lights, until this is off again. Says when it counts.
    ByHand(bool, SyncSender<()>),
    SetValues(String, Values),
    SetColor(Vec<String>, color::Rgb),
    Test(usize, Option<u8>),
    ClearTests,
    Check(CheckStep),
    /// A look that was prepared off stage.
    Put(Prepared),
    Save(Sender<(Arc<Show>, Saved)>),
    /// The same with the effects that run, to prepare a look from.
    Now(Sender<StageNow>),
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub selection: OutputSelection,
    pub mirror: Option<MirrorStatus>,
    pub connection: Connection,
    /// See [`Engine::lights_lost`].
    pub lost: bool,
    pub frames_sent: u64,
    pub rate: f32,
    pub worst_gap_ms: f32,
    /// Bugs the render thread survived. Should always be 0.
    pub faults: u64,
    /// Ordinary commands rejected because the queue was full.
    pub dropped_commands: u64,
}

impl Status {
    /// Without what is different at every look while all is well: to tell whether something happened.
    pub fn without_counters(mut self) -> Self {
        // Whether anything was sent at all, and lately, does count.
        let plain = |sent: &mut u64, rate: &mut f32, gap: &mut f32| {
            *sent = (*sent).min(1);
            *rate = if *rate > 0.0 { 1.0 } else { 0.0 };
            *gap = 0.0;
        };
        plain(&mut self.frames_sent, &mut self.rate, &mut self.worst_gap_ms);
        if let Some(mirror) = &mut self.mirror {
            plain(&mut mirror.frames_sent, &mut mirror.rate, &mut mirror.worst_gap_ms);
        }
        self
    }
}

struct Shared {
    live: Mutex<Arc<Live>>,
    show: Mutex<Arc<Show>>,
    faults: AtomicU64,
}

/// Running engine. Dropping it stops both threads; the interface then holds its last look.
pub struct Engine {
    commands: Arc<CommandQueue>,
    outbox: Arc<Outbox>,
    mirror: Arc<Mirror>,
    shared: Arc<Shared>,
    /// The look being prepared off stage, which Stage's controls then change instead of the lights.
    pub(crate) aside: Mutex<Aside>,
    /// Practice: what the window works on meanwhile (see `practice.rs`). Lock it after `aside` and the show.
    pub(crate) practice: Mutex<Option<Arc<Engine>>>,
    /// When Panic last ended it.
    pub(crate) practice_over: Mutex<Option<Instant>>,
    /// This is such a copy: it has no output, and nothing of it goes into the service log.
    pub(crate) copy: bool,
    threads: Vec<JoinHandle<()>>,
}

impl Engine {
    /// Starts sending. With `saved`, the lights come back exactly as they were.
    pub fn start(selection: OutputSelection, show: Arc<Show>, saved: Option<Saved>) -> std::io::Result<Self> {
        Self::start_with_outputs(OutputConfig { primary: selection, mirror: None }, show, saved)
    }

    pub fn start_with_outputs(config: OutputConfig, show: Arc<Show>, saved: Option<Saved>) -> std::io::Result<Self> {
        let (commands, inbox) = CommandQueue::new();
        let outbox = Outbox::new(config.primary);
        let mirror = Arc::new(Mirror::new());
        // The second output is extra: if it cannot start, the lights go out on the first one all the same.
        if let Err(e) = mirror.select(config.mirror) {
            eprintln!("dmx-mirror: could not start: {e}");
        }
        let now = Instant::now();
        let mut rig = Rig::new(show.clone(), now);
        if let Some(saved) = saved {
            rig.restore(&saved, now);
        }
        let shared = Arc::new(Shared {
            live: Mutex::new(Arc::new(rig.view_all(rig.render_all(now).as_ref(), now))),
            show: Mutex::new(show),
            faults: AtomicU64::new(0),
        });

        let render = thread::Builder::new().name("dmx-render".into()).spawn({
            let (outbox, shared) = (outbox.clone(), shared.clone());
            let mirror = mirror.clone();
            let commands = commands.clone();
            move || render_loop(rig, &inbox, &commands, &outbox, &mirror.outbox, &shared, false)
        })?;
        let output = thread::Builder::new().name("dmx-output".into()).spawn({
            let outbox = outbox.clone();
            move || {
                raise_priority();
                output::run(&outbox)
            }
        });
        let output = match output {
            Ok(output) => output,
            Err(error) => {
                outbox.shut_down();
                let _ = render.join();
                return Err(error);
            }
        };
        Ok(Self { commands, outbox, mirror, shared, aside: Mutex::default(), practice: Mutex::default(), practice_over: Mutex::default(), copy: false, threads: vec![render, output] })
    }

    /// One without any output: nothing reads the frames it makes.
    pub(crate) fn without_output(show: Arc<Show>, saved: &Saved) -> std::io::Result<Self> {
        let (commands, inbox) = CommandQueue::new();
        let (outbox, mirror) = (Outbox::new(OutputSelection::Auto), Arc::new(Mirror::new()));
        let now = Instant::now();
        let mut rig = Rig::new(show.clone(), now);
        rig.restore(saved, now);
        rig.quiet = true;
        let shared = Arc::new(Shared {
            live: Mutex::new(Arc::new(rig.view_all(rig.render_all(now).as_ref(), now))),
            show: Mutex::new(show),
            faults: AtomicU64::new(0),
        });
        let render = thread::Builder::new().name("practice".into()).spawn({
            let (commands, outbox, mirror, shared) = (commands.clone(), outbox.clone(), mirror.clone(), shared.clone());
            move || render_loop(rig, &inbox, &commands, &outbox, &mirror.outbox, &shared, true)
        })?;
        Ok(Self { commands, outbox, mirror, shared, aside: Mutex::default(), practice: Mutex::default(), practice_over: Mutex::default(), copy: true, threads: vec![render] })
    }

    /// While this is held, nobody changes the show.
    pub(crate) fn hold_show(&self) -> MutexGuard<'_, Arc<Show>> {
        lock(&self.shared.show)
    }

    pub fn show(&self) -> Arc<Show> {
        lock(&self.shared.show).clone()
    }

    /// Replaces the show. The caller has already checked it with [`Show::tidy`].
    pub fn set_show(&self, show: Arc<Show>) -> Result<(), String> {
        // Always `aside` before the show: who waits for one must not hold up those who read the other.
        let mut aside = lock(&self.aside);
        let mut current = lock(&self.shared.show);
        self.send(Command::Show(show.clone())).then_some(()).ok_or(BUSY)?;
        if let Some(prepared) = &mut aside.prepared {
            prepared.rig.set_show(show.clone(), Instant::now());
        }
        self.tell_practice(|copy| copy.set_show(show.clone()));
        *current = show;
        Ok(())
    }

    /// Puts another show (new, opened or imported) in place of this one. The output holds its look until
    /// something is done. The caller has already checked the show with [`Show::tidy`].
    pub fn replace_show(&self, show: Arc<Show>) -> Result<(), String> {
        let mut aside = lock(&self.aside);
        let mut current = lock(&self.shared.show);
        self.send(Command::Replace(show.clone())).then_some(()).ok_or(BUSY)?;
        // Always, so that a fader moved on the old show's lights changes nothing in this one (review 59).
        aside.is(None);
        self.tell_practice(|copy| copy.replace_show(show.clone()));
        if !self.copy { crate::journal::note(format!("Show: {} ({} lights, {} scenes, {} cues)", show.name, show.fixtures.len(), show.scenes.len(), show.cues.len())); }
        *current = show;
        Ok(())
    }

    pub fn perform(&self, action: Action) -> Result<(), String> {
        self.send(Command::Perform(action)).then_some(()).ok_or(BUSY.into())
    }

    /// Holds everything that changes the lights by itself, or lets it go on. What was missed meanwhile is not made up for.
    /// Back once it counts, and once [`live`](Self::live) says so: a frame or two.
    pub fn only_by_hand(&self, on: bool) -> Result<(), String> {
        let (done, answer) = sync_channel(1);
        if !self.send(Command::ByHand(on, done)) || answer.recv_timeout(Duration::from_secs(1)).is_err() {
            return Err(BUSY.into());
        }
        for _ in 0..20 {
            if self.live().by_hand == on { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// For what a program sends or the microphone hears: left out while "Only by hand" is on.
    pub fn perform_unpressed(&self, action: Action) -> Result<(), String> {
        self.send(Command::Unpressed(action)).then_some(()).ok_or(BUSY.into())
    }

    /// For what nobody presses: a set time, a rule for ProPresenter. Not done while Panic or "Only by hand" is on, and then
    /// it says so (`words`: the action, for that message). `due`: when it should have started. Waits for the answer at most a second.
    pub fn perform_by_itself(&self, action: Action, due: Instant, words: &str) -> Result<(), String> {
        let (done, answer) = sync_channel(1);
        if !self.send(Command::ByItself(action, due, done)) {
            return Err(BUSY.into());
        }
        match answer.recv_timeout(Duration::from_secs(1)) {
            Ok(did) => did.map_err(|why| format!("{why} ({words})")),
            // Dropped, since Panic was pressed after it.
            Err(RecvTimeoutError::Disconnected) => Err(format!("{PANIC_ON} ({words})")),
            Err(RecvTimeoutError::Timeout) => Err(BUSY.into()),
        }
    }

    /// As [`perform`](Self::perform), but dropped if the engine only gets to it after `deadline`: a phone or panel
    /// that has given up on the press must not see the lights change later.
    /// Waits (at most until a little after `deadline`) for the engine to say it was done, so a remote is never told
    /// "done" for a press that was dropped.
    pub fn perform_by(&self, action: Action, deadline: Instant) -> Result<(), String> {
        let (done, answer) = sync_channel(1);
        if !self.send(Command::PerformBy(action, deadline, done)) {
            return Err(BUSY.into());
        }
        let wait = deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(60);
        match answer.recv_timeout(wait) {
            Ok(true) => Ok(()),
            Ok(false) | Err(RecvTimeoutError::Disconnected) | Err(RecvTimeoutError::Timeout) => Err(BUSY.into()),
        }
    }

    /// Sets channels of one fixture by name, on stage or off it: `number` is what the person was looking at (see
    /// [`Aside`]). When that is over, the change is dropped.
    pub fn set_values(&self, fixture: String, values: Values, number: u64) -> Result<(), String> {
        let mut aside = lock(&self.aside);
        if aside.number != number {
            return Ok(());
        }
        if let Some(prepared) = &mut aside.prepared {
            prepared.rig.set_values(&fixture, &values, Instant::now());
            return Ok(());
        }
        self.send(Command::SetValues(fixture, values)).then_some(()).ok_or(BUSY.into())
    }

    /// Sets a `#rrggbb` colour, translated to whatever LEDs each fixture has.
    pub fn set_color(&self, fixtures: Vec<String>, color: &str, number: u64) -> Result<(), String> {
        let rgb = color::parse(color).ok_or_else(|| format!("{color} is not a colour"))?;
        let mut aside = lock(&self.aside);
        if aside.number != number {
            return Ok(());
        }
        if let Some(prepared) = &mut aside.prepared {
            fixtures.iter().for_each(|f| prepared.rig.set_fixture_color(f, rgb, Instant::now()));
            return Ok(());
        }
        self.send(Command::SetColor(fixtures, rgb)).then_some(()).ok_or(BUSY.into())
    }

    /// Holds one raw channel (1 to 512) at a level whatever the show does, or lets it go again.
    pub fn test_channel(&self, channel: u16, level: Option<u8>) -> Result<(), String> {
        self.test_channel_universe(1, channel, level)
    }

    pub fn test_channel_universe(&self, universe: u8, channel: u16, level: Option<u8>) -> Result<(), String> {
        if !(1..=crate::MAX_UNIVERSES as u8).contains(&universe) { return Err("Universe must be 1 to 4".into()); }
        let index = usize::from(channel).wrapping_sub(1);
        if index >= UNIVERSE_SIZE {
            return Err(format!("Channel must be 1 to {UNIVERSE_SIZE}, not {channel}"));
        }
        self.send(Command::Test((universe as usize - 1) * UNIVERSE_SIZE + index, level)).then_some(()).ok_or(BUSY.into())
    }

    pub fn clear_tests(&self) -> Result<(), String> {
        self.send(Command::ClearTests).then_some(()).ok_or(BUSY.into())
    }

    /// Check the lights: one after another, over the look.
    pub fn check(&self, step: CheckStep) -> Result<(), String> {
        self.send(Command::Check(step)).then_some(()).ok_or(BUSY.into())
    }

    pub fn select_output(&self, selection: OutputSelection) {
        self.outbox.select(selection);
    }

    pub fn select_mirror(&self, selection: Option<NetworkSelection>) -> std::io::Result<()> {
        self.mirror.select(selection)
    }

    /// Black Out and Quit while the example is open, whose Blackout reaches nothing.
    pub fn go_dark(&self) {
        if self.show().is_example() {
            self.outbox.go_dark();
            self.mirror.outbox.go_dark();
        }
    }

    pub fn output_config(&self) -> OutputConfig {
        OutputConfig { primary: self.outbox.selection(), mirror: self.mirror.status().map(|s| s.selection) }
    }

    pub fn live(&self) -> Arc<Live> {
        lock(&self.shared.live).clone()
    }

    /// The current look and master settings, including every change made before this call.
    pub fn saved(&self) -> Result<Saved, String> {
        self.recovery_snapshot().map(|(_, saved)| saved)
    }

    /// Show and recovery state from the same render-thread command.
    pub fn recovery_snapshot(&self) -> Result<(Arc<Show>, Saved), String> {
        let (reply, answer) = channel();
        if !self.send(Command::Save(reply)) {
            return Err("The lighting engine command queue is full or stopped".into());
        }
        answer.recv_timeout(Duration::from_secs(1)).map_err(|_| "The lighting engine did not answer".into())
    }

    /// What a look is prepared from.
    pub(crate) fn stage_now(&self) -> Result<StageNow, String> {
        let (reply, answer) = channel();
        self.send(Command::Now(reply)).then_some(()).ok_or(BUSY)?;
        answer.recv_timeout(Duration::from_secs(1)).map_err(|_| "The lighting engine did not answer".into())
    }

    /// What a press would leave on stage (see [`Rig::preview`]). Worked out on the caller's thread: the lights only wait for
    /// the copy of their look that a save takes too.
    pub fn preview(&self, action: &Action) -> Result<BTreeMap<String, FixtureView>, String> {
        let (show, saved) = self.recovery_snapshot()?;
        Ok(Rig::preview(show, &saved, action))
    }

    #[cfg(test)]
    pub(crate) fn pretend_lost(&self) {
        self.outbox.pretend_lost();
    }

    /// The DMX interface was connected and is gone, for longer than a hiccup: the lights keep their last look and nothing
    /// that is pressed reaches them. Said on phones, panels and in the menu bar too, since the window is often behind
    /// ProPresenter.
    pub fn lights_lost(&self) -> bool {
        self.outbox.lost_for().is_some_and(|time| time >= Duration::from_secs(1))
    }

    pub fn status(&self) -> Status {
        let stats = self.outbox.stats();
        Status {
            selection: self.outbox.selection(),
            mirror: self.mirror.status(),
            connection: stats.connection,
            lost: self.lights_lost(),
            frames_sent: stats.frames_sent,
            rate: stats.rate,
            worst_gap_ms: stats.worst_gap_ms,
            faults: self.shared.faults.load(Ordering::Relaxed),
            dropped_commands: self.commands.dropped.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn send(&self, command: Command) -> bool {
        self.commands.send(command)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.outbox.shut_down();
        let _ = self.mirror.select(None);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

/// A panic elsewhere must not stop the lights, and the data behind these locks is replaced whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn run(rig: &mut Rig, command: Command, now: Instant) {
    match command {
        Command::Show(show) => rig.set_show(show, now),
        Command::Replace(show) => rig.replace_show(show, now),
        Command::Perform(action) => rig.perform_pressed(&action, now),
        Command::PerformBy(action, deadline, done) if now <= deadline => {
            rig.perform_pressed(&action, now);
            let _ = done.try_send(true);
        }
        // Looked at here and not by who sent it: a Panic pressed in the same moment comes first.
        Command::ByItself(action, due, done) => {
            let held = held_back(rig.panic_on(), rig.by_hand() || rig.was_by_hand(due));
            if held.is_none() {
                rig.perform_pressed(&action, now);
            }
            let _ = done.try_send(held.map_or(Ok(()), Err));
        }
        Command::Unpressed(action) => {
            if !rig.by_hand() {
                rig.perform_pressed(&action, now);
            }
        }
        Command::ByHand(on, done) => {
            rig.set_by_hand(on, now);
            let _ = done.try_send(());
        }
        Command::PerformBy(action, _, done) => {
            eprintln!("Too late, not done: {action:?}");
            let _ = done.try_send(false);
        }
        Command::SetValues(fixture, values) => rig.set_values(&fixture, &values, now),
        Command::SetColor(fixtures, rgb) => fixtures.iter().for_each(|f| rig.set_fixture_color(f, rgb, now)),
        Command::Test(index, level) => rig.set_test(index, level),
        Command::ClearTests => rig.clear_tests(),
        Command::Check(step) => rig.check(&step, now),
        Command::Put(prepared) => rig.put(prepared, now),
        Command::Now(reply) => {
            let _ = reply.send(rig.stage_now());
        }
        Command::Save(reply) => {
            let _ = reply.send((rig.show.clone(), rig.saved()));
        }
    }
}

fn render_loop(mut rig: Rig, inbox: &Receiver<Queued>, queue: &CommandQueue, outbox: &Outbox, mirror: &Outbox, shared: &Shared, copy: bool) {
    if !copy { raise_priority(); }
    let period = Duration::from_secs(1) / FRAME_RATE;
    let mut next = Instant::now();
    let mut ticks = 0u32;
    while !outbox.is_shut_down() {
        let tick = catch_unwind(AssertUnwindSafe(|| {
            let now = Instant::now();
            drain_commands(&mut rig, inbox, queue, now);
            rig.advance(now);
            let started = rig.take_started();
            if !copy && !rig.made_up { started.into_iter().for_each(crate::journal::started); }
            let frame = rig.render_all(now);
            if let Some(frame) = frame.as_ref().filter(|_| !rig.made_up) {
                outbox.publish_all(frame);
                mirror.publish_all(frame);
            }
            ticks = ticks.wrapping_add(1);
            if ticks.is_multiple_of(VIEW_EVERY) {
                let view = Arc::new(rig.view_all(frame.as_ref(), now));
                *lock(&shared.live) = view;
            }
        }));
        // After a bug, hold the last look: the output thread keeps repeating the previous frame.
        if tick.is_err() {
            shared.faults.fetch_add(1, Ordering::Relaxed);
        }

        // Aim at fixed points in time, so small delays do not add up to a slower rate.
        next += period;
        let now = Instant::now();
        match next.checked_duration_since(now) {
            Some(wait) => thread::sleep(wait),
            // Far behind, for example after the Mac slept. Do not race to catch up.
            None if now - next > period * 4 => next = now,
            None => {}
        }
    }
}

/// Asks macOS to schedule this thread like user-facing work, ahead of background jobs.
fn raise_priority() {
    #[cfg(target_os = "macos")]
    // SAFETY: only changes the calling thread's own scheduling class.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(rig: &Rig) -> serde_json::Value {
        serde_json::to_value(rig.saved()).unwrap()
    }

    fn ordinary() -> Command {
        Command::Perform(Action::SetMaster { level: Some(0.25), fade: 0.0 })
    }

    #[test]
    fn the_example_never_reaches_the_outputs() {
        let fire = |engine: &Engine, at: usize| {
            let scene = engine.show().scenes[at].id.clone();
            engine.perform_by(Action::FireScene { scene, fade: Some(0.0) }, Instant::now() + Duration::from_secs(2)).unwrap();
        };
        let settle = || thread::sleep(Duration::from_millis(150));
        let example = Show::parse(crate::example::EXAMPLE).unwrap();
        // A real church, with the very same lights at the very same addresses: only the mark tells them apart.
        let own = Show { example: false, ..example.clone() };
        let mut moved = example.clone();
        moved.fixtures.iter_mut().for_each(|f| f.universe = 2);
        let mut joined = example.clone();
        joined.fixtures.extend((0..40).map(|at| crate::show::Fixture { id: format!("own-{at}"), universe: 2, address: at + 1, ..example.fixtures[0].clone() }));
        assert!(!joined.is_example() && !moved.is_example() && !Show::parse(&own.to_json()).unwrap().is_example() && Show::parse(&example.to_json()).unwrap().is_example());
        assert!(example.is_example() && !own.is_example() && !Show::default().is_example());
        let (example, own) = (Arc::new(example), Arc::new(own));
        let port = OutputSelection::Port { path: "/dev/not-there".into() };
        let engine = Engine::start(port.clone(), own.clone(), None).unwrap();
        fire(&engine, 5);
        settle();
        let look = engine.outbox.published().unwrap();
        assert!(look.levels[0].iter().any(|&level| level > 0));
        engine.replace_show(example.clone()).unwrap();
        for at in [1, 8] {
            fire(&engine, at);
            settle();
            assert!(engine.live().live && engine.outbox.published() == Some(look), "scenes run in the window only");
        }
        engine.perform(Action::Blackout { on: Some(true) }).unwrap();
        engine.perform(Action::Panic).unwrap();
        engine.perform(Action::SetMaster { level: Some(0.2), fade: 0.0 }).unwrap();
        settle();
        assert_eq!(engine.outbox.published(), Some(look));
        // Out of it by an edit or another show: the stage still waits for a press, at the Master it had.
        engine.set_show(own.clone()).unwrap();
        settle();
        assert!(!engine.live().live && engine.live().master == 1.0 && !engine.live().blackout);
        assert_eq!(engine.outbox.published(), Some(look));
        fire(&engine, 5);
        settle();
        assert_eq!(engine.outbox.published(), Some(look), "the same scene as before");
        // Black Out and Quit does reach the stage, as menus.rs does it: Blackout, then go_dark.
        let black = |engine: &Engine| engine.perform_by(Action::Blackout { on: Some(true) }, Instant::now() + Duration::from_secs(2)).unwrap();
        black(&engine);
        settle();
        let blacked_out = engine.outbox.published().unwrap();
        engine.perform(Action::Blackout { on: Some(false) }).unwrap();
        settle();
        // In the very moment the example opens, Blackout comes before it and blacks out the church's own show.
        engine.replace_show(example.clone()).unwrap();
        black(&engine);
        engine.go_dark();
        settle();
        let last = engine.outbox.published().unwrap();
        assert!(last == blacked_out || last.levels.iter().flatten().all(|&level| level == 0));
        // At any later time everything goes to zero.
        black(&engine);
        engine.go_dark();
        settle();
        assert!(engine.outbox.published().unwrap().levels.iter().flatten().all(|&level| level == 0));
        // Open when HouseLights starts: nothing at all is sent.
        let engine = Engine::start(port, example, None).unwrap();
        fire(&engine, 5);
        settle();
        assert_eq!(engine.outbox.published(), None);
    }

    /// Before a release: a show that is somebody's goes out. `HOUSELIGHTS_LOOK_SHOW=<path>`; it is only read.
    #[test]
    #[ignore]
    fn this_show_goes_out() {
        let show = Show::parse(&std::fs::read_to_string(std::env::var("HOUSELIGHTS_LOOK_SHOW").unwrap()).unwrap()).unwrap();
        assert!(!show.is_example());
        let engine = Engine::start(OutputSelection::Port { path: "/dev/not-there".into() }, Arc::new(show), None).unwrap();
        for scene in &engine.show().scenes {
            engine.perform_by(Action::FireScene { scene: scene.id.clone(), fade: Some(0.0) }, Instant::now() + Duration::from_secs(2)).unwrap();
            thread::sleep(Duration::from_millis(100));
            assert!(engine.outbox.published().is_some_and(|f| f.levels.iter().flatten().any(|&l| l > 0)), "{}", scene.name);
        }
    }

    #[test]
    fn full_queue_drops_without_waiting_for_a_receiver() {
        let (queue, inbox) = CommandQueue::new();
        for _ in 0..COMMAND_CAPACITY {
            assert!(queue.send(ordinary()));
        }
        // No consumer exists to free a slot: a blocking send would hang this test.
        for _ in 0..1000 {
            assert!(!queue.send(ordinary()));
        }
        assert_eq!(queue.dropped.load(Ordering::Relaxed), 1000);
        assert_eq!(inbox.try_iter().count(), COMMAND_CAPACITY);
    }

    #[test]
    fn rejected_test_release_can_be_retried_after_drain() {
        let now = Instant::now();
        let show = Arc::new(Show::default());
        let mut rig = Rig::new(show.clone(), now);
        rig.set_test(0, Some(255));
        let (queue, inbox) = CommandQueue::new();
        let engine = Engine {
            commands: queue.clone(),
            outbox: Outbox::new(OutputSelection::Auto),
            mirror: Arc::new(Mirror::new()),
            shared: Arc::new(Shared {
                live: Mutex::new(Arc::new(rig.view_all(rig.render_all(now).as_ref(), now))),
                show: Mutex::new(show),
                faults: AtomicU64::new(0),
            }),
            aside: Mutex::default(),
            practice: Mutex::default(),
            practice_over: Mutex::default(),
            copy: false,
            threads: vec![],
        };
        for _ in 0..COMMAND_CAPACITY { assert!(queue.send(ordinary())); }
        assert_eq!(engine.test_channel(1, None).unwrap_err(), BUSY);
        assert_eq!(rig.render(now).unwrap()[0], 255);
        drain_commands(&mut rig, &inbox, &queue, now);
        engine.test_channel(1, None).unwrap();
        for _ in 0..=COMMAND_CAPACITY / COMMANDS_PER_FRAME {
            drain_commands(&mut rig, &inbox, &queue, now);
        }
        assert_eq!(rig.render(now).unwrap()[0], 0);
        assert_eq!(engine.status().dropped_commands, 1);
    }

    #[test]
    fn emergencies_take_effect_in_the_first_flooded_frame() {
        for action in [Action::Panic, Action::Blackout { on: Some(true) }, Action::Blackout { on: None }] {
            let now = Instant::now();
            let show = Arc::new(Show::default());
            let mut rig = Rig::new(show.clone(), now);
            let mut expected = Rig::new(show, now);
            for target in [&mut rig, &mut expected] {
                target.perform(&Action::SetMaster { level: Some(0.4), fade: 0.0 }, now);
                target.set_test(0, Some(200));
            }
            let (queue, inbox) = CommandQueue::new();
            for _ in 0..COMMAND_CAPACITY {
                assert!(queue.send(ordinary()));
            }
            assert!(queue.send(Command::Perform(action.clone())));
            drain_commands(&mut rig, &inbox, &queue, now);
            expected.perform(&action, now);
            rig.advance(now);
            expected.advance(now);
            assert_eq!(snapshot(&rig), snapshot(&expected));
            assert_eq!(rig.render(now), expected.render(now));
            // Panic clears out up to a frame's worth of look changes sent before it; Blackout leaves the queue be.
            let left = inbox.try_iter().count() + usize::from(lock(&queue.held).is_some());
            let cleared = if matches!(action, Action::Panic) { COMMANDS_PER_FRAME } else { 0 };
            assert_eq!(left, COMMAND_CAPACITY - cleared);
            assert_eq!(queue.dropped.load(Ordering::Relaxed), 0);
        }
    }

    #[test]
    fn emergency_composition_matches_ordered_actions() {
        let actions = [Action::Panic, Action::Blackout { on: None },
            Action::Blackout { on: Some(false) }, Action::Blackout { on: Some(true) }];
        // All sequences of five emergency actions, from either initial blackout state.
        for initial in [false, true] {
            for mut sequence in 0..4usize.pow(5) {
                let now = Instant::now();
                let show = Arc::new(Show::default());
                let mut rig = Rig::new(show.clone(), now);
                let mut expected = Rig::new(show, now);
                for target in [&mut rig, &mut expected] {
                    target.perform(&Action::Blackout { on: Some(initial) }, now);
                    target.perform(&Action::SetMaster { level: Some(0.3), fade: 0.0 }, now);
                    target.set_test(0, Some(200));
                }
                let emergencies = Emergencies::default();
                for _ in 0..5 {
                    let action = &actions[sequence % 4];
                    sequence /= 4;
                    assert!(emergencies.submit(action));
                    expected.perform(action, now);
                }
                assert!(emergencies.apply(&mut rig, now));
                assert!(!emergencies.apply(&mut rig, now));
                assert_eq!(snapshot(&rig), snapshot(&expected));
                assert_eq!(rig.render(now), expected.render(now));
            }
        }
    }

    #[test]
    fn ordinary_show_changes_and_actions_keep_fifo_order() {
        let (queue, inbox) = CommandQueue::new();
        let first = Arc::new(Show { name: "first".into(), ..Show::default() });
        let second = Arc::new(Show { name: "second".into(), ..Show::default() });
        assert!(queue.send(Command::Show(first.clone())));
        assert!(queue.send(ordinary()));
        assert!(queue.send(Command::Replace(second.clone())));
        assert!(queue.send(Command::Test(0, Some(123))));
        assert!(matches!(inbox.try_recv().unwrap().1, Command::Show(s) if Arc::ptr_eq(&s, &first)));
        assert!(matches!(inbox.try_recv().unwrap().1, Command::Perform(Action::SetMaster { level: Some(0.25), .. })));
        assert!(matches!(inbox.try_recv().unwrap().1, Command::Replace(s) if Arc::ptr_eq(&s, &second)));
        assert!(matches!(inbox.try_recv().unwrap().1, Command::Test(0, Some(123))));
        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn ordinary_work_is_limited_per_frame_and_resumes_after_emergency() {
        let (queue, inbox) = CommandQueue::new();
        let now = Instant::now();
        let mut rig = Rig::new(Arc::new(Show::default()), now);
        for _ in 0..COMMANDS_PER_FRAME + 1 {
            assert!(queue.send(ordinary()));
        }
        assert!(queue.send(Command::Perform(Action::Panic)));
        drain_commands(&mut rig, &inbox, &queue, now);
        assert_eq!(inbox.try_iter().count(), 1, "one frame's worth goes, the rest waits");
    }

    #[test]
    fn a_remote_press_reached_after_its_deadline_is_dropped() {
        let now = Instant::now();
        let mut rig = Rig::new(Arc::new(Show::default()), now);
        let (queue, inbox) = CommandQueue::new();
        let level = Action::SetMaster { level: Some(0.25), fade: 0.0 };
        let (done, answer) = sync_channel(1);
        assert!(queue.send(Command::PerformBy(level.clone(), now - Duration::from_millis(1), done)));
        drain_commands(&mut rig, &inbox, &queue, now);
        assert_eq!(rig.saved().master, 1.0, "too late: not done");
        assert_eq!(answer.try_recv(), Ok(false), "and the remote is told so");
        let (done, answer) = sync_channel(1);
        assert!(queue.send(Command::PerformBy(level, now + Duration::from_millis(100), done)));
        drain_commands(&mut rig, &inbox, &queue, now);
        assert_eq!(rig.saved().master, 0.25);
        assert_eq!(answer.try_recv(), Ok(true));
        // Panic and Blackout from a remote still use their mailbox, and count as done.
        let (done, answer) = sync_channel(1);
        assert!(queue.send(Command::PerformBy(Action::Blackout { on: Some(true) }, now + Duration::from_millis(100), done)));
        assert!(inbox.try_recv().is_err() && queue.emergencies.pending());
        assert_eq!(answer.try_recv(), Ok(true));
    }

    #[test]
    fn nothing_starts_by_itself_in_the_moment_of_a_panic() {
        let now = Instant::now();
        let level = Action::SetMaster { level: Some(0.25), fade: 0.0 };
        for first in [true, false] {
            let mut rig = Rig::new(Arc::new(Show::default()), now);
            let (queue, inbox) = CommandQueue::new();
            let (done, answer) = sync_channel(1);
            let mut by_itself = Some(Command::ByItself(level.clone(), now, done));
            if first { assert!(queue.send(by_itself.take().unwrap())); }
            assert!(queue.send(Command::Perform(Action::Panic)));
            if let Some(command) = by_itself { assert!(queue.send(command)); }
            drain_commands(&mut rig, &inbox, &queue, now);
            drain_commands(&mut rig, &inbox, &queue, now);
            assert!(rig.panic_on() && rig.saved().master == 1.0, "before Panic: {first}");
            assert_ne!(answer.try_recv(), Ok(Ok(())));
        }
        let mut rig = Rig::new(Arc::new(Show::default()), now);
        let (done, answer) = sync_channel(1);
        let hold = |rig: &mut Rig, on, at| run(rig, Command::ByHand(on, sync_channel(1).0), at);
        hold(&mut rig, true, now);
        run(&mut rig, Command::Unpressed(level.clone()), now);
        run(&mut rig, Command::ByItself(level.clone(), now, done.clone()), now);
        assert!(rig.saved().master == 1.0 && answer.try_recv().unwrap().unwrap_err().contains("Only by hand"));
        // Another show does not end it, and a person's press is done.
        run(&mut rig, Command::Replace(Arc::new(Show::default())), now);
        run(&mut rig, Command::Perform(Action::SetMaster { level: Some(0.5), fade: 0.0 }), now);
        assert!(rig.by_hand() && rig.saved().master == 0.5);
        // What fell due while it was on stays away, however late it is looked at.
        let later = now + Duration::from_secs(1);
        hold(&mut rig, false, later);
        run(&mut rig, Command::ByItself(level.clone(), now + Duration::from_millis(900), done.clone()), later);
        assert!(rig.saved().master == 0.5 && answer.try_recv().unwrap().is_err());
        run(&mut rig, Command::ByItself(level, later, done), later);
        assert_eq!((rig.saved().master, answer.try_recv()), (0.25, Ok(Ok(()))));
    }

    #[test]
    fn a_backlog_from_before_panic_does_not_bring_the_lights_back() {
        let now = Instant::now();
        let mut rig = Rig::new(Arc::new(Show::default()), now);
        let (queue, inbox) = CommandQueue::new();
        assert!(queue.send(Command::Test(0, Some(255))));
        assert!(queue.send(Command::Perform(Action::Panic)));
        assert!(queue.send(Command::Test(1, Some(128))));
        drain_commands(&mut rig, &inbox, &queue, now);
        drain_commands(&mut rig, &inbox, &queue, now);
        rig.advance(now);
        let frame = rig.render(now).expect("a frame");
        assert_eq!(frame[0], 0, "the press from before Panic was skipped");
        assert_eq!(frame[1], 128, "the press after Panic still works");
    }

    #[test]
    fn a_show_change_sent_before_panic_comes_in_first() {
        let now = Instant::now();
        let mut rig = Rig::new(Arc::new(Show::default()), now);
        let (queue, inbox) = CommandQueue::new();
        let before = Arc::new(Show { name: "before".into(), ..Show::default() });
        let after = Arc::new(Show { name: "after".into(), ..Show::default() });
        assert!(queue.send(Command::Show(before)));
        assert!(queue.send(Command::Perform(Action::Panic)));
        assert!(queue.send(Command::Show(after)));
        drain_commands(&mut rig, &inbox, &queue, now);
        assert_eq!(rig.show.name, "before", "the edit from before Panic is in, the one after waits a frame");
        drain_commands(&mut rig, &inbox, &queue, now);
        assert_eq!(rig.show.name, "after");
        assert!(inbox.try_recv().is_err() && lock(&queue.held).is_none());
    }
}
