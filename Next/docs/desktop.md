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

## Local projects and sessions

**Новый проект** creates an unused directory with an empty selection. Opening a
project for editing can trigger a [verified upgrade](adr/003-storage.md).
Choose an existing selection, click a card, then choose its destination in the
bottom bar. Undo and redo apply to that selection. The arrows above the ribbons
page through source order in groups of up to 60 items. Ribbon counts cover the
current page. Window virtualization and complete keyboard navigation are later tasks.

Each opening has a fresh native session. No web request accepts a local path.
Rust rejects closed sessions and returns a fresh window on revision conflict. The
client checks session, project, revision and request order before replacing a view.
Only the bounded page, focus, selection summaries and changed IDs cross the bridge.
The [shared scenario](../contracts/v1/desktop/session.json) runs against both the
in-memory TypeScript examples and the persistent Rust adapter.

From `apps/desktop/src-tauri`, run `cargo test --locked --test desktop_session`.
From `Next`, run `cargo test --locked --test window` for serialized 100k-item pages.
