// The Rust engine as seen from the UI. Types mirror src-tauri/engine/src/{show,rig,profile}.rs.
import { invoke } from "@tauri-apps/api/core";

/** What a channel does. Each is named in the window by `roles.<role>` in the language packs. */
export const ROLES = [
  "dimmer",
  "red",
  "green",
  "blue",
  "white",
  "warmWhite",
  "coldWhite",
  "amber",
  "lime",
  "uv",
  "cyan",
  "magenta",
  "yellow",
  "switch",
  "pan",
  "tilt",
  "focus",
  "zoom",
  "strobe",
  "colorWheel",
  "gobo",
  "fog",
  "fan",
  "other",
] as const;

export type Role = (typeof ROLES)[number];
export type Channel = { name: string; role: Role; default: number; fineOf?: string };
export type Profile = { id: string; manufacturer: string; name: string; channels: Channel[] };
export type Values = Record<string, number>;

export type Fixture = {
  id: string;
  name: string;
  /** What the light does, in plain words. At most DESCRIPTION_LENGTH characters. */
  description: string;
  profile: string;
  address: number;
  universe?: number;
  x: number;
  y: number;
  followsMaster: boolean;
  house: boolean;
  /** Broken: kept dark whatever is started. */
  outOfOrder?: boolean;
  /** The brightest it ever gets, in percent; absent: 100. */
  limit?: number;
  /** How it is drawn on the stage plan. */
  shape: Shape;
  /** Bars and strips drawn standing up. */
  upright: boolean;
  /** For the "dots" shape: a grid of dots, to show the area a light covers. 1 to 16 each. */
  dots?: { across: number; down: number };
  /** More places on the stage plan where this same light is drawn. Still one light: every copy shows its colour. */
  copies?: { x: number; y: number; high?: number | null }[];
  /** How high it hangs, for the view from the front: 0 the floor, 1 the top. Absent: nobody has said. */
  high?: number | null;
  /** Where its light falls on the plan, when somebody has said so. */
  lands?: Landing | null;
};
/** A pool of light: its middle, 0 to 1 from the top left, and how far it reaches, as a part of the plan's width. */
export type Landing = { x: number; y: number; size: number };
export type Shape = "round" | "small" | "bar" | "strip" | "movingHead" | "spot" | "dots";
export const DESCRIPTION_LENGTH = 80;
/** `keepLit`: should be lit in every cue, such as Speaker (see darkCues.ts). */
export type Group = { id: string; name: string; fixtures: string[]; keepLit?: boolean };
export type Look = Record<string, Values>;
/** Part of a look that scenes are built from. */
export type Preset = { id: string; name: string; color: string; look: Look };
/** Engine effect; speed is seconds per cycle, spread and depth are 0..1. */
export type EffectKind = "rainbow" | "chase" | "pulse" | "flicker" | "strobe" | "circle";
/** `beats`: follows the tempo (Tap), one cycle every that many beats, instead of `speed` seconds. */
export type Effect = { id: string; name: string; color: string; kind: EffectKind; target: Target; speed: number; spread: number; depth: number; beats?: number | null };
/** Kinds of channel a preset can hold. */
export type Part = "intensity" | "color" | "position" | "other";
/** `presets` are preset ids. The scene's own `look` goes on top of them. */
export type Scene = { id: string; name: string; color: string; fade: number; fadeOut: number | null; solo: boolean; presets: string[]; effects?: string[]; look: Look };
export type Cue = { id: string; name: string; scene: string; fade: number | null; follow: number | null; note?: string; darkOnPurpose?: boolean };
/** `beats`: waits that many beats at the tempo of the moment instead of `wait` seconds (a song's macro). */
export type Step = { wait: number; beats?: number | null; action: Action };
export type Macro = { id: string; name: string; color: string; repeat: boolean; steps: Step[]; song?: boolean };
export type StageObject = { id: string; label: string; x: number; y: number; width: number; height: number };

