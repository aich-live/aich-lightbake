KB consulted: No. Static review of the native baker only.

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
- REFUTED — The hypothesis that padding overwrites covered edge values fails
  because `dilate` only assigns empty
  cells, which can still propagate a donor's value up to four steps.
- AMBIGUOUS — The residential comparisons do not isolate rays through gaps.
  Transport uses a different, step-dependent origin offset (0.00001 to 0.001).
  A gap or thin feature between those offsets can make the boundary probe and
  transport disagree. The closed-box tests separate donor fill from exposed
  footprint lighting without relying on a gap. Scene-specific attribution and
  the reference sampler's exact footprint remain unverified.
