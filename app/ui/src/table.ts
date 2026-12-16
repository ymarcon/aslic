// Column definitions for QTable: sortable, amounts right-aligned and sorted as numbers.
import type { QTableColumn } from 'quasar';
import { money } from 'src/format';

type Field<T> = keyof T & string | ((row: T) => unknown);
/** Text column. */
export const text = <T>(name: string, label: string, field: Field<T>, extra: Record<string, unknown> = {}): QTableColumn =>
  ({ name, label, field: field as QTableColumn['field'], align: 'left', sortable: true, ...extra }) as QTableColumn;
/** Amount column (shown as euros). */
export const amount = <T>(name: string, label: string, field: Field<T> = name as Field<T>, extra: Record<string, unknown> = {}): QTableColumn =>
  ({ name, label, field: field as QTableColumn['field'], align: 'right', sortable: true, format: (v: unknown) => money(v as string),
    sort: (a: unknown, b: unknown) => Number(a) - Number(b), ...extra }) as QTableColumn;
/** Date shown dd/mm/yyyy, sorted by date. */
export const date = <T>(name: string, label: string, field: Field<T>): QTableColumn =>
  text(name, label, field, { sort: (a: string, b: string) => a.split('/').reverse().join().localeCompare(b.split('/').reverse().join()) });
