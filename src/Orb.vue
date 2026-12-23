<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import type { Phase } from "./call";
/** Sphere of linked points that breathes with the voice. */
const props = defineProps<{ phase: Phase; level: number }>();
const canvas = ref<HTMLCanvasElement>();
const SIZE = 300;
const count = 150;
const points = Array.from({ length: count }, (_, i) => {
  const y = 1 - (2 * (i + 0.5)) / count, r = Math.sqrt(1 - y * y), a = i * 2.399963;
  return { x: Math.cos(a) * r, y, z: Math.sin(a) * r, seed: (i * 7919) % 100 };
});
const near: [number, number][] = [];
for (let i = 0; i < count; i++)
  for (let j = i + 1; j < count; j++) {
    const [p, q] = [points[i], points[j]];
    if ((p.x - q.x) ** 2 + (p.y - q.y) ** 2 + (p.z - q.z) ** 2 < 0.075) near.push([i, j]);
  }
const speed: Record<Phase, number> = { starting: 0.3, muted: 0.05, ready: 0.18, hearing: 0.35, thinking: 1.1, working: 0.8, speaking: 0.4, confirm: 0.15 };
let frame = 0, last = 0, turn = 0, swell = 0;
function draw(time: number) {
  frame = requestAnimationFrame(draw);
  if (time - last < 33) return;
  const step = Math.min(0.1, (time - last) / 1000);
  last = time;
  const c = canvas.value?.getContext("2d");
  if (!c || !canvas.value) return;
  turn += step * speed[props.phase];
  const voice = props.phase === "speaking" ? 0.35 + 0.3 * Math.abs(Math.sin(time / 170) * Math.sin(time / 410)) : props.phase === "muted" ? 0 : props.level;
  swell += (voice - swell) * 0.3;
  const style = getComputedStyle(canvas.value);
  c.clearRect(0, 0, SIZE, SIZE);
  c.fillStyle = c.strokeStyle = style.color;
  const sin = Math.sin(turn), cos = Math.cos(turn);
  const flat = points.map((p) => {
    // Neighbours move together, so the sphere ripples instead of breaking apart.
    const wave = 1 + swell * 0.24 * Math.sin(time / 150 + p.y * 3.2 + p.x * 2.1) + 0.02 * Math.sin(time / 900 + p.seed);
    const x = (p.x * cos + p.z * sin) * wave, z = (p.z * cos - p.x * sin) * wave;
    return { x: SIZE / 2 + x * 104, y: SIZE / 2 + p.y * wave * 104, near: (z + 1.3) / 2.6 };
  });
  c.lineWidth = 0.8;
  for (const [i, j] of near) {
    c.globalAlpha = Math.max(0, Math.min(1, 0.05 + 0.3 * flat[i].near * flat[j].near + swell * 0.15));
    c.beginPath();
    c.moveTo(flat[i].x, flat[i].y);
    c.lineTo(flat[j].x, flat[j].y);
    c.stroke();
  }
  for (const p of flat) {
    c.globalAlpha = Math.max(0.1, Math.min(1, 0.15 + p.near));
    c.beginPath();
    c.arc(p.x, p.y, 1 + 1.6 * p.near + swell, 0, 7);
    c.fill();
  }
  c.globalAlpha = 1;
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) cancelAnimationFrame(frame);
}
onMounted(() => (frame = requestAnimationFrame(draw)));
onUnmounted(() => cancelAnimationFrame(frame));
</script>
<template><canvas ref="canvas" class="orb" :class="phase" :width="SIZE" :height="SIZE" aria-hidden="true"></canvas></template>
