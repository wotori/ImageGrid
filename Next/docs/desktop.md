# ImageGrid Next desktop

Run these commands from `Next/apps/desktop` with the pinned Rust toolchain, Node 24
or 25 and the system WebView and C/C++ developer tools installed. Linux also needs
WebKitGTK 4.1 and the GTK development packages. Windows needs WebView2 and MSVC.
The native shell has a separate Cargo workspace and lockfile. Building the CLI never
requires a window system.

```sh
npm ci
npm run typecheck
npm test
npm run build
npm run tauri dev
```

Use `npm run dev` alone to exercise the browser client at 127.0.0.1 port 1420.
The two synthetic examples use the S1 fixture with local artwork. Browser mode
offers no filesystem picker. Close an example to discard its temporary state.
In the desktop window, choose **Открыть проект…** and select a Next project directory.
The native picker keeps system paths in Rust. Errors return to the start screen.

Use `npm run tauri build -- --no-bundle` for the local executable. This command embeds
the static resources. It does not create, sign or publish an installer. Development
uses a fixed loopback Vite server and a separate CSP for hot reload. The application
accepts local navigation only, denies new windows and allows only named commands
for its main window. No filesystem, shell, HTTP or external opener plugin is enabled.

## Import a Classic shoot or try the local catalog

Use **Импорт Classic…** on the start screen. Choose the shoot or its
`.ImageGrid` child, select a date and check the summary. Choose a destination
outside the archive. Next creates a new subdirectory and opens the copy.
If a revision failed during a Classic save, explicitly choose an older one.
Read the [supported fields and limits](compatibility.md) before importing.

For a separate offline exercise open a local project, choose **Higgsfield…**,
then **Exhibition · демо** → **Harbor**. Select folders and placements.
Changing folders clears the selection. Check the unique count before confirming.
Open the source line above the ribbons to inspect the available prompt, model
and folder IDs. **Повторить пропущенные** retries outstanding files only.
The [cloud adapter](generation/higgsfield.md) is disabled.

New files and studio results belong to the main sequence. Use **Classic** to
see them after importing a shoot. **Показать в отборе** opens a result in the
current collection when it belongs there, otherwise it opens the main view.
Collection membership stays unchanged.

## Local projects and sessions

**Новый проект** creates an unused directory with an empty selection. Opening a
project for editing can trigger a [verified upgrade](adr/003-storage.md).
Choose an existing selection, click a card, then choose its destination in the
bottom bar. Undo and redo apply to that selection. Each ribbon shows its full count. Rust sends up to 20
cards per ribbon, centered on the current focus or its source neighborhood.
The client mounts the visible cards plus up to two on either side. Use the
scale slider to change card width. A check mark identifies the current card.

Use Left and Right within the current ribbon. Home and End reach its first and
last cards. The buttons marked with source neighbors and the physical bracket
keys step through original sequence order. Escape returns to the starting card.

Use **+ Отбор** and **Переименовать** to manage independent selections. Shift
with Up or Down changes ribbons. F2 isolates the current ribbon and Escape
restores the board. Use the physical U key to undo and Shift with U to redo.
The standard Command or Control shortcuts with Z and Shift+Z also work.
Typing in fields and holding a move shortcut never generate extra edits.
Retry a failed edit with **Повторить действие** to reuse its command ID.

The native picker remembers the last project path, ID and title in the user's
local app configuration (recent.json). **Продолжить** checks its identity before
opening it. Focus and active selection live inside each project.

Use **Заметки и теги** to set a bookmark, comma-separated tags, a comment
and a reference note for the selected item in this selection. Search for an
exact tag. Clearing an empty result restores the saved focus. A source step
leaves the filter to show the actual neighbor.

Enable **Порядок показа** to see a saved order. With the filter cleared,
**В начало**, **Раньше** and **Позже** reposition the current card. Switching
back to source order preserves the arrangement. Undo and redo include notes
and reordering. The [CLI](cli.md) can assign a whole ribbon at once.

