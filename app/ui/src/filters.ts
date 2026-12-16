// Filters of the bank lines: kept while the screen is redrawn and from one year to the next.
import { ref } from 'vue';

export const filterText = ref('');
export const filterWhat = ref<string[]>([]);
export const openGroups = ref<string[]>([]); // assignment groups unfolded in the list
