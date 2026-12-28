import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';

import type { TimerMode } from '~bindings/TimerMode';
import type { TimerStatePayload } from '~bindings/TimerStatePayload';

import { Duration } from '../../utils/duration';
import {
  clearMocks,
  emitEvent,
  mockCommand,
  setupIPCMock,
} from '../../utils/test-ipc';

import { TimerService } from './timer.service';

describe('Timer service', () => {
  beforeEach(() => {
    setupIPCMock();
  });

  afterEach(() => {
    clearMocks();
  });

  const state: TimerStatePayload = {
    mode: 'Work',
    cycle: 0,
    is_running: true,
    is_ended: false,
    duration_secs: 100,
    remaining_secs: 100,
  };

  test('requests remote timer state on sync', async () => {
    mockCommand('get_timer_state', {
      ...state,
      mode: 'Relax',
      cycle: 3,
      remaining_secs: 25,
    } satisfies TimerStatePayload);
    const onStateChangeSpy = vi.fn();

    const timerService = new TimerService();
    timerService.onStateChange(onStateChangeSpy);
    await timerService.sync();

    expect(onStateChangeSpy).toBeCalledTimes(1);
    expect(timerService.mode).toBe('Relax');
    expect(timerService.cycle).toBe(3);
    expect(timerService.duration).toEqual(Duration.fromSecs(100));
    expect(timerService.remaining).toEqual(Duration.fromSecs(25));
    expect(timerService.progress).toBe(75);
  });

  test('updates state on event', () => {
    const onStateChangeSpy = vi.fn();

    const timerService = new TimerService();
    timerService.onStateChange(onStateChangeSpy);
    emitEvent('timer-state', state);

    expect(onStateChangeSpy).toBeCalledTimes(1);
    expect(timerService.isRunning).toBe(true);
  });

  test('updates remaining time on tick', () => {
    const onTickSpy = vi.fn();

    const timerService = new TimerService();
    timerService.onTick(onTickSpy);

    emitEvent('timer-tick', 10);
    expect(onTickSpy).not.toBeCalled();

    emitEvent('timer-state', state);
    emitEvent('timer-tick', 10);
    expect(onTickSpy).toBeCalledTimes(1);
    expect(timerService.remaining).toEqual(Duration.fromSecs(10));
  });

  test.each<[string, Partial<TimerStatePayload>, boolean]>([
    ['not started', { is_running: false }, false],
    ['running', { remaining_secs: 50 }, false],
    ['paused', { is_running: false, remaining_secs: 50 }, true],
    ['over', { is_running: false, is_ended: true, remaining_secs: 0 }, false],
  ])('tells if %s timer is paused', (_, changes, expected) => {
    const timerService = new TimerService();
    emitEvent('timer-state', { ...state, ...changes });

    expect(timerService.isPaused).toBe(expected);
  });

  test.each<[TimerMode, number, number]>([
    ['Work', 0, 0],
    ['Relax', 1, 1],
    ['Work', 3, 3],
    ['Relax', 4, 4],
    ['Work', 4, 0],
    ['Relax', 5, 1],
    ['Relax', 8, 4],
  ])(
    'counts sessions since the long break (%s, cycle %i)',
    (mode, cycle, expected) => {
      const timerService = new TimerService();
      emitEvent('timer-state', { ...state, mode, cycle });

      expect(timerService.completedSessions).toBe(expected);
    },
  );
});
