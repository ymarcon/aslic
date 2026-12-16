// Runs a command that changes the folder and tells the user how it went.
import { Dialog, Notify } from 'quasar';
import { useAccounts } from 'src/stores/accounts';
import { message } from 'src/format';

/** true when done; on failure the error is shown and false returned (the form keeps what was typed). */
export async function run(cmd: string, args: Record<string, unknown>, done: string): Promise<boolean> {
  try {
    await useAccounts().write(cmd, args);
    Notify.create({ type: 'positive', message: done });
    return true;
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e), multiLine: true, timeout: 0, closeBtn: 'Fermer' });
    return false;
  }
}

/** Asks a yes/no question (the message may have several lines). */
export const confirm = (title: string, message: string, ok = 'OK') =>
  new Promise<boolean>((done) =>
    Dialog.create({ title, message, class: 'pre-line', cancel: { label: 'Annuler', flat: true }, ok: { label: ok, unelevated: true }, persistent: true })
      .onOk(() => done(true)).onCancel(() => done(false)));
