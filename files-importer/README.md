# Files Importer

Can import molecular data from a wide variety of computational chemistry and molecular modeling file formats.

A core WebAssembly module (`wasm32-unknown-unknown`, protocol v1, `mircmd-extension-sdk`). The host maps
the file read-only into the module's memory and the parsers read it in place; the module has no access
to files. Every node is handed to the host with `importer::add_node`, already in its binary layout
(`../chemistry-data`), and the host keeps it in shared memory.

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
