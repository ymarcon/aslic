// Shapes of what the Rust commands return. Amounts are decimals sent as strings.
export type Amount = string;

export interface Member {
  id: string; name: string; permille: string; opening: Amount; paid: Amount; transfers: Amount;
  call: Amount; due: Amount; charge: Amount; closing: Amount;
}
export interface Category {
  id: string; group: string; label: string; budget: Amount; realized: Amount; prev_budget: Amount; prev_realized: Amount;
}
export interface RawEntry {
  date: string; label: string; amount: Amount; member?: string; category?: string; settles?: string | string[]; note?: string; documents?: string[];
}
export interface Suggestion { label: string; why: string; entry: RawEntry }
export interface Entry {
  idx: number; raw: RawEntry; date: string; label: string; amount: Amount; what: string; todo: boolean; note?: string | null;
  suggest?: Suggestion | null;
}
export interface Payable {
  id: string; label: string; category: string; category_label: string; exercice: number; amount: Amount; editable: boolean;
}
export interface Transfer { idx: number; raw: unknown; date: string; label: string; from: string; to: string; amount: Amount }
export interface Options {
  members: { id: string; name: string }[];
  categories: { id: string; label: string }[];
  debts: { id: string; label: string; exercice: number; amount: Amount }[];
}
export interface Summary {
  year: number; errors: string[]; closed: boolean; ag_date: string | null; has_prev: boolean; prev_closed: boolean;
  has_next: boolean; next_closed: boolean; provisional: boolean; bank_opening: Amount; bank: Amount;
  gap_opening: Amount; gap: Amount; budget_total: Amount; realized_total: Amount; members: Member[];
  categories: Category[]; payables: Payable[]; entries: Entry[]; transfers: Transfer[]; todo: number;
  carry: string[]; options: Options;
  documents: Doc[];
  /** file names of the bank statements of the year */
  statements: string[];
}
/** A supporting document of the year and the bank line (idx) it is linked to. */
export interface Doc { name: string; entry: number | null }
export interface YearFigures {
  year: number; closed: boolean; budget: Amount; realized: Amount; groups: { label: string; amount: Amount }[];
  bank: Amount; balances: Amount; debts: Amount;
  winter: { group: string; temperature: number } | null;
}
