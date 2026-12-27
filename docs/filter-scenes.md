# Filter scenes

`worldFilter` averages light over nearby texels, so it can carry light across an edge that should
stay sharp. Twelve constructed rooms measure this. Each one is baked with the filter, and its named
places are baked without it. Both bakes use the same groups: a sky, a sun, a lamp and in two rooms
a second, low sun.

## Scenes

The room is 4 × 2.6 × 3 m with one window of 2 × 1.2 m. The walls and slabs are 15 cm thick.

| Scene | What it shows | Known ratios in 0.2.0 | Issue |
| --- | --- | --- | --- |
| `cupboard` | Two 18 mm doors, 1.5 mm in front of a frame. A strip of frame 4 cm wide lies open between the doors. | 0.63 to 1.35 | [#3] |
| `architrave12` | Door architraves 12 mm thick, with the edge of a sun patch 5 to 8 cm beside theirs. | 0.15 to 1.10 | [#3] |
| `architrave18` | The same, 18 mm thick. | 0.79 to 1.23 | [#3] |
| `panels9` | A rug and two wall boards 9 mm thick, with the edge of a sun patch 6 cm beside theirs. | 0.70 to 1.54 | [#3] |
| `panels11` | The same, 11 mm thick. A rule with a limit near 1 cm gives the two rooms different figures. | 0.64 to 1.43 | [#3] |
| `skirting12` | A skirting board 12 mm thick and 8 cm high on all walls. | 0.75 to 1.32 | [#3] |
| `tiles30` | Floor tiles of 30 cm whose tops differ by up to 1.9 mm. | 0.71 to 0.78 | [#3] |
| `finish10` | Three walls with a 10 mm finish. The floor slab runs on below the walls. | 1.22 and 1.95 | [#6] |
| `sealed10` | The same finish in a room without an opening. All light on its floor is a fault. | | |
| `terrace15` | The floor slab runs on outdoors. A 15 mm skirting board stands inside. | 4.87 and 8.43 | [#6] |
| `plain` | The room without a thin part. | | |
| `slabs` | A floor of two slabs that meet in one plane. | | |

The rooms are baked at atlas widths 256 and 512, with texels of about 8 and 4 cm. The joints
between the tiles need 512.

The filtered bake has 256 samples, `"worldFilter": {"radius": 0.3}` and `"fillBuried": false`, so
that only the filter fills the texels inside a solid. The places have 1024 samples. Everything
else has its default.

## Run

```sh
scripts/filter-scenes.sh                    # all scenes
scripts/filter-scenes.sh cupboard plain     # named scenes
scripts/filter-scenes.sh --record cupboard  # store new figures for named scenes, or for all
```

`cargo test --release` runs the quick set: `cupboard`, `skirting12`, `finish10` and `sealed10` at
width 256, compared with the stored light without the filter. A debug build skips it.

## Read the table

- **open** is the light without the filter. Each place is a thin invisible quad with its own
  texels, so neither smoothing nor partly covered texels change it.
- **filtered** is the mean of the filtered map over the same rectangle, read between texels as a
  renderer does.
- **ratio** is filtered divided by open, and 1 is correct. It is missing where no light arrives
  without the filter. **stored** is the ratio measured with 0.2.0, from
  [`reference.tsv`](../crates/baker/tests/filter/reference.tsv).
- At a place named after an *edge*, *joint* or *step* both values are contrasts: light on the
  part divided by light on the surface beside it, each over a strip from 1 to 3 cm from the edge.
  A wrong contrast is a visible line.
- **known** names the issue for a fault of 0.2.0 where the shift is larger than the tolerance:
  [#3] at thin parts, and [#6] for the sun in two shaded strips.

## Better or worse

The shift of a row is the absolute logarithm of its ratio. Where no light arrives without the
filter, as in `sealed10`, it is the filtered light itself. A row is **better** when its shift is
smaller than the stored one by more than the tolerance, **worse** when it is larger by more than
the tolerance, and otherwise the **same**. Any worse row fails the run. A change is better when it
improves rows that name an issue and makes no row worse.

The stored figures come from x86_64 Linux: on other platforms the table is printed and no row fails
the run, until a run there shows the same figures within the tolerance.

The tolerance of a row is measured. The packed atlas is baked in nine other positions of a larger
atlas. The texels cover the same areas there and get other random numbers. The tolerance is the
range of the ten logarithms, and at least 1/128, the coarsest step between two values of an RGBE
map. The number of threads does not change a map; `--record` checks that.

Ten bakes give no upper bound. In an eleventh position 13 of the 493 rows left their tolerance,
nine of them to worse, and none changed by more than 1.6 times it. A change to the filter alone
keeps the random numbers, so a larger change comes from the filter.

## Limits

- The figures hold for these texel positions. Another atlas layout moves them, so a change to
  packing or sampling needs new stored figures before the filter is judged.
- With the default `"fillBuried": true`, 0.2.0 leaves the tolerance at 47 rows of `cupboard` and
  `skirting12`, and at none of `finish10`, `sealed10` and `terrace15`. At width 256 the front of the
  skirting board has a lamp ratio of 1.05 then, not 0.76. So part of what is marked [#3] in
  these two rooms depends on `fillBuried`.
- The filter reaches 0.3 m. It softens the edge of a sun patch and the shade in a corner in every
  room, `plain` included. Of these shifts only the two in [#6] name an issue.

[#3]: https://github.com/aich-live/aich-lightbake/issues/3
[#6]: https://github.com/aich-live/aich-lightbake/issues/6

## Sampling the cupboard gap

Run `cargo test --locked --release --test filter -- --exact thin::cupboard_sampling --nocapture`
to check how the packed atlas samples the frame between the cupboard doors. This check reads the
packed coordinates before interpolation. One sample and zero bounces suffice to obtain the layout.

The gap is 40 mm wide. Its central 20 mm is the measurement strip, between heights 0.30 and 1.20 m.
At width 256 there is no texel centre in that part of the gap. At width 512 there are 28 centres in the
strip on the measured platform. A coarse reading therefore depends on neighbouring texels even with
more rays per texel. A change that cuts off those neighbours can leave a dark frame and amplify both
door-to-frame ratios. The finer map measures a directly sampled strip.

Keep both conditions when changing the atlas layout. Check the sampling before replacing the stored
figures. The centre counts describe geometry only. The original light comparisons still decide whether
a filter improves a scene.

## Light in a sealed room

The `bake::sealed_sheet` test places an unlit panel under a single sheet. A lit panel sits outside,
above a solid roof. The back of the sheet alone is insufficient evidence that the lower panel
lies inside a solid. In this case the filter searches at most three local texel widths for a
replacement. A point enclosed by solid geometry still uses the original search, including at
touching wall and finish layers. The distance bound cannot establish visibility through every
wall thinner than that distance.

## Shaded strips near the west wall

To reproduce [#6], run `scripts/filter-scenes.sh --shade` for all three scenes or
`scripts/filter-scenes.sh --shade terrace15` for one. The command takes minutes and leaves
`reference.tsv` unchanged. The ordinary comparison still uses 30 cm and the original atlas widths.

The strip is 1 to 3 cm from the west wall. It is outside in `terrace15` and inside in `finish10`
and `plain`. The latter two have a 10 mm wall finish and no finish respectively. The measurements
use the sun group, 256 samples per filtered texel and `fillBuried: false`. The probe is the same
unfiltered 1,024-sample reading for all nine settings in each scene.

The three right columns show filtered light divided by the probe reading on Linux x86-64.
A value of 1 means agreement. Width is in texels and the column headings give the filter radius.

| Scene | Width | Probe | 30 cm | 15 cm | 7.5 cm |
| --- | ---: | ---: | ---: | ---: | ---: |
| terrace15 | 256 | 0.001518 | 8.434 | 3.966 | 2.411 |
| terrace15 | 512 | 0.001518 | 4.866 | 1.669 | 1.246 |
| terrace15 | 1024 | 0.001518 | 4.825 | 1.648 | 1.258 |
| finish10 | 256 | 0.006561 | 1.952 | 1.311 | 1.187 |
| finish10 | 512 | 0.006561 | 1.218 | 0.920 | 0.800 |
| finish10 | 1024 | 0.006561 | 1.295 | 1.090 | 1.020 |
| plain | 256 | 0.006531 | 1.389 | 1.092 | 1.055 |
| plain | 512 | 0.006531 | 1.276 | 1.072 | 1.002 |
| plain | 1024 | 0.006531 | 1.237 | 1.058 | 0.974 |

At 30 cm, doubling the terrace atlas from 512 to 1024 leaves the ratio near 4.8. At width 512,
reducing the radius to 7.5 cm brings the terrace ratio down to 1.246, but the strip in `finish10`
then reads 20% too dark. In `plain` the same setting gives 1.002. A good result in the bare room
is insufficient to choose a radius for the other two.

Each width uses one packing. The readings include interpolation between texels and can change
with atlas placement. These measurements do not isolate a single cause or establish a tolerance
for width 1024. Use the full comparison to judge changes to the filter.
