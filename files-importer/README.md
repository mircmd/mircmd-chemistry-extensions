# Files Importer

Can import molecular data from a wide variety of computational chemistry and molecular modeling file formats.

An executable for Mir Commander's process protocol v1 (`mircmd-app/docs/extensions/README.md`), built
with `mircmd-extension-sdk` (`importer::run`). The host asks it to import a file by path; the importer
reads the file, the parsers recognise the format by the content (a file in another format is
`not_mine`) and every node is handed to the host with `Context::add_node`, already in its binary layout
(`../chemistry-data`). The SDK packs the nodes' data into staging buffers that become the host's shared
memory.

`file_importer.extensions` in `manifest.yaml` lists the usual extensions of these formats; they only
make the host try this importer first.

## Supported formats

- XYZ
- UNEX
- MDL Mol V2000
- Cfour
- Gaussian cube

## Output objects

### `mircmd:chemistry:molecule`

### `mircmd:chemistry:atomic_coordinates`

### `mircmd:chemistry:atomic_coordinates_group`

### `mircmd:chemistry:unex`

### `mircmd:chemistry:volume_cube`

## Build, test and install

```sh
make build     # cargo build --release
make test      # cargo test
make package   # target/package: manifest.yaml, bin/<platform>/files-importer
make install   # target/package -> ~/.config/mircmd/extensions/mircmd/chemistry-files-importer
```

`<platform>` is the platform of the build machine: `macos-arm64`, `macos-x86_64`, `linux-arm64` or
`linux-x86_64`. Override `INSTALL_DIR` to install elsewhere.