/** `house`: every light ticked as a house light in Patch. */
/** Among a show's faders: every light that is not a house light. */
export const STAGE = "@stage";
export type Target = "all" | "house" | { group: string } | { fixture: string };
export type Action =
  | { do: "fireScene" | "releaseScene" | "toggleScene"; scene: string; fade: number | null }
  | { do: "go" | "back" | "stopCues" | "panic" }
  | { do: "goToCue"; cue: string }
  | { do: "runMacro"; macro: string }
  | { do: "stopMacro"; macro: string }
  | { do: "setMaster"; level: number | null; fade: number }
  | { do: "blackout"; on: boolean | null }
  | { do: "setIntensity"; target: Target; level: number | null; fade: number }
  /** A fader on Live: `fader` is a group's id or STAGE. Its lights keep their balance. */
  | { do: "moveFader"; fader: string; level: number | null }
  | { do: "setColor"; target: Target; color: string; fade: number }
  | { do: "tapTempo" }
  | { do: "lookBefore" | "safeLook" }
  | { do: "setTempo"; bpm: number };

export type Argument = "button" | "fade" | "ignore";
export type Mapping = { address: string; argument: Argument; action: Action };
export type Show = {
  format: number;
  name: string;
  profiles: Profile[];
  fixtures: Fixture[];
  groups: Group[];
  /** The faders on Live beside the house lights': groups' ids and STAGE. Not there until chosen: see `liveFaders`. */
  faders?: string[] | null;
  /** The scene of the Safe look button. */
  safeLook?: string | null;
  /** Scenes and macros without a button in the service view. */
  serviceHidden?: string[];
  presets: Preset[];
  effects?: Effect[];
  /** Effects never flash more than three times a second. */
  gentleFlashing?: boolean;
  scenes: Scene[];
  cues: Cue[];
  macros: Macro[];
  stage: StageObject[];
  /** What is drawn in the view from the front. */
  front?: StageObject[];
  osc: { enabled: boolean; port: number; network: boolean; mappings: Mapping[] };
  midi: { enabled: boolean; mappings: MidiMapping[]; offSources: string[] };
  /** Following ProPresenter over its own network. An empty `host` is this Mac; `port` 0 finds it. */
  proPresenter: { enabled: boolean; host: string; port: number; rules: ProPresenterRule[] };
  /** Actions at set times, by the Mac's clock. */
  clock: { enabled: boolean; times: ClockTime[] };
  /** The web remote for phones. `pin` is 4 to 8 digits. */
  web: { enabled: boolean; port: number; pin: string; cues?: boolean; messages?: boolean; messagePin?: string };
  /** Touch panels on USB. `scenes` empty means the first 12 scenes. */
  /** Scene ids plus @blackout/@panic. Empty: Automatic, actions then scenes, 8 house / 12 booth total. */
  panel: { enabled: boolean; scenes: string[]; booth?: string[]; brightness: number; upsideDown: boolean; dim?: boolean };
};
export const PANEL_BUTTONS = 36;
/** How many of the first scenes a house panel shows when none are ticked for it. The booth shows all it can hold. */
export const HOUSE_BUTTONS = 8;
/** Where a panel is, which chooses its buttons (panel program version 13). */
export type PanelRole = "house" | "booth";
/** `note` is 0 to 127, `channel` 1 to 16 or null for any. */
export type MidiMessage = { sequence: number; kind: "note" | "control"; channel: number; number: number; value: number; source: string };
export type MidiSource = { id: string; name: string };
export type MidiMapping = { kind?: "note" | "control"; note: number; channel: number | null; action: Action };

/** Which name a rule looks at, the closest to the slide first: when several rules fit, the first of these wins. */
export const PRO_PRESENTER_KINDS = ["label", "group", "item", "header", "library"] as const;
export type ProPresenterKind = (typeof PRO_PRESENTER_KINDS)[number];
export type ProPresenterRule = { kind: ProPresenterKind; how: "is" | "starts" | "contains"; text: string; action: Action };
/** `at` is "09:30". Every week on `days` (1 is Monday, 7 the last), or once on `date` ("2026-12-24"). */
export type ClockTime = { at: string; days: number[]; date?: string; action: Action };
/** The names that go with what ProPresenter is showing; empty where there is none. */
export type ProPresenterShowing = { playlist: string; header: string; item: string; presentation: string; library: string; group: string; label: string };
export type ProPresenterNames = { playlist: string; order: { name: string; header: boolean }[]; headers: string[]; items: string[]; groups: string[]; labels: string[]; libraries: string[] };