Each opening has a fresh native session. No web request accepts a local path.
Rust rejects closed sessions and returns a fresh window on revision conflict. The
client checks session, project, revision and request order before replacing a view.
Only the bounded page, focus, selection summaries and changed IDs cross the bridge.
The [shared scenario](../contracts/v1/desktop/session.json) runs against both the
in-memory TypeScript examples and the persistent Rust adapter.

From `apps/desktop/src-tauri`, run `cargo test --locked --test desktop_session`.
From `Next`, run `cargo test --locked --test window` for serialized 100k-item pages.

## Bring material into a project

Use **+ Файлы…**, **Папка…** or drop material onto an open local project. The review
shows new and repeated card counts, skipped paths, unsupported files and sample names.
No input is committed until **Импортировать**. Cancellation is checked between files.
After a late cancellation the view reports the actual transaction outcome. A failed
batch can leave verified objects for the CLI inventory. See [storage limits](adr/003-storage.md).
Unsupported extensions are skipped. A malformed file of a supported type blocks the
batch. Use [the import sample](../tests/fixtures/import) to check two equal names and
one unsupported text file.

Quoted transcript items display titles and time ranges without requesting image bytes.
Photo previews use two workers, orientation-corrected PNGs and a per-session memory
cache capped at 60 entries and 16 MiB. To repair a missing local original, select the
card and click **Связать файл…**. Choose a byte-identical file. The original source
directory is unnecessary after import. A corrupted existing file is never overwritten.

## Export from a local project

Choose **Экспорт…**. The final includes all cards in the active selection's final
ribbon, including those hidden by a tag filter. Check its count and any unavailable
sources. The default writes a JSON list in source order. The order checkbox uses
the saved presentation. Choose PNG delivery or explicitly opt into originals
with possible EXIF. The separate **Копия проекта** option includes all selections,
private notes, history and originals. The offline examples are temporary and have
no filesystem export.

Name a new folder, click **Выбрать место…** and select its parent outside a project.
An existing child is never replaced. Cancellation is cooperative while staging
and verifying the data. Once the final rename starts it cannot be recalled.
See [delivery and private copies](export.md) for the corresponding CLI commands.

## Selection canvas

Open a local project with a selection and choose **Холст**. The built-in
browser examples have no persistent canvas. Opening older projects for editing
upgrades the database to schema 11. Work on a copy when testing.

| Task | Control |
| --- | --- |
| Place a reference | Click a thumbnail to center it or drag it to the desired spot. Pick a ribbon to filter the shelf. The orange button adds new images from this page. |
| Find an image | Click an already placed thumbnail, or use the shortcut for the focused image. Select one image and click **В ленте ↗** to reveal it in the selection. |
| Move the view | Drag empty space, hold Space and drag over a card, or use the middle button. Zoom with the wheel or the zoom buttons. |
| See the whole composition | Double-click the background or use **Вписать всё**. Double-click an object to fit it. F fits the selection or the whole canvas. |
| Move several cards | Shift-click, or Shift-drag a box from empty space. Drag the selection to move it. Drag the lower right handle to resize. Use arrows to nudge and Shift for larger steps. |
| Arrange and annotate | Group with Cmd/Ctrl+G and ungroup with Shift added. Rotate photos by quarter turns. Add a note with **＋ Заметка**. Arrange two or more selected objects or the full board. |
| Undo a change | Cmd/Ctrl+Z and Cmd/Ctrl+Shift+Z use a 50-step history for this canvas session. Delete removes a placement. The underlying item stays in the library. |

Wait for **На диске** before quitting. If a save fails, retry it or explicitly
discard pending edits. A conflicting change requires reopening the canvas to
inspect the saved version. There is no automatic merge. The camera, selection
outline and undo history reset when leaving the canvas.

If **Продолжить** cannot verify a recent folder within five seconds, choose
**Открыть проект…** and select the folder in the system dialog. The timeout
applies to the read-only identity check. A late reply cannot open a project.

## Visual projects

![A selected poster with two references in the visual project editor](qa/m2-studio.png)

