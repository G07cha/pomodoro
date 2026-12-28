import type { TimerMode } from '~bindings/TimerMode';
import type { TimerStatePayload } from '~bindings/TimerStatePayload';

import { Duration } from '../../utils/duration';
import { invoke, listen } from '../../utils/tauri-events';

const SESSIONS_BEFORE_LONG_RELAX = 4;

export class TimerService {
  private _mode: TimerMode = 'Work';
  private _cycle = 0;
  private _duration: Duration = new Duration(0);
  private _remaining: Duration = new Duration(0);
  private _isRunning = false;
  private _isEnded = false;
  private stateListeners: (() => void)[] = [];

  constructor() {
    listen<TimerStatePayload>('timer-state', ({ payload }) =>
      this.setState(payload),
    );
  }

  /**
   * Requests the current state, events could be missed if the page was
   * suspended while the window was hidden
   */
  sync = async () =>
    this.setState(await invoke<TimerStatePayload>('get_timer_state'));

  onStateChange = (listener: () => void) => {
    this.stateListeners.push(listener);
  };

  onTick = (listener: () => void) =>
    listen<number>('timer-tick', ({ payload: timeSecs }) => {
      // The tick could arrive before or after the state it belongs to
      if (this._isRunning) {
        this._remaining = Duration.fromSecs(timeSecs);
        listener();
      }
    });

  toggle = () => invoke('toggle_timer');

  reset = () => invoke('reset_timer');

  private setState(state: TimerStatePayload) {
    this._mode = state.mode;
    this._cycle = state.cycle;
    this._duration = Duration.fromSecs(state.duration_secs);
    this._remaining = Duration.fromSecs(state.remaining_secs);
    this._isRunning = state.is_running;
    this._isEnded = state.is_ended;

    for (const listener of this.stateListeners) {
      listener();
    }
  }

  get duration() {
    return this._duration;
  }

  get mode() {
    return this._mode;
  }

  get cycle() {
    return this._cycle;
  }

  /**
   * Number of work sessions completed since the last long break, all of them
   * are included during the long break itself
   */
  get completedSessions() {
    const isLongRelax =
      this._mode === 'Relax' &&
      this._cycle > 0 &&
      this._cycle % SESSIONS_BEFORE_LONG_RELAX === 0;

    return isLongRelax
      ? SESSIONS_BEFORE_LONG_RELAX
      : this._cycle % SESSIONS_BEFORE_LONG_RELAX;
  }

  get remaining() {
    return this._remaining;
  }

  /**
   * Elapsed part of the duration in percents
   */
  get progress() {
    return this._duration.secs === 0
      ? 0
      : (1 - this._remaining.secs / this._duration.secs) * 100;
  }

  get isRunning(): boolean {
    return this._isRunning;
  }

  /**
   * Whether the timer was started and can be continued
   */
  get isPaused(): boolean {
    return (
      !this._isRunning &&
      !this._isEnded &&
      this._remaining.secs < this._duration.secs
    );
  }
}
