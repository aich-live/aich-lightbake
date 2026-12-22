<!-- Show the baked view while the worker loads. Keep at most one frame
     in flight and send the newest settings when it finishes. -->
<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue"
import { withBase } from "vitepress"
import { lighting } from "./lighting.mjs"

const canvas = ref<HTMLCanvasElement>()
const minutes = ref(8 * 60)
const levels = reactive({ reading: 100, west: 50, east: 75 })
const lamps = { reading: "Reading lamp", west: "West pendant", east: "East pendant" }
const clock = computed(() => [Math.floor(minutes.value / 60), minutes.value % 60]
  .map(n => String(n).padStart(2, "0")).join(":"))
const state = computed(() => lighting(minutes.value, levels))
const elapsed = ref<number>()
const failed = ref(false)
let worker: Worker | undefined
let busy = true
let pending = true

function submit() {
  if (!pending || busy || !worker) return
  pending = false
  busy = true
  worker.postMessage({ state: state.value })
}
watch(state, () => {
  pending = true
  submit()
})

function stop() {
  worker?.terminate()
  worker = undefined
}
function fallback() {
  failed.value = true
  stop()
}
onBeforeUnmount(stop)
onMounted(() => {
  try {
    const surface = canvas.value!.transferControlToOffscreen()
    const base = new URL(withBase("/room/"), location.href).href
    worker = new Worker(new URL("./living.worker.ts", import.meta.url), { type: "module" })
    worker.onerror = fallback
    worker.onmessage = ({ data }) => {
      if (data.failed) return fallback()
      if (!data.ready) elapsed.value = data.ms
      busy = false
      submit()
    }
    worker.postMessage({ canvas: surface, base }, [surface])
  } catch {
    fallback()
  }
})
</script>

<template>
  <section class="living" aria-label="Living room lighting">
    <div class="frame">
      <img v-if="elapsed == null || failed" src="../lab/sheet.png" alt="Baked view of the sofa and rug">
      <canvas v-show="elapsed != null && !failed" ref="canvas" width="1152" height="720"
        role="img" :aria-label="'Living room at ' + clock" />
    </div>
    <p v-if="failed" role="status">
      Still image. The live view needs the room files, HTTPS, WebGL 2 and OffscreenCanvas.
    </p>
    <template v-else>
      <div class="controls">
        <label>Time of day <span>{{ clock }}</span>
          <input v-model.number="minutes" type="range" min="360" max="1320" step="5"
            :aria-valuetext="clock">
        </label>
        <label v-for="(name, id) in lamps" :key="id">{{ name }} <span>{{ levels[id] }}%</span>
          <input v-model.number="levels[id]" type="range" min="0" max="100"
            :aria-valuetext="levels[id] + '%'">
        </label>
      </div>
      <p v-if="elapsed == null" role="status">Loading the live view…</p>
      <p v-else>CPU time to update lighting and submit the frame · {{ elapsed.toFixed(2) }} ms</p>
    </template>
  </section>
</template>

<style scoped>
.living {
  background: var(--vp-c-bg-soft);
  border-radius: 12px;
  overflow: hidden;
  font-size: 14px;
  font-variant-numeric: tabular-nums;
}
.frame { position: relative; aspect-ratio: 8 / 5; overflow: hidden; }
.frame canvas { display: block; width: 100%; }
.frame img { position: absolute; width: 300%; max-width: none; right: 0; top: -10%; }
.controls { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px 24px; padding: 16px; }
label { display: flex; flex-wrap: wrap; justify-content: space-between; }
input { width: 100%; margin: 0; height: 32px; accent-color: var(--vp-c-brand-1); cursor: pointer; }
input:focus-visible { outline: 2px solid var(--vp-c-brand-1); }
.living p { margin: 0; padding: 8px 16px 12px; color: var(--vp-c-text-2); line-height: 1.5; }
@media (max-width: 480px) {
  .controls { grid-template-columns: 1fr; gap: 0; padding: 12px 16px 0; }
}
</style>
