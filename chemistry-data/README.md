# mircmd-chemistry-data

Двоичные раскладки химических типов узлов. Данные узла лежат в shared memory в одном экземпляре
и отображаются в память каждого расширения только для чтения, поэтому их читают на месте, без
декодирования. Раскладки одинаково читают:
- Rust: `view()` — срезы поверх байтов;
- Python: хост данные узлов не разбирает; тесты хоста строят байты раскладок в `mircmd-app/tests/layouts.py`;
- Molecular Visualizer (GPU): `molecular-visualizer/src/shared_lib/types.rs`.

Каждая раскладка устроена одинаково:
- заголовок 16 байт: `magic[4]`, `version: u16 = 1`, `reserved: u16`, два поля `u32` по типу;
- дальше непрерывные little-endian массивы, `f64` выровнены по 8 байтам;
- пустые данные (0 байт) — допустимый пустой объект любого типа.

| тип | magic | раскладка |
|---|---|---|
| `mircmd:chemistry:atomic_coordinates` | `MCAC` | n; `i32 atomic_num[n]`; выравнивание; `f64 x[n], y[n], z[n]` (Å) |
| `mircmd:chemistry:molecule`, корень `unex` | `MCMO` | n, charge; `i32 atomic_num[n]`; `u32` длина и UTF-8 имя |
| `mircmd:chemistry:volume_cube` | `MCVC` | nx, ny, nz; `f64 origin[3]`, `steps[3][3]` (бор); два комментария; `f64 values[nx][ny][nz]` |

Смещения массивов вычисляют функции модулей, например `atomic_coordinates::Layout::new(n).x`.
По ним программа меняет значение на месте через `Window::write` SDK.
