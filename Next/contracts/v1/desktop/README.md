# Desktop session v1

The local adapter binds a fresh session to a native directory handle. Opening or
closing a session never accepts a path from JavaScript. The only project selector
is the native dialog. A cancelled dialog returns null. A successful opening returns
a session and bounded window. A close targets only the specified session.

Each request contains session, selection (nullable), offset and an action. Actions
are tagged with op. State and window read the current view. Focus takes a revision
and optional item. Create_selection initializes an unselected project. Edit takes a
unique ID, revision and a move, undo or redo. The session supplies the project ID.
The desktop adapter implements the local selection subset of the v1 semantics.
The typed request shape is in the [Rust adapter](../../../apps/desktop/src-tauri/src/session/mod.rs).

Replies include the session, project, selection, focus, revision, count, offset,
up to 60 cards, changed IDs, replay status and a conflict flag. A conflict refreshes
the window and never retries the losing intent. A replay has no changed rows.
Never apply a response after closing a session, replacing its project, accepting a
newer revision or issuing another view request. The [fixture](session.json) starts
with item 06 in candidates. Deltas are relative to the starting revision.