export type Live = {
  live: boolean;
  universeTests?: Record<number, number>[];
  fixtures: Record<string, { values: Values; color: string; brightness: number }>;
  master: number;
  blackout: boolean;
  /** Panic's look is on (from Panic until the look changes). */
  panic?: boolean;
  /** "Only by hand": no set time, no rule for ProPresenter and no cue that follows changes the look. */
  byHand?: boolean;
  /** The safe look is on, until somebody starts something else. */
  safe?: boolean;
  /** How bright the house lights are set, 0 to 1. Not there without lights ticked as house lights. */
  house?: number | null;
  /** The other faders on Live, each with how bright its lights are set, 0 to 1. */
  faders?: [string, number][];
  /** Beats a minute, for effects that follow the tempo. */
  tempo?: number;
  scenes: string[];
  effects?: string[];
  macros: string[];
  cue: string | null;
  /** The scenes that were on in the look before the last press (maybe none), when it can be gone back to. */
  before?: string[] | null;
  /** Whole seconds until the next cue follows by itself, while one is due. */
  followIn?: number | null;
  /** Where each running macro is: steps done, of how many, whole seconds to the next. */
  macroProgress?: { id: string; done: number; steps: number; nextIn: number }[];
  tests: Record<string, number>;
  /** Check the lights: the one that is on now (none once it is over), and what was found until its dialog is closed. */
  check?: { light: string | null; done: number; of: number; taken: boolean; works: string[]; broken: string[] } | null;
};

export type Connection =
  | { state: "searching" }
  | { state: "connected"; path: string; name: string }
  | { state: "failed"; path: string; reason: string };
export type OutputSelection =
  | { mode: "auto" }
  | { mode: "port" | "openDmx"; path: string }
  | { mode: "artNet"; address: string; universe: number }
  | { mode: "sacn"; address: string | null; universe: number };