1. Create a local project and import a few JPEG or PNG files. The temporary
   browser examples are for selection only. In the native app, select an image,
   then **Визуальный проект**. The first draft starts with four variants.
2. Enter a task under **Бриф** and click **Сохранить версию B1**. The editor
   binds the first version to the draft. Later versions are opt-in. Preview
   what changes before switching. Unlock a pinned field before changing it.
3. Choose **+ Взять выбранную работу** and set its role. Add a second reference
   if needed. Clear **Вложить PNG** to record an idea without an attachment.
   **Что сохранить** stays private. **Что изменить** contributes to the prompt.
   A separate confirmation can copy a decision into the working brief.
4. Choose **Проверить запрос**. Inspect the text, variant count and attachments.
   **Создать демо-серию** starts a free local series. The simulator always uses
   the same four sample images regardless of the text. No external model runs.
5. The series menu shows slots in number order. Select a result and open
   **История** to follow a role to a parent. Pin an image to compare two
   branches at the same scale. **Начать ветку отсюда** creates a new draft.
   Existing pinned references carry over. Choose **Скопировать запрос** next
   to the series label to duplicate the complete original request, including
   its reference order and original brief. This starts no jobs. **Показать в отборе** returns to the
   board with the selected item focused. Use **Финал** to promote it.
6. Use **Экспорт… → Финал** with PNG for delivery. **История проекта** contains
   private source material and a trace from the focused card. Restore it from
   **Восстановить историю…** on the home screen. Prior jobs stay read-only.

Wait for **На диске** before quitting the application. Returning to the board
waits for pending saves. On an error, keep the editor open to recover text.
Reopen an interrupted series from its menu. An unresolved submission is never
automatically retried.

## Estimate and queue

Open a saved visual project with a published brief, a nonempty prompt and
up to two references. Choose **Смета и очередь**. The whole exercise runs
locally with fixed sample images. Prices and outcomes are synthetic.

1. Choose **Подключить симулятор** and **Частичный успех**. Leave the draft
   at four variants. **Проверить перед расчётом** shows the destination,
   model, exact prompt, roles and fingerprints of re-encoded PNGs. Original
   bytes cannot be selected in this exercise.
2. **Разрешить передачу и получить смету** permits the simulator to receive
   those inputs. The quote lasts 120 seconds. **Подтвердить резерв · 40**
   holds the available 40 test credits. The starting balance includes 40
   spent and 20 reserved out of 100. No real credits or login are involved.
3. Choose **Отправить из очереди** and **Проверить статусы**. Up to two
   variants run at once. Open the second result in the board and move it
   to Final. Return to the queue and repeat the two actions for the next pair
   before expiry. The third is declined without charge. The fourth remains
   unresolved and holds 10. **Сверить** looks for a matching job in the
   current simulator session. If found, check its status to finish.
4. **Снять ожидающие** releases only unsubmitted variants. **Запросить отмену**
   sends a request for accepted jobs. They may still finish and incur a
   simulated charge. If the estimate expired, stop the waiting variants
   and review a new estimate. A paused or interrupted download can be retried
   independently with **Повторить загрузку** after the displayed delay.
5. Opening a project restores local state offline. Reconnect explicitly.
   Known IDs remain usable. The simulator forgets its private lookup table
   after the project closes. Missing evidence leaves the reservation held.
   A private copy lists previous series as historical and starts with its
   own test balance. Reopen the original to continue.

There is no background polling. The queue controls are available only in the
native application. See [S3](qa/M4-mock.md) for reproduction and limits.

## Verification

Run `npm run e2e` with Google Chrome installed. The Playwright flows exercise the
browser examples and a simulated delayed native reply. The [S2](qa/M2.md), [S3](qa/M4-mock.md), [S4](qa/M3.md) and [canvas](qa/Canvas.md) tests
also build native test binaries using the offline Cargo cache.
They require Python 3 and the desktop build prerequisites. Run `cargo test --locked` in
`src-tauri` for the native adapter, project switching, preview and recovery tests.
On macOS build a local application bundle without publishing it using
`npm run tauri build -- --bundles app --config '{"bundle":{"active":true}}'`.
