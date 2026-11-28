# Files Exporter

An executable for Mir Commander's process protocol v1 (`mircmd-app/docs/extensions/README.md`), built
with `mircmd-extension-sdk` (`exporter::run`). The host asks it to export a node into a temporary file;
the exporter reads the node's data in place from the host's shared memory (`Context::node_data`) and
writes the file itself. The host replaces the target file only after a successful export.

## Supported formats

| Format ID | File suffix | Supported object types |
| --- | --- | --- |
| `xyz` | `.xyz` | `mircmd:chemistry:atomic_coordinates` |

The formats are declared in `manifest.yaml` (`file_exporter.formats`): a unique ID, a display name,
file suffixes, supported object types and the path of the settings schema inside the package. The host
checks the settings against the schema before the export. To support another format, declare it in the
manifest, add its schema to `schemas/` and dispatch its ID in `export` (`src/main.rs`).

## XYZ data and settings

The input is atomic coordinates in the `MCAC` layout of `../chemistry-data`
(a 16-byte header, then `i32 atomic_num[n]` and `f64 x[n], y[n], z[n]`), read
without copying. Coordinates are in angstroms. Element
numbers 1–118 and the importer's dummy atoms `-1` (`X`) and `-2` (`Q`) are
supported. Non-finite coordinates and trailing bytes are rejected.

`schemas/xyz.schema.json` describes the settings:

- `title`: the single-line comment on the second line; default `""`.
- `precision`: decimal places, from 0 to 16; default `14`.

Both settings are optional. Missing values use Rust defaults. Unknown settings,
invalid values and malformed data are rejected before opening the output file.

## Build, test and install

```sh
make build     # cargo build --release
make test      # cargo test
make package   # target/package: manifest.yaml, bin/<platform>/files-exporter, schemas/
make install   # target/package -> ~/.config/mircmd/extensions/mircmd/chemistry-files-exporter
```

`<platform>` is the platform of the build machine: `macos-arm64`, `macos-x86_64`, `linux-arm64` or
`linux-x86_64`. Override `INSTALL_DIR` to install elsewhere. Restart Mir Commander after installation.
