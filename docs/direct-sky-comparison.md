KB consulted: the Blender lightmap notes cover display failures. No matching direct-sky diagnosis.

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

## Second measurement

At `498d509` the transport source was unchanged from `355673d`. A diagnostic build saved
the linear samples before smoothing and donor extension, then encoded both branches through
the same dilation, RGBE and half-float path. All 48 filtered HDR files matched the stored
outputs byte for byte. Both branches used the original pass files, owner maps and references.
The reference metadata confirms 2,048 samples, zero bounces, no filter and no denoiser.

| Scene and sky | Default median | Raw median | Raw p90 | Raw zeros | Default within 2% |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 1.910% | 3.045% | 28.366% | 13,586 | 50.85% |
| Cottage zenith | 3.394% | 5.274% | 78.242% | 28,494 | 42.78% |
| House horizon | 4.784% | 7.262% | 88.734% | 18,475 | 31.58% |
| House zenith | 6.424% | 9.212% | 100.000% | 26,485 | 29.02% |

**Filtering hypothesis refuted.** Disabling the filter increases every median and every zero
count. The filter reduces sampling variation enough to outweigh its bias on this metric.
The comparison still measures the delivered atlas. There is no accuracy case here for a raw job option.

### Location of filtered zeros

Counts use positive reference brightness. Replaying the last-triangle rule reproduced every
pass index. The native raster recorded its winning face and squared distance from the centre
to that face. Every covered centre had a raster sample in the selected pass, so **zero**
came from gutter dilation or a missing sample. Edge counts indicate positive distance
(conservative coverage). Mismatch counts compare face indices within the selected pass.
Fill counts indicate a donor copy. These attributes may overlap.

| Scene and sky | Zeros | Pass 0 | Later passes | Edge | Mismatch | Fill | Lit before filtering |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 3,408 | 3,249 | 159 | 3 | 1 | 310 | 7 |
| Cottage zenith | 18,969 | 18,780 | 189 | 5 | 3 | 364 | 96 |
| House horizon | 2,350 | 2,160 | 190 | 4 | 2 | 203 | 24 |
| House zenith | 13,642 | 13,413 | 229 | 8 | 2 | 187 | 24 |

Nonzero counts in later passes, given as pass (horizon, zenith), were

- Cottage — 2 (2, 2), 3 (4, 4), 5 (149, 179), 6 (4, 4).
- House — 1 (11, 28), 2 (1, 2), 4 (2, 10), 5 (125, 133), 6 (47, 52), 8 (1, 1),
  10 (1, 1), 11 (1, 1), 14 (1, 1).

**Zero-rate inference refuted.** Despite the house zenith p90 of 100%, the zero fraction
was 5.94%. Another 10,107 centres exceeded twice the reference, with error above 100%.

Replaying the same 2,048 directions for each filtered zero and skipping its own triangle
restored **zero** dark raw samples. Multiplying the normal offset by ten restored nine
cottage zenith samples only. Dividing it by ten restored one horizon sample in each scene.
These checks used positivity after half conversion. They rule out frequent self-intersection
as the cause. They cannot distinguish nearby real blockers from differences in where the two
engines sample the surface.

Even excluding all donor, edge and mismatched centres as a diagnostic, the four default
medians were 1.849%, 3.297%, 4.626% and 6.206% in table order. Acceptance includes them all.

### Why zenith can be positive in Cycles on a downward face

The native table specifies zero zenith radiance for the whole lower hemisphere. The reference
uses a 128 × 64 linear environment texture. Its two rows nearest the horizon sample altitudes
of ±π/128. Linear interpolation gives a small positive zenith signal down to −π/128.
Even a perfectly downward receiver can see that strip. Changing the native profile evaluator
in a diagnostic build to interpolate between the same row centres isolated this effect.
The rays, visibility, seed and sample count stayed fixed.

The following counts are among filtered zeros. Down means normal Y below −0.999999.
No escape means no ray reached the sky, measured by zero unrounded horizon accumulation.
Restored counts require a dark raw sample that became positive after half conversion, before
smoothing. The new-seed control kept the original profile. Columns can overlap.

| Scene and sky | Down | No escape | Restored by image | Of those, down | Restored by new seed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 715 | 3,401 | 0 | 0 | 138 |
| Cottage zenith | 12,450 | 2,036 | 10,007 | 6,986 | 204 |
| House horizon | 702 | 2,326 | 0 | 0 | 161 |
| House zenith | 9,894 | 1,615 | 6,815 | 5,326 | 143 |

**Confirmed** — the environment representations differ near the horizon. The native evaluator
correctly follows the supplied piecewise-linear Y profile. A caller matching a texture can
tabulate its interpolated radiance as a function of Y. Applying that blur to arbitrary profiles
inside the baker would violate the job contract.

Donor copies accounted for 7, 2, 24 and 0 cases respectively where a positive raw sample
became a filtered zero. Retaining the raw value in those 33 cases would improve 21 and worsen
12. Small positive values can also round to zero in half precision after averaging.

### Geometry check

Matching all receiver triangles by their ordered UV corners and nearest world positions
against the reference loader gave maximum coordinate discrepancies of 9.54 × 10⁻⁷ for
cottage and 1.91 × 10⁻⁶ for house. All 15,910 native normals had dot product at least
0.9999 with the corresponding reference geometric normals. This checks the input
transformations, leaving the actual subpixel bake positions inside Cycles unobserved.

### Sampling checks

