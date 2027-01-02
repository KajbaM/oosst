import { LiveTrace } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { signalOutput } from './cueOutput';
import { t } from './i18n';
import { pushAim, retractAim } from './liveAim';
import { LiveShots } from './liveShots';
import { liveView } from './liveView';
import { isNoteEvent } from './notes';
import type { ToastInput } from './Notifications';
import { announcePairingEvent, isPairingEvent, pairingToast } from './pairing';
import { liveSensors } from './sensors/liveSensors';
import type { SoundLogUpdate } from './soundLog';
import type { StationPerf } from './stationStatus';
import { StationStream, stationSocketUrl, type StreamStatus } from './stream';
import { isTimerView, liveTimer } from './timerCountdown';
import { createTraceRefresh } from './traceRefresh';
import type {
  LiveMetrics,
  Shot,
  ShotKind,
  Snapshot,
  Target,
  TraceSettingsConfig,
  TraceState,
  WireEvent,
} from './types';
import { RETRY_MS } from './useLoad';

/** The live 10a0 centre in mm of each shot kind (`kind_centers_json`). */
export type KindCenters = Partial<Record<ShotKind, [number, number]>>;

/** A sound that is not a shot. */
export interface RejectedTrigger {
  reason: string;
  level?: number;
  id: number;
}

/** What the page does with the messages of the station. */
export interface LiveStationHandlers {
  onStatus: (status: StreamStatus) => void;
  onSnapshot: (snapshot: Snapshot) => void;
  /** The shot list changed without a new state. */
  onShots: (shots: Shot[]) => void;
  /** The first state, another session or another target. */
  onSessionChange: (targetId: string) => void;
  /** The session on the screen ended (FR-SES-004). */
  onSessionEnd: () => void;
  onMetricsPatch: () => void;
  /** Stored sessions changed, or a change can be lost (FR-HIST-001). */
  onHistoryChange: () => void;
  onNote: (event: WireEvent) => void;
  onSound: (message: SoundLogUpdate) => void;
  onRejectedTrigger: (trigger: RejectedTrigger) => void;
  onPerf: (perf: StationPerf) => void;
  /** The first read of the session failed. */
  onUnavailable: () => void;
  notify: (toast: ToastInput) => void;
}

// The refresh interval of the live trace in a view that does not show it
// (only the status footer reads it there, NFR-PERF-005).
const HIDDEN_TRACE_REFRESH_MS = 1000;