export type NetworkSelection = Extract<OutputSelection, { mode: "artNet" | "sacn" }>;
export type MirrorStatus = {
  selection: NetworkSelection; connection: Connection; framesSent: number; rate: number; worstGapMs: number;
};
export type Status = {
  output: {
    selection: OutputSelection;
    mirror?: MirrorStatus | null;
    connection: Connection;
    /** The interface was connected and is gone: nothing that is pressed reaches the lights. */
    lost?: boolean;
    framesSent: number;
    rate: number;
    worstGapMs: number;
    faults: number;
    droppedCommands: number;
  };
  osc: { state: "off" } | { state: "listening"; port: number } | { state: "failed"; port: number; reason: string };
  /** From one volunteer to the next: `at` in seconds since 1970. */
  handover?: { text: string; at: number } | null;
  /** This window works on a copy of the lights: what is pressed in it does not reach them. */
  practising?: boolean;
  /** The example service is open, not a church's own show. */
  example?: boolean;
  /** What changed the lights last without a press on this Mac: a phone, a panel, a set time, ProPresenter, MIDI, OSC. */
  lastChange?: LogEntry | null;
  midi: { enabled: boolean; sources: MidiSource[]; problem: string | null; lastMessage?: MidiMessage | null };
  proPresenter: {
    link: "off" | "looking" | "connected" | "failed"; problem: string | null; version: string; address: string;
    showing: ProPresenterShowing;
    /** The place in the show's list of the rule that fits what is showing. */
    rule: number | null;
  };
  /** What starts next by the clock: `at` in seconds since 1970, `rows` its places in the show's list. */
  clock: { next: { at: number; rows: number[]; skipped: boolean } | null };
  web: { state: "off" } | { state: "listening"; port: number; addresses: string[]; name?: string | null } | { state: "failed"; port: number; reason: string };
  panels: {
    device: string; kind: string; board: string; version: string;
    wifi: { state: string; address: string; network: string } | null;
    /** From program version 11: the chip's id, and the name and description kept in the panel. */
    id?: string; name?: string; about?: string; role?: PanelRole;
    /** It has room to take a program over Wi-Fi (says so from panel program version 18). */
    ota?: boolean;
  }[];
  /** Touch panels that ask over Wi-Fi, with the seconds since each last asked (every second while working). */
  wifiPanels?: { address: string; seconds: number; version: string; board: string; id?: string; name?: string; about?: string; role?: PanelRole; ota?: boolean; key?: boolean; signal?: number | null }[];
  /** Messages on touch panels, by chip id: the panel has not asked for it yet, has it, or somebody tapped it, and since
   *  when (Unix seconds). */
  messages?: PanelMessage[];
  /** Messages from phones to whoever sits at the Mac, not read yet. */
  here?: PanelMessage[];
  /** The building's ordinary lights and the hubs that reach them; `on` is what the light itself last said. */
  building?: {
    hubs: BuildingHub[];
    /** Hubs on Wi-Fi that do not answer now. */
    away: { id: string; name: string }[];
    /** Hubs on the network that can be added with the code on their screen. */
    strangers?: { id: string; name: string }[];
    /** `reached`: what switches it is there, a hub, or Home Assistant for its own (their ids begin with "ha:"). */
    lights: { id: string; name: string; room: string; on: boolean | null; silent: boolean; reached: boolean }[];
    homeAssistant: { status: "notConfigured" | "connecting" | "connected" | "notReached" | "signInRefused" | "invalidReply" | "privateFileError"; address: string };
    pairing: boolean;
    times: RoomTime[];
    /** What the main hub says of them, in Unix seconds, 0 for none; null when it is not there or keeps no times yet. `told`: it has
        the times that are set here. `sun`: its program knows sunrise and sunset. `rows`: which times are next. */
    clock: { told: boolean; knowsTime: boolean; sun: boolean; next: number; rows: number[]; skipped: number; ran: number; lights: number; missed: number } | null;
    /** Where the building is, in hundredths of a degree; guessed from the time zone until somebody says. */
    place: { north: number; east: number } | null;
    /** The town it is in, as it was picked, or the time zone's city; empty when only coordinates are known. */
    placeName?: string;
    placeGuessed: boolean;
    /** Today's sunrise and sunset there, in Unix seconds, once a time goes by them. */
    sun: [number, number] | null;
    /** Touch panels that control one room instead of the show: chip id (in capitals) to room. */
    panels: Record<string, string>;
  };
  /** The panel program version LightUsher carries, for updates over Wi-Fi. */
  panelProgram?: number;
  /** Boards on USB with a panel's chip but no panel program; program installs over USB by device. */
  /** `chip`: its chip, as in "esp32c3", when it has no program and said so. */
  blankBoards?: { device: string; kind: string; id: string; known: string | null; hub: string | null; chip?: string | null }[];
  /** Boards on USB that do a hub's Wi-Fi. */
  wifiBoards?: { device: string; program: number; hasHub: boolean; canUpdate: boolean }[];
  installs?: Record<string, { percent: number; done: boolean; error: string | null; silent: boolean }>;
  /** The show's file: its name, whether it has unsaved changes, and the recent ones. */
  file: { path: string | null; name: string; edited: boolean; recent: { path: string; name: string }[] };
  saveError: string | null;
};
export type Port = { path: string; name: string; recognised: boolean; maybeOpenDmx: boolean };
export type LogEntry = { id: number; time: number; from: string; message: string; result: string; ok: boolean };
export type Start = {
  show: Show;
  genericProfiles: Profile[];
  virtualDimmer: string;
  notice: string | null;
  status: Status;
};
export type LibraryLight = {
  manufacturer: string;
  name: string;
  shortName: string;
  modes: { id: string; name: string; channels: number }[];
};
/** The Open Fixture Library. `date` is the day it was made. */
export type Library = { date: string; lights: LibraryLight[] };
/** A patch list from a spreadsheet, QLC+, MVR or Lightkey. `kind` indexes `kinds`. */
export type PatchImport = {
  lights: { name: string; universe: number; address: number; kind: number; position: [number, number] | null }[];
  kinds: { manufacturer: string; model: string; mode: string; suggestion: string | null }[];
  skipped: string[];
};
/** What LightUsher read from a Lightkey project file. Cues come as scenes built from the presets. */
export type LightkeyProject = { version: string; profiles: Profile[]; fixtures: Fixture[]; cues: Scene[]; presets: Preset[]; stage: StageObject[]; midi: MidiMapping[]; notes: string[] };
export type ImportFile = { kind: "list"; source: string; list: PatchImport } | { kind: "project"; name: string; project: LightkeyProject } | { kind: "show"; name: string; show: Show };
export type PresetRecording = { id: string; name: string; color: string; fixtures: string[]; parts: Part[] };
export type Recording = { id: string; name: string; color: string; fade: number; fadeOut: number | null; solo: boolean; fixtures: string[] };

