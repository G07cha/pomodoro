import {
  disableAnimationsWhenInactive,
  disableContextMenu,
} from '../../utils/dom';
import * as theme from '../../utils/theme';
import * as time from '../../utils/time';

import { TimerService } from './timer.service';
import { TimerUIController, UIState } from './timer.view';

theme.followSystemTheme();
disableAnimationsWhenInactive();
disableContextMenu();

const timerService = new TimerService();
const timerUI = new TimerUIController();

const renderProgress = () => {
  timerUI.setText(time.formatTime(timerService.remaining));
  timerUI.setProgress(timerService.progress);
};

timerUI.setUIState(UIState.Reset);

timerService.onTick(renderProgress);

timerService.onStateChange(() => {
  renderProgress();
  timerUI.setMode(timerService.mode);
  timerUI.setCycle(timerService.completedSessions);

  // Goes last because it hides time and cycles when the timer is not running
  if (timerService.isRunning) {
    timerUI.setUIState(UIState.Running);
  } else {
    timerUI.setUIState(timerService.isPaused ? UIState.Paused : UIState.Reset);
  }
});

timerService.sync();

document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') {
    timerService.sync();
  }
});

timerUI.onPlayClick(() => timerService.toggle());
timerUI.onRestartClick(() => timerService.reset());

window.addEventListener('click', () => {
  if (timerService.isRunning) {
    timerService.toggle();
  }
});
