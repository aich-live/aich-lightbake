# Buried and partly buried texels

This is a static review of the native baker.

## Edge lighting

- CONFIRMED — `atlas::raster` selects one owning triangle. For profiled sky paths
  and zero bounces, `Footprint` samples the intersection of that triangle and the
  texel. The mean includes blocked samples as zero at zero bounces. It does not
  weight uncovered UV space as black. Primary sun and lamps instead evaluate
  visibility from the receiver point, so a partly covered texel can see full sun.
- CONFIRMED — `filter::boundary` tests a segment raised by 0.005 world units.
  A single back-face crossing can select a donor. The reverse hit check rejects
  distinct entry and exit surfaces. Copying the donor after smoothing can replace
  even a completely dark estimate. `zeroBuried` clears exactly those destinations.
- REFUTED — Padding does not overwrite covered edge values. `dilate` only assigns empty cells.
  A value copied from a donor can still spread up to four cells into that padding.
- AMBIGUOUS — The residential comparisons do not isolate rays through gaps.
  Transport uses a different, step-dependent origin offset (0.00001 to 0.001).
  A gap or thin feature between those offsets can make the boundary probe and
  transport disagree. The closed-box tests separate donor fill from exposed
  footprint lighting without relying on a gap. Scene-specific attribution and
  the reference sampler's exact footprint remain unverified.