function isSnapshot(value: unknown): value is Snapshot {
  return typeof value === 'object' && value !== null && 'status' in value && 'shots' in value;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function isShot(value: unknown): value is Shot {
  return typeof value === 'object' && value !== null && 'score_tenths' in value;
}

/**
 * The connection of the page to its station: the stream, the shot list and
 * the live trace. It writes the live trace to `liveView` and the timer to
 * `liveTimer`. All other messages go to the handlers.
 */
export type LiveStation = ReturnType<typeof startLiveStation>;

/** Connects to the station. The caller calls `stop` at the end. */
export function startLiveStation(on: { readonly current: LiveStationHandlers }, spikeDelay: boolean) {
  let active = true;
  const liveTrace = new LiveTrace();
  let shown: { shots: Shot[]; countedUs: Float64Array; centers: KindCenters; nextKind: ShotKind } = {
    shots: [],
    countedUs: new Float64Array(),
    centers: {},
    nextKind: 'practice',
  };
  const computeView = () => {
    if (!active) return;
    const render = JSON.parse(liveTrace.state_json()) as TraceState;
    const shot =
      render.shot_t_us === null
        ? undefined
        : shown.shots.find((candidate) => candidate.t_us === render.shot_t_us);
    const [centerX, centerY] = shown.centers[shot?.kind ?? shown.nextKind] ?? [0, 0];
    const live = JSON.parse(
      liveTrace.live_metrics_json(
        centerX,
        centerY,
        shot?.x_mm ?? Number.NaN,
        shot?.y_mm ?? Number.NaN,
        shown.countedUs,
      ),
    ) as LiveMetrics | null;
    liveView.set({ trace: render, live, graph: liveTrace.live_graph() });
  };
  // Coalesce refreshes to one per animation frame (aim events can arrive
  // faster than the display refresh), or to one per second in a view
  // without the live trace. `setVisible` tells that a view shows it.
  const traceRefresh = createTraceRefresh({
    compute: computeView,
    visible: false,
    backgroundMs: HIDDEN_TRACE_REFRESH_MS,
  });
  const refreshTrace = () => traceRefresh.request();
  let sessionId: string | null | undefined;
  let targetId: string | undefined;
  let status: Snapshot['status'] | undefined;
  let lastShotNumber = 0;
  let receivedTraceSettings = false;
  const acceptTraceSettings = (settings: TraceSettingsConfig, at = 0) => {
    liveTrace.advance(at);
    liveTrace.set_outside_hold_ms(settings.outside_hold_ms);
    refreshTrace();
  };
  const later = (retry: () => void) =>
    window.setTimeout(() => {
      if (active) retry();
    }, RETRY_MS);
  // FR-NET-010: `state` has only the last shots; this keeps the full list.
  let newest: Snapshot | null = null;
  /** The session before the session of `newest`. */
  let formerId: string | null = null;
  /** `newest` at the start of the last read of the shot list. */
  let beforeLoad: Snapshot | null = null;
  const liveShots = new LiveShots({
    load: () => {
      beforeLoad = newest;
      return requestJson<Snapshot>('/api/v1/session');
    },
    loaded: (loaded) => {
      if (!active) return;
      if (newest === null || newest === beforeLoad) acceptSnapshot(loaded);
      // A `state` came during the read. It is the newer one, so the answer
      // gives only the shots, and nothing when it is of another session.
      else if (loaded.session_id === newest.session_id) {
        const { shots, shots_offset, shots_revision } = loaded;
        acceptSnapshot({ ...newest, shots, shots_offset, shots_revision });
      }
    },
    // The missing shots come with a later try, also without a new message.
    failed: () => later(() => liveShots.gap(undefined)),
  });
  // Each event gives its own toast, also with the same text (FR-UI-004, A10).
  const announceStationError = (text: string) =>
    on.current.notify({ tone: 'error', label: t('app.stationMessage'), key: 'station-error', text });
  const showLiveShots = () => on.current.onShots(liveShots.shots);
  const acceptSnapshot = (received: Snapshot) => {
    newest = received;
    const next: Snapshot = { ...received, shots: liveShots.accept(received) };
    if (next.session_id !== sessionId || next.target_id !== targetId) {
      liveTrace.reset();
      lastShotNumber = 0;
      on.current.onSessionChange(next.target_id);
    } else if (status === 'running' && (next.status === 'paused' || next.status === 'ended')) {
      liveTrace.end_episode();
    }
    // FR-SES-004: show the summary when this session ends.
    if (
      next.session_id === sessionId &&
      (status === 'running' || status === 'paused') &&
      next.status === 'ended'
    )
      on.current.onSessionEnd();
    // The cues of the former session have another session clock (FR-MOD-004).
    if (sessionId && next.session_id !== sessionId) {
      signalOutput.sessionChanged();
      formerId = sessionId;
    }
    sessionId = next.session_id;
    targetId = next.target_id;
    status = next.status;
    // Trace samples use the session clock (pauses included).
    liveTrace.advance(next.now_us ?? next.elapsed_us);
    for (const shot of next.shots) {
      if (shot.number > lastShotNumber) liveTrace.observe_shot(shot.t_us);
      lastShotNumber = Math.max(lastShotNumber, shot.number);
    }
    on.current.onSnapshot(next);
    on.current.onSound({ snapshot: next });
    liveTimer.set(next.timer);
    refreshTrace();
  };
  /**
   * The answer of a command. Two answers can come in the other order, and an
   * answer can come after a newer `state`. The stream gives each state in
   * the order of the station, so an older answer has nothing new.
   */
  const acceptAnswer = (answer: Snapshot) => {
    if (newest && answer.session_id === newest.session_id) {
      const older = (key: 'now_us' | 'shots_revision') => (answer[key] ?? 0) < (newest?.[key] ?? 0);
      if (older('now_us') || older('shots_revision')) return;
    } else if (answer.session_id !== null && answer.session_id === formerId) return;
    acceptSnapshot(answer);
  };
  refreshTrace();
  // The stream gives both values too. The first answer counts, and a failed
  // read does not stop the other one (NFR-USA-010).
  const readSession = () =>
    requestJson<Snapshot>('/api/v1/session')
      .then((data) => {
        if (active && sessionId === undefined) acceptSnapshot(data);
      })
      .catch(() => {
        if (!active || sessionId !== undefined) return;
        on.current.onUnavailable();
        later(readSession);
      });
  const readTraceSettings = () =>
    requestJson<TraceSettingsConfig>('/api/v1/settings/trace')
      .then((data) => {
        if (active && !receivedTraceSettings) acceptTraceSettings(data);
      })
      .catch(() => {
        if (!receivedTraceSettings) later(readTraceSettings);
      });
  void readSession();
  void readTraceSettings();

  /** The run of the station that the page knows. */
  let epoch: string | null = null;
  // oosst.v1 client (FR-NET-002, FR-NET-005): handshake, resume after a
  // reconnect, explicit gaps, clock sync and 1 Hz client.perf.
  const stream = new StationStream({
    url: stationSocketUrl(),
    sensors: liveSensors,
    spikeDelay,
    onStatus: (next) => {
      on.current.onStatus(next);
      // Another run of the station can have another library, for example
      // after the restore of a backup.
      if (next.epoch === null || next.epoch === epoch) return;
      if (epoch !== null) on.current.onHistoryChange();
      epoch = next.epoch;
    },
    // FR-MOD-004: a new clock sample can move the time of a scheduled cue.
    onClock: () => signalOutput.clockChanged(),
    onEvent: (event: WireEvent) => {
      if (!active) return;
      if (event.type === 'aim.retract') {
        // FR-DET-009: the station marked a provisional sample as a spike. Remove it.
        if (retractAim(liveTrace, event)) refreshTrace();
      } else if (event.type === 'aim') {
        // FR-DET-010: the flags mark an interpolated join (dashed).
        if (pushAim(liveTrace, event)) refreshTrace();
      } else if (event.type === 'state' && isSnapshot(event.data)) {
        acceptSnapshot(event.data);
      } else if (event.type === 'timer' && isTimerView(event.data)) {
        // FR-LIVE-005: the core timer view, 4 times per second. Only the
        // timer bar reads it, so the live view does not render again.
        liveTimer.set(event.data);
      } else if (event.type === 'history.changed') {
        on.current.onHistoryChange();
      } else if (isNoteEvent(event)) {
        // FR-COACH-005: a note was created, edited or deleted.
        on.current.onNote(event);
      } else if (event.type === 'sound' || event.type === 'sound.updated') {
        // FR-SHOT-010: a decision with its envelope, or a later change of it.
        on.current.onSound({ message: event.data });
      } else if (event.type === 'signal.cue') {
        // FR-MOD-004: schedule the cue at its time on the client clock.
        signalOutput.receive(event.data);
      } else if (event.type === 'shot.updated' || event.type === 'shot.metrics_patch') {
        // Edits, renumbering, follow-through and MPI metrics (FR-NET-010).
        if (liveShots.applyShotMessage(event.type, event.data)) showLiveShots();
        if (event.type === 'shot.metrics_patch') on.current.onMetricsPatch();
      } else if ((event.type === 'shot.created' || event.type === 'shot') && isShot(event.data)) {
        const shot = event.data;
        // FR-TRK-006: in a rapid-fire window the trace takes the next shot.
        const until = (event.data as { more_shots_until_us?: number }).more_shots_until_us;
        liveTrace.observe_shot_in_window(event.t_us ?? shot.t_us, until ?? Number.NaN);
        lastShotNumber = Math.max(lastShotNumber, shot.number);
        refreshTrace();
        if (liveShots.applyShotMessage(event.type, event.data)) showLiveShots();
      } else if (event.type === 'trace_settings' && isRecord(event.data)) {
        receivedTraceSettings = true;
        acceptTraceSettings(event.data as unknown as TraceSettingsConfig, event.t_us ?? 0);
      } else if (event.type === 'correction' && isRecord(event.data)) {
        // FR-CAL-014: the station moved stored samples in scope; move ours too.
        const plan = event.data as { dx_mm: number; dy_mm: number; from_us: number | null };
        liveTrace.translate_from(plan.dx_mm, plan.dy_mm, plan.from_us ?? Number.NaN);
        refreshTrace();
      } else if (event.type === 'trigger' && isRecord(event.data)) {
        const decision = event.data as {
          accepted: boolean;
          reason: string;
          reason_code?: string | null;
          level_dbfs?: number;
        };
        // Without a session, no sound can be a shot, and the microphone
        // settings still show the sound (A10). A session that waits for
        // Start has the same reason code: there the user can miss a shot.
        const waitsForStart = status === 'created';
        if (!decision.accepted && (decision.reason_code !== 'no_session' || waitsForStart))
          on.current.onRejectedTrigger({
            reason: decision.reason,
            level: decision.level_dbfs,
            id: event.seq ?? Date.now(),
          });
      } else if (event.type === 'perf' && isRecord(event.data)) {
        // FR-NET-005: the station perf channel feeds the footer (1 Hz).
        on.current.onPerf({ ...(event.data as Omit<StationPerf, 'received_ms'>), received_ms: Date.now() });
      } else if (event.type === 'tracking_lost') {
        liveTrace.observe_absence(event.t_us ?? 0);
        refreshTrace();
      } else if (isPairingEvent(event.type)) {
        // FR-UI-004: only owner connections receive pairing events (docs/17 §4.8).
        const pairing = { type: event.type, data: isRecord(event.data) ? event.data : {} };
        announcePairingEvent(pairing);
        on.current.notify(pairingToast(pairing, event.seq));
      } else if (event.type === 'error') {
        announceStationError((event.data as { message?: string })?.message ?? t('app.stationError'));
      } else if (event.type === 'gap') {
        // A missed `shot` or `state` message: load the shot list again.
        liveShots.gap(event.ch);
        if (event.ch === 'state') on.current.onHistoryChange();
        liveTrace.break_path();
        refreshTrace();
        announceStationError(t('app.liveStreamGapWas'));
      }
    },
  });
  signalOutput.attach(stream);
  stream.start();

  return {
    trace: liveTrace,
    stream,
    /** Takes the answer of a command as the new state, when it is not older than the shown one. */
    accept: acceptAnswer,
    /** Tells if a view shows the live trace. */
    setVisible: (visible: boolean) => traceRefresh.setVisible(visible),
    /** The shots and the centres that the live metrics use. */
    setShots(next: typeof shown) {
      shown = next;
      refreshTrace();
    },
    setTarget(target: Target) {
      liveTrace.configure_target_json(JSON.stringify(target));
      refreshTrace();
    },
    setControlMs(controlMs: number) {
      try {
        liveTrace.set_control_ms(controlMs);
      } catch {
        // Stored preferences are validated against the same schema range.
      }
      refreshTrace();
    },
    setMetricSettings(json: string) {
      liveTrace.set_metric_settings_json(json);
      refreshTrace();
    },
    stop() {
      active = false;
      signalOutput.attach(null);
      traceRefresh.dispose();
      stream.stop();
      liveView.set(null);
      liveTrace.free();
    },
  };
}
