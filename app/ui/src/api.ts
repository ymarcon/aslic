// Calls to the Rust commands (app/src/main.rs). Reads go through `read`; commands that change
// the folder go through the store's `write`, which refreshes the screen and the undo button after.
import { invoke } from '@tauri-apps/api/core';

export const read = <T>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);
