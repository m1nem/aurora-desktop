import { getCurrentWindow } from '@tauri-apps/api/window';

export type TitleBarMode = 'custom' | 'native';

let decorationQueue: Promise<void> = Promise.resolve();

export function applyTitleBarMode(mode: TitleBarMode): Promise<void> {
  const request = decorationQueue.then(() =>
    getCurrentWindow().setDecorations(mode === 'native')
  );
  decorationQueue = request.catch(() => {});
  return request;
}
