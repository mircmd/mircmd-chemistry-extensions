# Cartesian Editor

Программа для `mircmd:chemistry:atomic_coordinates` (`type: program`, `protocol: v1`, право
`project.write`). Исполняемый файл на SDK (`mircmd-api-extensions/sdk`, контракт —
`mircmd-app/docs/extensions/README.md`) с интерфейсом на egui. Его рисует в кадр окна программный
растеризатор из `src/egui_program`. Один процесс обслуживает все окна редактора.

```
src/editor.rs    правка координат, без интерфейса (тесты: cargo test)
src/ui.rs        интерфейс egui: таблица, строка нового атома; доступ к узлу через окно
src/egui_program адаптер egui к program::Program SDK: ввод хоста -> события egui, вывод egui -> кадр,
                 буфер обмена (arboard); raster.rs — программный растеризатор (текстуры, цвета
                 вершин, клип, альфа)
src/main.rs      EguiApp, контрольная панель, program::run
src/elements.rs  символы элементов
```

- **Окно правит корень своего поддерева** — узел `atomic_coordinates`, на котором оно открыто.
- **Данные не копируются.** Таблица читает атомы на месте: данные узла арендованы (`NodeData`) из
  shared memory хоста, отображённой только для чтения. Правки других окон на месте видны сразу; после
  уведомления `data` окно арендует данные заново. Строки виртуализированы: в кадре только видимые.
- **Правки — через хост** (`Window::write`, `commit`, `replace`):
  - символ или координата пишется на место и объявляется через `commit` с деталями
    `new_symbol` / `new_position`;
  - новый тег меняет местами два атома: восемь записей на месте и деталь `swap_atoms_indices`;
  - удаление и добавление атомов меняют размер, поэтому данные заменяются целиком (`replace`) с
    деталями `remove_atoms` / `add_atom`.

  По этим деталям Molecular Visualizer обновляется по частям.
- **Управление:**
  - клик выделяет ячейку и строку, Shift расширяет выделение, Ctrl/Cmd переключает строку;
  - двойной клик, Enter, F2 или набор текста начинают правку; Enter сохраняет и переходит вниз,
    Esc отменяет;
  - Delete и Backspace удаляют выделенные строки;
  - Cmd+C, Cmd+X, Cmd+V (Ctrl на Linux) копируют, вырезают и вставляют текст полей через системный
    буфер обмена.
- **Контрольная панель** — один блок «General» с числом десятичных знаков (1–15, в новом окне 6).
  Панель показывает хост средствами Qt (контракт, «Контрольная панель»). С «Apply for all» число
  меняется во всех окнах редактора.

```bash
make build     # cargo build --release
make test      # тесты editor.rs
make package   # target/package: manifest.yaml, bin/<платформа>/cartesian-editor
make install   # target/package -> ~/.config/mircmd/extensions/mircmd/chemistry-cartesian-editor
```

Платформа — та, на которой идёт сборка: `macos-arm64`, `macos-x86_64`, `linux-arm64`, `linux-x86_64`.
