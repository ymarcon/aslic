<!-- An amount coloured by its sign: + credit (green), − owes (red). -->
<template><span :class="sign(v)">{{ money(v) }}</span></template>

<script setup lang="ts">
import { money, sign } from 'src/format';
defineProps<{ v: string | number }>();
</script>
