import { AbilityConstant, UIAbility, Want } from '@kit.AbilityKit';
import { window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x0000;
const TAG = 'P0NIC';

export default class EntryAbility extends UIAbility {
  onCreate(_want: Want, _launchParam: AbilityConstant.LaunchParam): void {
    hilog.info(DOMAIN, TAG, 'P0NIC EntryAbility onCreate');
  }

  onWindowStageCreate(windowStage: window.WindowStage): void {
    windowStage.loadContent('pages/Index', (err) => {
      if (err.code) {
        hilog.error(DOMAIN, TAG, 'Failed to load Index: %{public}s', JSON.stringify(err));
        return;
      }
      windowStage.getMainWindow().then((win) => {
        win.setWindowLayoutFullScreen(true).catch(() => {});
        win.setWindowSystemBarEnable([]).catch(() => {});
        win.setWindowKeepScreenOn(true).catch(() => {});
      }).catch(() => {});
    });
  }
}