export const start = () => invoke<Start>("start");
/** Whether the window needs every channel's level (the "channels" event): only while Monitor is open. */
export const showChannels = (on: boolean) => invoke<void>("show_channels", { on });
export const saveShow = (show: Show) => invoke<Show>("save_show", { show });
/** The show afterwards, and what is different now; null when there was nothing to undo or redo. */
export const undo = () => invoke<[Show, Version["changed"] | null]>("undo");
export const redo = () => invoke<[Show, Version["changed"] | null]>("redo");
export const recordScene = (recording: Recording, aside: number) => invoke<Show>("record_scene", { recording, aside });
export const recordPreset = (recording: PresetRecording, aside: number) => invoke<Show>("record_preset", { recording, aside });
/** A scene that has one of the lights on: the first one's colour there, and how bright the darkest and brightest are. */
export type InScene = { scene: string; color: string; low: number; high: number };
export const scenesUsing = (fixtures: string[]) => invoke<InScene[]>("scenes_using", { fixtures });
/** Puts these lights, as they are now, into several scenes at once. A light that is off in a scene stays off there. Also
 *  gives how many scenes changed. */
export const recordInto = (recording: { scenes: string[]; fixtures: string[]; parts: Part[] }, aside: number) => invoke<[Show, number]>("record_into", { recording, aside });
export const newShow = () => invoke<Show>("new_show");
/** Practice on or off. */
export const practise = (on: boolean) => invoke<void>("practise", { on });
export const openExample = () => invoke<Show>("open_example");
export const openShow = () => invoke<Show | null>("open_show");
export const saveShowFile = () => invoke<boolean>("save_show_file");
export const saveShowAs = () => invoke<boolean>("save_show_as");
export const openRecent = (path: string) => invoke<Show>("open_recent", { path });
/** A copy of the show put aside earlier. `changed`: what is different now. */
export type Version = {
  file: string;
  /** Milliseconds since 1970. */
  at: number;
  name: string;
  sameShow: boolean;
  changed: { lights: number; scenes: string[]; presets: number; effects: number; cues: number; macros: number; other: boolean };
};
export const earlierVersions = () => invoke<Version[]>("earlier_versions");
/** Opens this page in the Mac's browser, to be printed. */
export const openCueSheet = (html: string) => invoke<void>("open_cue_sheet", { html });
export const goBackTo = (file: string) => invoke<Show>("go_back_to", { file });
/** Offers to save unsaved changes. False: the user chose to stay. */
export const keepChanges = () => invoke<boolean>("keep_changes");
/** A newer LightUsher, if there is one. */
export type UpdateInfo = { version: string; notes: string };
export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");
/** Downloads, checks the signature, installs and restarts LightUsher. */
export const installUpdate = () => invoke<void>("install_update");
export const leaveDevice = (name: string) => invoke<boolean>("leave_device", { name });
export const importFixtures = () => invoke<Show | null>("import_fixtures");
export const library = () => invoke<Library>("library");
export const updateLibrary = () => invoke<Library>("update_library");
export const libraryProfile = (id: string) => invoke<Profile>("library_profile", { id });
export const readImport = () => invoke<ImportFile | null>("read_import");
export const replaceShow = (show: Show) => invoke<Show>("replace_show", { show });
export const perform = (action: Action) => invoke<void>("perform", { action });
/** Opens today's service log (~/Library/Logs/LightUsher, one file a day) in the Mac's own viewer. */
/** Leaves out what is due at this moment (`Status.clock.next.at`), that one time only, or puts it back. */
/** Nothing changes the lights by itself while this is on. */
export const onlyByHand = (on: boolean) => invoke<void>("only_by_hand", { on });
export const clockSkip = (at: number, skip: boolean) => invoke<void>("clock_skip", { at, skip });
/** A note for whoever runs the lights next, on Live until it is done. An empty one takes it away. */
export const leaveNote = (text: string) => invoke<void>("leave_note", { text });
export type PastDay = { date: string; starts: { at: number; scene: string; name: string }[] };
/** What was started on the last days, the newest first. */
export const pastDays = () => invoke<PastDay[]>("past_days");
/** Names from ProPresenter to make rules with. */
export const proPresenterNames = () => invoke<ProPresenterNames>("pro_presenter_names");
/** What the rules would do with ProPresenter's playlist, row by row. `rule` and `unused` are places in the show's rules. */
export type ProPresenterPlan = { playlist: string; rows: { name: string; header: boolean; rule: number | null }[]; unused: number[] };
export const proPresenterPlan = () => invoke<ProPresenterPlan>("pro_presenter_plan");
/** Asks where to save a report for whoever helps; false when cancelled. */
export const saveReport = () => invoke<boolean>("save_report");
export const openServiceLog = () => invoke<void>("open_service_log");
export const setValues = (fixtures: string[], values: Values, aside: number) => invoke<void>("set_values", { fixtures, values, aside });
export const setColor = (fixtures: string[], color: string, aside: number) => invoke<void>("set_color", { fixtures, color, aside });
export const testChannel = (channel: number, level: number | null, universe = 1) => invoke<void>("test_channel", { channel, level, universe });
export const clearTests = () => invoke<void>("clear_tests");
/** What a press would leave on stage. Changes nothing. */
export const preview = (action: Action) => invoke<Live["fixtures"]>("preview", { action });
/** What each cue leaves on stage when the list is run in order from a dark stage. */
/** `still`: without the effects, for how bright each light is set. */
export const MOMENTS = ["walkIn", "worship", "prayer", "message", "walkOut"] as const;
/** A first set of scenes, made from the lights in Patch, with what each leaves on stage. `speaker` null: guessed. */
export const firstScenes = (wanted: { moment: (typeof MOMENTS)[number]; name: string }[], speaker: string[] | null) =>
  invoke<{ scenes: Scene[]; looks: Live["fixtures"][]; speaker: string[]; stage: string[] }>("first_scenes", { wanted, speaker });
