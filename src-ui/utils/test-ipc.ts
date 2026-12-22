import { mockIPC } from '@tauri-apps/api/mocks';

// Re-export for convenience
export { clearMocks } from '@tauri-apps/api/mocks';
const ipcListeners: Record<string, number[]> = {};

const runCallback = (id: number, data: unknown) =>
  (
    window as unknown as {
      __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void };
    }
  ).__TAURI_INTERNALS__.runCallback(id, data);

const pendingCommands: Record<
  string,
  {
    response?: unknown;
    onComplete: (value: unknown) => void;
  }[]
> = {};

// biome-ignore lint/suspicious/noExplicitAny: This is a test utility
type MockIPCResponse = Promise<any>;

export const setupIPCMock = () => {
  mockIPC((command, args) => {
    if (
      args &&
      'handler' in args &&
      typeof args.event === 'string' &&
      command === 'plugin:event|listen'
    ) {
      ipcListeners[args.event] = [
        ...(ipcListeners[args.event] ?? []),
        args.handler as number,
      ];
      return Promise.resolve() as MockIPCResponse;
    }

    const matchingHandler = pendingCommands[command]?.pop();

    if (matchingHandler) {
      setTimeout(() => matchingHandler?.onComplete(args));
      return Promise.resolve(matchingHandler?.response) as MockIPCResponse;
    }

    return Promise.resolve() as MockIPCResponse;
  });
};

export const emitEvent = (name: string, payload: unknown) => {
  const listeners = ipcListeners[name];

  if (Array.isArray(listeners) === false) {
    console.warn(`No listeners found for "${name}" event`);
    return;
  }

  for (const listener of listeners) {
    runCallback(listener, { payload });
  }
};

export const mockCommand = (command: string, response?: unknown) =>
  new Promise((resolve) => {
    pendingCommands[command] = [
      ...(pendingCommands[command] ?? []),
      {
        response,
        onComplete: resolve,
      },
    ];
  });
