<script setup>
import { data as hasRoom } from './room.data'
import SunMix from './SunMix.vue'
</script>

# Examples

## Afternoon study

The study has an east window, a reading lamp and two pendants. Compare the reference render,
dynamic lights and baked lightmaps for the same camera views.

![Reference, dynamic lighting and baked study](../lab/sheet.png)

<div v-if="hasRoom">
  <p>Move the sun across the window. Turn the sky and sun down to isolate the lamp circuits.
  The room needs WebGL 2 and a secure context.</p>
  <iframe src="/room/index.html" title="Interactive study lighting" width="100%" height="780" />
</div>

## Sun interpolation

Slide between two directions with a total gain of 2. This calculation also works without WebGL.

<SunMix />

## Worked examples

<!--@include: ../README.md#worked-->

<!--@include: ../README.md#sources-->
