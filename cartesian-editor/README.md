# Cartesian Editor

Программа для `mircmd:chemistry:atomic_coordinates` (`type: program`, `protocol: v1`,
`surface: frame`). Core-модуль `wasm32-unknown-unknown` на SDK (`mircmd-api-extensions/sdk`) с
интерфейсом на egui. Его рисует в кадр окна программный растеризатор из `src/egui_program`.

```
src/editor.rs    правка координат, без интерфейса (тесты: cargo test)
src/ui.rs        интерфейс egui: таблица, строка нового атома
src/egui_program адаптер egui к program::Program SDK: события Qt -> egui, вывод egui -> кадр;
                 raster.rs — программный растеризатор (текстуры, цвета вершин, клип, альфа)
src/lib.rs       EguiApp, контрольная панель и export_program!
src/elements.rs  символы элементов
```

- **Данные не копируются.** Таблица читает атомы на месте, из shared memory узла, отображённой в
  память модуля только для чтения. Строки виртуализированы: в кадре только видимые.
- **Правки — через хост:**
  - символ или координата пишется на место (`program::write`) и объявляется через
    `program::commit` с деталями `new_symbol` / `new_position`;
  - новый тег меняет местами два атома: восемь записей на месте и деталь `swap_atoms_indices`;
  - удаление и добавление атомов меняют размер, поэтому данные заменяются целиком
    (`program::replace`) с деталями `remove_atoms` / `add_atom`.

  По этим деталям Molecular Visualizer обновляется по частям.
- **Управление:**
  - клик выделяет ячейку и строку, Shift расширяет выделение, Ctrl/Cmd переключает строку;
  - двойной клик, Enter, F2 или набор текста начинают правку; Enter сохраняет и переходит вниз,
    Esc отменяет;
  - Delete и Backspace удаляют выделенные строки.
- **Контрольная панель** — один блок «General» с числом десятичных знаков (1–15, по умолчанию из
  настройки `decimals`). Панель показывает хост средствами Qt (см. `mircmd-app/docs/wasm-extensions`,
  «Контрольная панель»). С «Apply for all» число меняется во всех окнах редактора.

```bash
make build     # cargo build --target wasm32-unknown-unknown --release
make test      # тесты editor.rs
make install   # в ~/.config/mircmd/extensions/mircmd/chemistry-cartesian-editor
```