A reproducible subset used NumPy `default_rng(42)` on the flattened atlas for each scene,
keeping draws below 1/384 in pass zero with a positive reference in either sky. Each sky
retained only its own positive references. This diagnostic compares unencoded float estimates
with the same reference. The default column uses the original encoded result on that subset.
Each trial used 65,536 stratified cosine rays per centre. Jitter added independent offsets in
two orthonormal tangent directions, with each offset drawn from three summed uniforms,
centred and scaled to the listed standard deviation in local texel widths. The jitter trials
approximate a pixel footprint and can cross a triangle boundary.

| Scene and sky | N | Default | Point | 0.20 | 0.35 | 0.55 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 1,167 | 1.63% | 1.31% | 1.23% | 1.38% | 1.41% |
| Cottage zenith | 1,015 | 3.17% | 2.51% | 2.66% | 2.74% | 2.84% |
| House horizon | 633 | 4.99% | 4.20% | 4.21% | 4.37% | 4.85% |
| House zenith | 519 | 6.52% | 5.29% | 5.41% | 5.18% | 5.98% |

Two further trials used independent seeds, a 0.20 footprint and linear interpolation in
altitude between the 64 row centres of the reference environment. Pair error divides the
absolute difference by the pair mean, omitting one jointly black cottage horizon centre.
The comparison of that mean to Cycles keeps the black centre. Values below are medians.

| Scene and sky | Native pair error | Pair mean vs Cycles | Pair mean / Cycles |
| --- | ---: | ---: | ---: |
| Cottage horizon | 0.30% | 1.20% | 0.99963 |
| Cottage zenith | 0.46% | 2.47% | 0.99991 |
| House horizon | 0.74% | 4.14% | 1.00001 |
| House zenith | 0.98% | 5.28% | 1.00001 |

**Confirmed** — native sampling variation contributes, especially on dim centres.
Increasing the ray count and changing the footprint still leave three misses on the subset.
The ratios give little evidence for a global scale correction. **Ambiguous** — the residual
is consistent with variance in a single 2,048-sample reference, but the repeatability of
the native estimates cannot exclude systematic differences in visibility or bake sampling.
These subset checks do not establish a lower bound or replace the full acceptance test.

### Acceptance decision

**One of four groups passes.** Even correcting every filtered zero perfectly would put only
47.42% of cottage zenith, 32.42% of house horizon and 34.96% of house zenith within 2%.
Reaching half would still require bringing at least 10,540, 49,118 and 34,555 additional
nonzero centres respectively within tolerance. This bound uses the full measured counts.

The trials did not establish a baker correction that reaches the target. Production code,
fixture digests, references, pass assignments and acceptance remain unchanged. The next
discriminating checks would be a comparison of per-ray visibility at identical origins and a variance
estimate from independent sample batches, if those intermediate reference data exist.

## Third measurement — direct sky over the receiver footprint

The 2026-12-20 decision supersedes the historical 2% criterion above. Each group passes
when its median relative error against seed 0 is at most the median for seed 1 against
seed 0. Both comparisons use the original last-triangle owner map, the same covered
centres and strictly positive seed-0 brightness. A zero candidate still counts.
The original comparison's brightness reader and pass merger reproduced all four baseline
medians. Both reference seeds were existing 2,048-sample renders.

All entries after the count are percentages. Each native column includes the changes to
its left. The footprint column still uses the original spatial filter.

| Group | Count | Seed-1 bar | Baseline | Profile | Footprint | Final median | Final p90 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Cottage horizon | 470,537 | 1.810282 | 1.909793 | 1.906234 | 1.935484 | 1.732926 | 14.191419 |
| Cottage zenith | 408,741 | 3.220036 | 3.393844 | 3.205128 | 3.201302 | 2.906977 | 41.450068 |
| House horizon | 279,424 | 4.302397 | 4.784131 | 4.792332 | 4.743833 | 4.115604 | 41.010378 |
| House zenith | 229,728 | 5.376344 | 6.424174 | 6.194690 | 6.049822 | 5.148206 | 76.035640 |

**All four groups pass.** The largest remaining tail is house zenith. Its p90 still
exceeds the seed-pair p90 of 66.72%. The median criterion does not bound individual errors.

For each original pass, use a fresh directory with the same input GLB and run
`python3 lab/sky_profile.py original/job.json > candidate/job.json`. The 128 columns
are identical. The script interpolates the 64 row centres in altitude, with 32 intervals
between adjacent centres, then supplies direction Y and radiance to the ordinary job
reader. This gives zenith radiance 0.00075533 at the horizon. The original executable
measured the profile alone. All native runs used two threads, 2,048 paths and zero bounces.

At `2d8bfa4`, the raster winner determines the triangle clipped to the unit texel.
A triangle fan weighted by UV area samples the clipped polygon uniformly. The affine
mapping has constant area scale. A separate stream per texel decouples origins from
the stratified direction sequence. The half-screen regression measured 78.7% of open sky
before this change and now lies within 3.5 percentage points of half.

**Confirmed** — on coplanar samples 0.01 units apart, the spatial filter converted a
noise-free 0 to 1 step into 0.499 to 0.501. At `468acdf`, direct sky weights include a
Gaussian in the radiance difference, with bandwidth twice the combined standard error.
Each estimate uses the sample second moment including blocked paths. Independent-ray
variance is conservative for stratified directions. Donor extension is unchanged.
At `c6e45ad`, multi-bounce jobs retain their original origins and fixture digest.