export const walkCues = (still = false) => invoke<Live["fixtures"][]>("walk_cues", { still });
/** An answer names the light it is about, so a second press cannot answer for the next one. */
export type CheckStep = { say: "start" | "stop" | "close" } | { say: "works" | "broken" | "back"; light: string };
/** Prepare off stage: Stage's controls change a copy of the look. `lights` is null when there is none. `number`
 * goes up whenever that begins or ends; what Stage changes or records says which one it was meant for (`app.aside`). */
export type OffStage = { number: number; lights: Live["fixtures"] | null };
export type OffStageStep = { do: "start"; scene: string | null } | { do: "put" } | { do: "close" } | { do: "look" };
export const offStage = (step: OffStageStep) => invoke<OffStage>("off_stage", { step });
/** Another model in the place of these lights; their scenes and presets are translated. `lost`: settings that could not come along. */
export type Retyped = { scenes: number; presets: number; lost: string[] };
export const retype = (fixtures: string[], profile: Profile) => invoke<[Show, Retyped]>("retype", { fixtures, profile });
/** The check before a service that ran by itself: how many things to look at. `first`: it has just looked. */
export const readyNotice = (count: number, first: boolean) => invoke<void>("ready_notice", { count, first });
/** The padlock: phones then change no descriptions either. */
export const editingLocked = (locked: boolean) => invoke<void>("editing_locked", { locked });
export const checkLights = (step: CheckStep) => invoke<void>("check_lights", { step });
export const listPorts = () => invoke<Port[]>("list_ports");
export const selectOutput = (selection: OutputSelection) => invoke<void>("select_output", { selection });
export const oscLog = () => invoke<LogEntry[]>("osc_log");
export const panelAbout = (where: { device?: string; address?: string }, name: string, about: string, role: PanelRole = "house") =>
  invoke<void>("panel_about", { device: where.device ?? null, address: where.address ?? null, name, about, role });
export const panelLockPin = (where: { device?: string; address?: string }, pin: string) =>
  invoke<void>("panel_lock_pin", { device: where.device ?? null, address: where.address ?? null, pin });
/** "Find this panel": its screen flashes "Here" for a few seconds (panel program 43), over USB or by chip id over Wi-Fi. */
export const panelFind = (where: { device?: string; id?: string }) =>
  invoke<void>("panel_find", { device: where.device ?? null, id: where.id ?? null });
