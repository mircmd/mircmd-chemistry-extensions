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

The format is recognised by the content, not by the file extension. The parsers are tried in the
order of the table (`PARSERS` in `src/main.rs`); the first one that recognises the file builds the
nodes.

| Format | Recognised by | Nodes |
|---|---|---|
| XYZ, one or many frames | line 1 is the number of atoms, the next lines are `symbol x y z` | molecule with a coordinates node per frame |
| Gaussian cube | line 3 is the number of atoms and the grid origin | volume cube with its atoms (`CubeMol`) |
| UNEX 1.x and 2.x | line 1 is `UNEX <version>` | UNEX with molecules and their coordinates |
| CFOUR output | the CFOUR banner in the first 20 lines | molecule with a coordinates node per set (`Set#N`) |
| MDL Mol V2000 | ` V2000` on line 4 | molecule with coordinates |
| Gaussian output | `Gaussian, Inc.` | quantum chemistry tree |
| ORCA output | `O   R   C   A` | quantum chemistry tree |
| Psi4 output | `Psi4: An Open-Source Ab Initio Electronic Structure Package` | quantum chemistry tree |
| Q-Chem output | `A Quantum Leap Into The Future Of Chemistry` | quantum chemistry tree |
| NWChem output | `Northwest Computational Chemistry Package` | quantum chemistry tree |
| xTB output | `x  T  B` or `xtb version` | quantum chemistry tree |
| GAMESS-UK output | `G A M E S S - U K` | quantum chemistry tree |
| GAMESS and Firefly output | `GAMESS VERSION` or `Firefly (PC GAMESS)` | quantum chemistry tree |
| GAMESS `$DATA` group | `$DATA` in the first 40 lines and no GAMESS output banner | quantum chemistry tree |
| Turbomole | `TURBOMOLE`, or `$coord` in the first 20 lines | quantum chemistry tree |
| Molpro output | `PROGRAM SYSTEM MOLPRO` | quantum chemistry tree |
| Molcas output | `MOLCAS` | quantum chemistry tree |
| ADF output | `Amsterdam Density Functional` | quantum chemistry tree |
| DALTON output | `Dalton - An Electronic Structure Program` | quantum chemistry tree |
| Jaguar output | `Jaguar version` | quantum chemistry tree |
| MOPAC output | `MOPAC20` | quantum chemistry tree |
| Gaussian formatted checkpoint | a `Number of atoms ... I` line in the first 30 lines | quantum chemistry tree |
| CJSON | JSON with `atoms.coords.3d` and the atomic numbers | quantum chemistry tree |

A banner of a quantum chemistry program is looked for in the first 120 lines. Its tree is built by
`src/parsers/qc.rs`:

- the molecule with the atoms and the charge of the last geometry;
- the last geometry: `Optimized XYZ`, `Unoptimized final XYZ` for an optimization that did not
  converge, or `Final coordinates`;
- when the file has more than one geometry, a coordinates group `Optimization` or `Coordinates` with
  every geometry as `Step N`.

## Output objects

The data of every node is in its binary layout from `../chemistry-data`.

### `mircmd:chemistry:molecule`

The root for XYZ, CFOUR, MDL Mol and quantum chemistry files, named after the file; inside UNEX, one
per molecule.

### `mircmd:chemistry:atomic_coordinates`

One geometry: the atomic numbers and the Cartesian coordinates of the atoms.

### `mircmd:chemistry:atomic_coordinates_group`

The geometries of a quantum chemistry file that has more than one, in the order of the file.

### `mircmd:chemistry:unex`

The root of a UNEX file.

### `mircmd:chemistry:volume_cube`

The root of a Gaussian cube file: the grid and its values.

## Build, test and install

```sh
make build     # cargo build --release
make test      # cargo test
make package   # target/package: manifest.yaml, bin/<platform>/files-importer
make install   # target/package -> ~/.config/mircmd/extensions/mircmd/chemistry-files-importer
```

`<platform>` is the platform of the build machine: `macos-arm64`, `macos-x86_64`, `linux-arm64` or
`linux-x86_64`. Override `INSTALL_DIR` to install elsewhere.
