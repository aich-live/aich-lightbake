# Direct sky comparison on two architectural scenes

The comparison uses the native baker at `355673d` and Cycles CPU 5.2.2 LTS. Both ran on the same
x86-64 host with two threads, 2,048 samples, a 1024 × 1024 fixed atlas and zero indirect bounces.

## Scene and lighting

| Scene | Source GLB SHA-256 | Receiver triangles | Fixed passes |
| --- | --- | ---: | ---: |
| Cottage | `e4592e0300f62b11d106eb46d99284a2c5354bf4d7be98a3912a8300cfb5e73f` | 7,630 | 8 |
| House | `8bb43d8677b0048ce7f8b34e6553f8dcf69ea7a5149696b215f8723030909c94` | 8,280 | 16 |

The native inputs use explicit placements with per-placement UVs, untextured receivers,
opaque blockers and pass-through glass. The reference includes separate nonblocking probes.
The native comparison covers surface receivers only.

Both inputs contain overlapping UV triangle interiors after placement expansion. The native
validator rejected each scene as a single atlas. For each triangle in traversal order, the
first pass with no conflicting receiver triangle took that triangle. Every other opaque
triangle remained a blocker in that pass. No UVs moved. The first pass contained 7,565 cottage
and 8,052 house receiver triangles. Splitting the receivers changes which neighbours are
available to the native smoothing filter.

Each pass traced both skies together. For direction Y below zero, horizon radiance was 0.32
and zenith was zero. Above and including zero, the two values were 0.85(1 − s) and 0.85s,
where s = Y²(3 − 2Y). The native tables sampled [0, 1] every 1/1024, with additional rows at
−1 and −1e−8. Cycles used an environment image.

## Measurement

A texel belongs to the last receiver triangle covering its centre in traversal order, with a
barycentric tolerance of 0.0001. Its value comes from that triangle's pass. Native RGBE was
decoded to linear half-float RGB in increasing V order. For each sky, the error is the absolute
difference in mean linear RGB divided by reference brightness. Only positive reference values
have defined relative error. Zero candidate values count as 100% error. The acceptance limit
is **2% median per sky on covered texels**.

## Results

**One of four groups passed.** The cottage had 619,982 covered centres and the house had
568,574. Counts below are covered centres with positive reference brightness in each sky.

| Scene | Sky | Count | Median | p90 | Result |
| --- | --- | ---: | ---: | ---: | --- |
| Cottage | Horizon | 470,537 | 1.910% | 17.780% | Pass |
| Cottage | Zenith | 408,741 | 3.394% | 56.098% | Miss |
| House | Horizon | 279,424 | 4.784% | 48.592% | Miss |
| House | Zenith | 229,728 | 6.424% | 100.000% | Miss |

Native wall time covers all sequential passes including scene loading, tracing, filtering
and HDR output. Peak RSS is the largest resident set across passes. Preparation, merging
and comparison are excluded. Cycles times are the two separately recorded sky bakes.

| Scene | Native seconds | Native peak KiB | Cycles horizon s | Cycles zenith s | Cycles peak KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cottage | 564.21 | 96,512 | 2,736.23 | 2,617.97 | 862,016 |
| House | 733.71 | 98,580 | 2,842.27 | 2,548.77 | 853,652 |

### Covered texels by brightness

Each cell gives median / p90 error in percent. Bands divide reference brightness by the
median of all positive reference values in that sky. The lower bound is inclusive.

| Scene and sky | <0.03× | 0.03–0.1× | 0.1–0.25× | 0.25–1× | ≥1× |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 37.95 / 227.30 | 9.35 / 28.84 | 5.45 / 15.18 | 2.81 / 8.41 | 0.65 / 4.44 |
| Cottage zenith | 25.18 / 100.00 | 11.75 / 47.50 | 8.40 / 34.90 | 4.42 / 13.63 | 0.25 / 5.03 |
| House horizon | 56.20 / 255.31 | 20.53 / 68.56 | 12.28 / 41.96 | 5.24 / 17.55 | 1.58 / 11.31 |
| House zenith | 57.19 / 107.80 | 20.92 / 100.00 | 11.29 / 53.26 | 6.57 / 25.48 | 1.69 / 16.57 |

### Full-atlas cross-check

The comparison script includes every reference-lit pixel, including margins and probes.
Outside surface coverage, the composite retains the first pass. Pooled medians were 3.769%
for the cottage and 8.984% for the house. The same units and band definitions apply below.

| Scene and sky | All lit | 0.03–0.1× | 0.1–0.25× | 0.25–1× | ≥1× |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 2.97 / 61.09 | 10.40 / 82.42 | 5.95 / 23.04 | 3.21 / 30.28 | 0.65 / 34.18 |
| Cottage zenith | 5.43 / 100.00 | 13.25 / 100.00 | 11.33 / 100.00 | 5.09 / 62.73 | 0.52 / 52.11 |
| House horizon | 7.43 / 100.00 | 24.87 / 100.00 | 15.14 / 100.00 | 6.37 / 99.74 | 2.74 / 82.98 |
| House zenith | 11.79 / 100.00 | 27.79 / 100.00 | 15.33 / 100.00 | 8.53 / 100.00 | 2.95 / 100.00 |

## Interpretation

The leading explanation is a difference in sampling and filtering at shadow boundaries
and dim, occluded surfaces. The native baker smooths nearby surface samples and fills buried
samples. The reference has no world-space filter or denoiser. With little visible sky,
sampling variation also becomes large relative to the signal. Of the 18,969 covered cottage
zenith samples with positive reference brightness but zero native brightness, 18,086 were
below 0.03×. The corresponding house counts were 10,710 of 13,642.

As a diagnostic, centres with four covered axial neighbours all within 10% of the centre's
reference brightness had median errors of 0.25–1.08% across the four groups. The remaining
centres had medians of 6.59–11.57%. This split does not change acceptance. It supports a
local variation effect, though it cannot separate filtering, ray visibility, sample noise
and triangle ownership. The brightest band alone meets the median target in every group.