/** A message from the booth, full screen on the panel with this chip id until somebody taps it (panel program 47). */
/** `at`: when it got into that state, `sent`: when it was sent, both in Unix seconds. */
export type PanelMessage = { number: number; panel: string; text: string; state: "waiting" | "shown" | "seen"; at: number; sent: number };
export const panelMessage = (ids: string[], text: string) => invoke<void>("panel_message", { ids, text });
export const messageSeenHere = (number: number, coming: boolean) => invoke<void>("message_seen_here", { number, coming });
export const panelMessageClear = (id: string) => invoke<void>("panel_message_clear", { id });
/** Building lights, through a hub. Not part of the show. */
export const roomsSet = (ids: string[], on: boolean) => invoke<void>("rooms_set", { ids, on });
export const roomsPair = (on: boolean) => invoke<void>("rooms_pair", { on });
/** Only what is given changes. */
export const roomsDescribe = (id: string, what: { name?: string; room?: string }) =>
  invoke<void>("rooms_describe", { id, name: what.name ?? null, room: what.room ?? null });
/** Every week on these days (1 is Monday) a room, or the whole building (null), goes on or off. The main hub does it by itself. */
/** `from`: so many minutes after sunrise or sunset, or before it when below 0. */
export type RoomTime = { at: string; sun: "rise" | "set" | null; from: number; days: number[]; room: string | null; on: boolean };
export const roomsPlace = (north: number, east: number, name: string) => invoke<void>("rooms_place", { north, east, name });
/** A town that what was typed can mean; `north` and `east` in hundredths of a degree, `country` as in "US". */
export type Town = { name: string; region: string; country: string; north: number; east: number };
export const findTown = (text: string) => invoke<Town[]>("find_town", { text });
export const roomsTimes = (times: RoomTime[]) => invoke<void>("rooms_times", { times });
export const roomsSkip = (at: number, skip: boolean) => invoke<void>("rooms_skip", { at, skip });
export const roomsForget = (id: string) => invoke<void>("rooms_forget", { id });
/** Home Assistant's own lights, in the same rooms. The token is kept by the engine, on this Mac only. */
export type HaLight = { id: string; name: string; on: boolean | null };
export const haConnect = (address: string, token: string) => invoke<void>("ha_connect", { address, token });
export const haDisconnect = () => invoke<void>("ha_disconnect");
export const haLights = () => invoke<HaLight[]>("ha_lights");
/** Puts the code for LightUsher's add-on in Home Assistant on the clipboard. */
/** The help, in its own window, at a topic of static/help. */
export const openHelp = (topic: string) => invoke<void>("open_help", { topic });
export const haCopyCode = () => invoke<void>("ha_copy_code");
export const haAdd = (ids: string[]) => invoke<void>("ha_add", { ids });
/** A Wi-Fi signal in words: strong from -67 dBm, weak below -75 (where touches start to go astray). */
export const signalWord = (dbm: number) => (dbm >= -67 ? "strong" : dbm >= -75 ? "fair" : "weak");
/** A building hub. `wifi` is null for a program that knows none. */
export type BuildingHub = {
  id: string; name: string; main: boolean; program: string; usb: boolean; canUpdate: boolean; twoBoards: boolean; standsIn: boolean | null; notJoined: boolean; canTakePlace: boolean; unanswered: boolean; lights: number | null;
  wifi: { state: "off" | "joining" | "on" | "no-network" | "wrong-password"; address: string; signal: number | null; network: string } | null;
};
/** Over USB only; afterwards the hub needs no cable to this Mac. An empty network turns its Wi-Fi off. */
export const hubWifi = (id: string, network: string, password: string, remember: boolean) => invoke<void>("hub_wifi", { id, network, password, remember });
export const hubWifiSame = (id: string) => invoke<void>("hub_wifi_same", { id });
export const hubName = (id: string, name: string) => invoke<void>("hub_name", { id, name });
export const hubMain = (id: string, main: boolean) => invoke<void>("hub_main", { id, main });
/** The main hub of the same network, with every light, in the place of the old one. */
export const hubTakePlace = (id: string) => invoke<void>("hub_take_place", { id });
export const hubJoin = (id: string, code: string) => invoke<void>("hub_join", { id, code });
export const hubForget = (id: string) => invoke<void>("hub_forget", { id });
/** Puts the hub program on a new board on USB. */
/** What LightUsher does on this Mac, whatever show is open. `atLogin` is null where macOS cannot say. */
export type MacSettings = { onQuit: "ask" | "blackout" | "leaveOn"; atLogin: boolean | null };
export const macSettings = () => invoke<MacSettings>("mac_settings");
/** Changes what is given, and says how things are now. */
export const setMacSettings = (to: Partial<MacSettings>) => invoke<MacSettings>("set_mac_settings", { to });
export const chooseLanguage = (id: string) => invoke<void>("choose_language", { id });
/** `wifi`: the program of the board that does a hub's Wi-Fi. */
export const hubInstall = (device: string, wifi = false) => invoke<void>("hub_install", { device, wifi });
export const hubUpdate = (id: string) => invoke<void>("hub_update", { id });
/** Makes a touch panel control one room, or the show again (null). */
export const panelRoom = (id: string, room: string | null) => invoke<void>("panel_room", { id, room });
export const panelsNewPin = (old: string, pin: string) => invoke<string>("panels_new_pin", { old, new: pin });
/** `board` for a new board: "cyd28-ili9341" (the 2.8" with the other display chip), "cyd24" (the 2.4") or "e32r40t" (the 4" with an ESP32-32E). */
export const installPanel = (device: string, fresh: boolean, board?: string) => invoke<void>("install_panel", { device, fresh, board: board ?? null });
export const updatePanel = (address: string, board: string) => invoke<void>("update_panel", { address, board });
export const panelWifi = (device: string, network: string, password: string, remember = false) => invoke<void>("panel_wifi", { device, network, password, remember });
/** The panels' Wi-Fi kept in this Mac's Keychain: its network's name only (the password never comes to the window). */
export const panelWifiSaved = () => invoke<string | null>("panel_wifi_saved");
export const panelWifiSame = (device: string) => invoke<void>("panel_wifi_same", { device });
export const panelWifiForget = () => invoke<void>("panel_wifi_forget");
/** "Light show from a song" (engine song.rs). */
export type SongLevel = "quiet" | "medium" | "loud";
export type SongAnalysis = { seconds: number; bpm: number; beats: number[]; sections: { start: number; end: number; level: SongLevel }[] };
export type SongChoice = { name: string; lights: string[]; colors: string[]; effects: EffectKind[]; haze: { light: string; amount: number } | null };
export type SongMade = { group: Group; effects: Effect[]; scenes: Scene[]; macro: Macro; analysis: SongAnalysis };
export const songListen = () => invoke<{ name: string; analysis: SongAnalysis } | null>("song_listen");
export const songListenLink = (link: string) => invoke<{ name: string; analysis: SongAnalysis }>("song_listen_link", { link });
export const songInputs = () => invoke<string[]>("song_inputs");
export const songListenStart = (input: string | null) => invoke<void>("song_listen_start", { input });
export const songListenProgress = () => invoke<[number, number] | null>("song_listen_progress");
export const songListenStop = () => invoke<{ name: string; analysis: SongAnalysis }>("song_listen_stop");
export const songListenCancel = () => invoke<void>("song_listen_cancel");
export const meterStart = (input: string | null) => invoke<void>("meter_start", { input });
export const meterLevel = () => invoke<[number, number, number] | null>("meter_level");
export const meterStop = () => invoke<void>("meter_stop");
/** The sound input chosen for Listen and Follow (Remote › Sound input), kept on this Mac. */
export const INPUT_KEY = "houselights.song.input";
export type Following = { heard: number | null; locked: boolean; level: number; problem: string | null; elsewhere: number | null };
export const followStart = (input: string | null) => invoke<void>("follow_start", { input });
export const followStop = () => invoke<void>("follow_stop");
/** What only the Mac can tell for Ready for service? (it only looks). Each is null when macOS could not be asked. */
export type ServiceCheck = { otherApp: boolean | null; olad: boolean | null; panelHelper: boolean | null; onPower: boolean | null; freeGb: number | null; atLogin: boolean | null; autoRestart: boolean | null };
export const serviceCheck = () => invoke<ServiceCheck>("service_check");
export const followState = () => invoke<Following | null>("follow_state");
export const songMake = (analysis: SongAnalysis, choice: SongChoice) => invoke<SongMade>("song_make", { analysis, choice });
export const panelWifiOverWifi = (address: string, network: string, password: string) => invoke<void>("panel_wifi_over_wifi", { address, network, password });
export const clearOscLog = () => invoke<void>("clear_osc_log");

export const selectMirror = (selection: NetworkSelection | null) => invoke<void>("select_mirror", { selection });
