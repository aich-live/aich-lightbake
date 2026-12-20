<!-- Inspect the two nearest sun gains without requiring WebGL.
     Mirror the symmetric directions in the worked example. -->
<script setup lang="ts">
import { computed, ref } from "vue"
import { manifest, weights } from "../dist/index.js"

const x = ref(0)
const asset = { bytes: 120, sha256: "a".repeat(64) }
const bundle = manifest.parse({
  version: 1, encoding: "uastc-hdr-4x4-zstd",
  size: 256, samples: 16, scene: asset,
  groups: [-1, 1].map(v => ({ ...asset, kind: "sun", id: String(v), direction: [v, 1, 0] })),
})
const gains = computed(() => weights(bundle, {
  sky: 0, sun: 2, direction: [x.value, 1, 0], lamps: {},
}))
</script>

<template>
  <label>Sun direction X
    <input v-model.number="x" type="range" min="-1" max="1" step="0.01" />
    {{ x.toFixed(2) }}
  </label>
  <p>Left gain {{ gains[0].toFixed(2) }} · Right gain {{ gains[1].toFixed(2) }}</p>
</template>
