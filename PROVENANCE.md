# Diffuse transport

The implementation uses the rendering equation, Lambertian reflection, cosine-weighted
hemisphere sampling, next-event estimation and Russian roulette as described in
[Physically Based Rendering, fourth edition, chapters 8, 12 and 13](https://pbr-book.org/4ed/).
The point source distributes flux over 4π steradians. A unit white diffuse receiver divides
incident irradiance by π. At one metre on axis the response to 24 units is 6/π².
The independent reference experiment in `lab/lamp.py` measures this quantity.

At secondary hits a rough dielectric approximation redistributes the normal-incidence
reflectance of an index 1.5 interface into the diffuse lobe. The effective reflectance
is 0.04 + 0.96 times linear albedo. The receiver itself contributes no material factor.
The first hemisphere sample uses equal-area strata on the projected disk, with independent
samples for any remainder. Paths include up to four indirect interactions with roulette
on the fourth. Primary visibility uses 16 disk probes at 6 cm radius for point lights and
0.00459 radians for directional lights. Secondary visibility uses the centre direction.

The acceleration structure uses surface-area splits and slab tests as described in chapter 7
of the same text. Triangle intersections use the determinant method from
[Fast, Minimum Storage Ray-Triangle Intersection](https://doi.org/10.1080/10867651.1997.10487468).
Per-texel streams use the 64-bit mixing function from
[Fast Splittable Pseudorandom Number Generators](https://doi.org/10.1145/2660193.2660195).

The chart projection and block skyline implementation is local. Aligning allocation boundaries
and reserving a block on each side keeps unrelated chart interiors out of the same compressed
block. Pairing adjacent coplanar triangles reduces seams on planar quads. Complex meshes can
use a precomputed shared atlas for better occupancy.

A standalone executable isolates the worker pool and image decoding from the calling runtime.
The interface consists of a self-contained GLB, JSON job, optional little-endian UV pairs and
one RGBE image per group. This avoids native addon ABI dependencies and allows the same input
to be replayed at different thread counts. The workspace is licensed under MIT OR Apache-2.0.
