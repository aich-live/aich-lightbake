KB consulted: baked lightmap silent failures. Checked coverage, filtering and sampling independently.

## Coverage and transport

![Fast atlas with triangle borders in red](atlas.png)

The 256² diagnostic bake used version 5.2.2, 16 samples, seed 0 and two threads.
Red outlines include the diagonal splits inside charts. The background shows the square root
of the clamped mean RGB sum of passes 0, 1, 4 and 5 after filtering, before encoding.
Probe coordinates below are continuous atlas coordinates in texels, measured from the
lower left. Texel (x, y) has centre (x + 0.5, y + 0.5). Values below are linear.

**Confirmed** — At world position (-2.94, 1.5, -2.94), the back wall reads (126.720, 59.941).
The four taps start at (126, 59). Both rows lie inside triangle 8 of the back wall.
The first row is at world x = -2.994, inside the adjoining wall. The next is at -2.872.
Four rounds of gutter dilation leave all four covered samples intact.

| Row | Raw pair | Filtered pair before | Filtered pair after |
| --- | --- | --- | --- |
| 59 | 0.0883, 0.0082 | 0.0883, 0.0082 | 0.3078, 0.2737 |
| 60 | 0.2841, 0.2815 | 0.3078, 0.2737 | 0.3078, 0.2737 |

Bilinear interpolation gives 0.172 before and 0.300 after. The first 16 candidates alone
left row 59 unchanged. With fewer than five accepted taps and no donor, searching up to
64 candidates for a donor recovered both. The Gaussian still uses only the original 16.
With the smaller search, edge PSNR against 256-sample truth was 27.55/27.27 dB.
The extended search reached 27.86/27.36 dB.

**Confirmed** — The sofa base at (0, 0.4, -1.66) reads (72.391, 194.523) through the
2 cm gap between cushions. Texel (72, 194) lies at x = 0.0147 under the right cushion.
The covered pair (71–72, 194) was zero before and after smoothing. Its replacement
is 0.0805, 0.0713 from row 195. The interpolated value rises from 0.0017 to 0.0723.
The gap itself is real geometry and remains visible.

**Refuted for these probes** — Missing coverage, mip filtering and cross-plane averaging.
The dark values occur before smoothing, all four taps are covered, and the runtime uses
one level. Compression is unnecessary to reproduce the defect. Its additional contribution
is ambiguous. No change to packing, padding, encoding or path origins was needed.

## Regression

Run `blender -b -t 8 --python-exit-code 1 -P test/corner.py` on an eight-thread worker.
A receiver extends behind a vertical plane. The test assigns zero transport to the buried
strip, unit transport to the visible receiver and 0.2 to the partition. The joint sampled
0.5 before extension and 1.0 after. The partition retains its own value.
The test isolates reconstruction from stochastic transport and compression.

The extension assumes consistently oriented surfaces. A back-face crossing and the same
first hit in reverse indicate a single boundary. Open or inconsistently wound geometry can
violate that assumption. Samples without a nearby coplanar donor retain their original values.

## Subpixel coverage

**Confirmed** — Extending buried transport alone left dots on the seat in the first crop.
Trace rays from view 1 through top-down pixel centres at (209, 133), (212, 132),
(214, 131), (217, 130) and (219, 129). All five hit the vertical +X cushion face.
On a uniform 5×5 subpixel grid only 12, 12, 12, 12 and 11 rays respectively hit a side.
The first centre maps to (617.513, 714.885) on the original 1024² atlas.
Decoding the four active passes to half floats gives 0.0722 and 0.0512 in row 714,
then 0.0725 and 0.0512 in row 715. The taps are dark but populated. Sampling the
centre alone assigns the side's transport to the entire pixel.

Both lab lighting paths now average 25 linear samples per pixel before exposure and
grading. The native-resolution normal pass keeps the scoring region fixed. The interactive
view requests hardware antialiasing. Its coverage depends on the graphics context.
