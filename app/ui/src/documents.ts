// Documents of the year: supporting documents (invoices, receipts, in justificatifs/) and bank
// statements (releves/): upload and open.
import { Notify } from 'quasar';
import { open } from '@tauri-apps/plugin-dialog';
import { read } from 'src/api';
import { message } from 'src/format';
import { useAccounts } from 'src/stores/accounts';

export type Kind = 'justificatifs' | 'releves';

/** Asks for files (PDFs or images; PDFs only for statements) and copies them into the year; returns their names there ([] if none). */
export async function addDocuments(kind: Kind = 'justificatifs'): Promise<string[]> {
  const files = await open(kind === 'releves'
    ? { title: 'Relevés bancaires (PDF)', multiple: true, filters: [{ name: 'PDF', extensions: ['pdf'] }] }
    : { title: 'Justificatifs (PDF ou images)', multiple: true,
      filters: [{ name: 'PDF ou image', extensions: ['pdf', 'png', 'jpg', 'jpeg', 'webp', 'gif'] }] });
  if (!files?.length) return [];
  const a = useAccounts();
  try {
    const names = await read<string[]>('add_documents', { dir: a.dir, year: a.year, kind, files });
    Notify.create({ type: 'positive', message: `${names.length} fichier(s) ajouté(s).` });
    return names;
  } catch (e) {
    Notify.create({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' });
    return [];
  } finally {
    await a.reload();
  }
}

/** Opens a document in the system viewer. */
export function openDocument(name: string, kind: Kind = 'justificatifs') {
  const a = useAccounts();
  read('open_document', { dir: a.dir, year: a.year, kind, name }).catch((e) =>
    Notify.create({ type: 'negative', message: message(e), timeout: 0, closeBtn: 'Fermer' }));
}
