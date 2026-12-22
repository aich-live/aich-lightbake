<script setup>
import LivingRoom from './LivingRoom.vue'
</script>

# aich-lightbake

Bake diffuse light into a static glTF scene once, then change daylight and dim lamps in three.js.

[Examples](./examples.md) · [Guide](./guide.md) · [API](./api.md) · [Changelog](./changelog.md)

<LivingRoom />

Move the clock past sunset to see where each lamp casts light on the sofa and rug.
This 6 × 6 m living room uses three morning sun directions at the east window.
The clock follows an illustrative daylight curve.

## Why use it

<!--@include: ../README.md#why-->

## Performance

<!--@include: ../README.md#performance-->

## Install

Build the library and the native baker [from source](https://github.com/aich-live/aich-lightbake#install)
with Node.js 22.18 or later and stable Rust. Prebuilt bakers are on
[GitHub Releases](https://github.com/aich-live/aich-lightbake/releases).

## Set the sky gain

<!--@include: ../README.md#quick-->
