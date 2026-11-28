# Files Exporter

Core WebAssembly module (`wasm32-unknown-unknown`) for Mir Commander's extension protocol v1,
built with `mircmd-extension-sdk` (`mircmd-app/docs/wasm-extensions`). It has no WASI and no
access to files: the host maps the object's data read-only into the module's memory and writes the
output file itself.

## Supported formats

| Format ID | File suffix | Supported object types |
| --- | --- | --- |
| `xyz` | `.xyz` | `mircmd:chemistry:atomic_coordinates` |

`formats()` returns the available formats. Each format has a unique ID, a
display name, file suffixes, supported object type IDs and an optional settings
schema. Settings schemas are JSON Schema objects serialized as JSON strings.
Add more format descriptors and dispatch their IDs in `export` to support multiple
formats in one extension. Compatibility belongs to each format, not to the
extension as a whole.

`export(format_id, settings, data)` receives the selected format ID, the settings
serialized as a JSON object and the object's bytes, read in place from shared
memory. It sends the output with `exporter::write` and returns a string error on
failure. The host writes into a temporary file and replaces the target file only
after a successful export.

## XYZ data and settings

The input is atomic coordinates in the `MCAC` layout of `../chemistry-data`
(a 16-byte header, then `i32 atomic_num[n]` and `f64 x[n], y[n], z[n]`), read
without copying. Coordinates are in angstroms. Element
numbers 1–118 and the importer's dummy atoms `-1` (`X`) and `-2` (`Q`) are
supported. Non-finite coordinates and trailing bytes are rejected.

`src/xyz.schema.json` describes the settings:

- `title`: the single-line comment on the second line; default `""`.
- `precision`: decimal places, from 0 to 16; default `14`.

Both settings are optional. Missing values use Rust defaults. Unknown settings,
invalid values and malformed data are rejected before opening the output file.

## Build, test and install

```sh
make init
make test
make build
make install
```

`make install` copies `manifest.yaml` and the compiled
module as `extension.wasm` to
`~/.config/mircmd/extensions/mircmd/chemistry-files-exporter`. Override
`INSTALL_DIR` to use another location. Restart Mir Commander after installation.
