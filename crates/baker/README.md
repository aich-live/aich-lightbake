# lightbake-native

CPU lightmap baker for the internal job format of the `aich-lightbake` CLI.
Licensed under MIT OR Apache-2.0.

Install the same version as the CLI and select the executable in the calling shell.

```sh
cargo install lightbake-native --locked
lightbake-native --version
export LIGHTBAKE_BINARY="$(command -v lightbake-native)"
```

The executable accepts one job directory containing a prepared `input.glb` and
`job.json`. The CLI prepares those inputs, applies generated UVs and encodes
the resulting HDR atlases with `basisu`.
