# Native desktop reference map

## Reading the map

| Register | How to use it |
| --- | --- |
| [Fixtures](../../src/native/fixtures.tsv) | Find one of 575 permanent IDs. Paths start under `src/`. The part names an embedded element, expression, slot or renderer. Follow the screen IDs back to the same table. V001 means shared shell. Consumers include transitive imports and runtime providers, so a screen is a candidate until observed in that state. |
| [Routes](../../src/native/routes.tsv) | Follow the parent and each outlet to a screen ID. The 68 paths come from the pinned desktop `app.js`, including shell pages and page modes. The connection view V002 mounts separately from `agentrq/desktop/src/renderer/main.js`. The web admin table is excluded. |
| [Platform](../../src/native/platform.tsv) | Stable IDs map platform behavior to native source. IDs 154–178 track the pinned desktop contract. Use the OS columns for manual verification. |
| [Linux observations](../../src/native/linux.tsv) | Each sample lists the requested route or action, actual matched records, mounted fixture IDs and counts by role, input type or tag. A mounted component may be hidden. The controls column counts DOM elements with layout rectangles, including containers with roles. |
| [Isolated states](../../src/native/isolated.tsv) | Join each newly observed owner to its fixture, input source and screenshot digest. Some A2UI children share a card. |
| [Boolean inputs](../../src/native/boolean.tsv) | Each compiler assignment points to a test observation or a WebKit replay in the task attachment. A dash means no declared Boolean prop. |
| [Billing and organization](../../src/native/billing.tsv) | The requested case, matched path, extra owners, visible control count and image digest distinguish real and simulated responses. |

## States to exercise

Run the [indexers](../../src/native/README.md) for each pin. Join each element
to its owner and each variant to the same ID. Apply the enclosing conditions
together. Test each loop with zero, one and many items, including
reordering and duplicate labels. Check supplied, omitted and fallback slots,
dynamic component changes, enter and leave interruptions and focus restoration
after a teleport. Capture hover, keyboard focus, pressed, disabled, selected,
empty, busy, failed and long content together wherever reachable. Cross these
with narrow and wide layouts, light and dark, and 100%, 150% and 200% scale
on each OS. Record why an impossible combination is excluded.

The compiler locates 7,729 desktop elements, including 1,871 inside or on
loops. The historical input matrix retains 790 combinations across 293 Vue sources, including
the empty assignment for a component without flags. Non-boolean declarations,
template bindings, user data and provider responses require additional cases.

| Surface | Fixtures and transitions |
| --- | --- |
| Entry and identity | V002 blank, unreachable and saved server, V016 login and signup, AV001 public invitations (check the team email notice under providers with offered true, false and unavailable), V015 lock, OS006–007 auth and return. Try signed out, resumed callbacks, expired session, multiple profiles, missing account and missing IDs. |
| Shell and menus | V001, C031, C087, C134, U001–002, U030–034 and OS001–005. Collapse, open forks from the sidebar, check page titles, drag, update, mute and reopen. Check native focus, tray and keyboard behavior against the platform rows. Open Help → Open source licences by keyboard and check the screen reader label and the installed text. |
| Navigation and shortcuts | C097 and C022. Cmd/Ctrl+K finds tasks, N creates, W and M switch workspace and machine, P opens Pano, ? opens help. C/T select chat or trajectory. On lists / searches and C creates. In Projects use C and / for projects or issues, S to work on an issue. Check typing targets, dialogs, arrows, Enter and Escape. |
| Desktop keys | OS002 and `native/crates/core/src/menu.rs` cover the global Cmd/Ctrl+Shift+N, Cmd/Ctrl+backslash panel toggle, zoom, full screen, edit, reload and window commands. Repeat with guest focus. JS018–027 cover terminal paste, Escape, interrupt, Tab, reverse Tab, arrows and Return. |
| Nested chat | RV001–005, C080, V026. Open a task under a list or workspace, a board chat, Pano board or document chat and team chat. Change only the task ID, resize across the split breakpoint, navigate back and forward and check scroll and draft retention. |
| Dialogs and drawers | C069, DY006, TP006 and SL019 cover the shell. Check div and form, panel and standard, anchored and centered, widths, danger, icon, footer, backdrop, dismissal and focus return. Search fixtures for modal, dialog, popover and menu. C033, C034, C036, OS009 and JS002–008 cover Mermaid, math, HTML, zoom and fallback. |
| Permissions | C013, C083 and C133 cover approvals, consent and grants. C098, C099, U003, U005–008 and U045–051 cover guest loading, permission request, allow, block, timeout, list, revoke, full view and failure. Repeat with an empty list, saved decisions and a removed site. |
| Generated content | DY018 dispatches the 20 A2UI types in A014. Check unknown type, model update, repeated children, pending and answered actions, failed validation, pinned and embedded cards. |
| Settings | V005 account tabs include general, notifications, presets, connections, profile and danger. V034 workspace tabs include general, automations, notifications, memories, presets, skills, git, Slack, input, storage, danger and contributed tabs. Test initial query, invalid query, explicit tab selection, fork restrictions and dirty navigation. |
| Server flags | Test all seven bundled add-ons in combination. Projects routes also need Teams. V019 replaces gated screens when off. Public invitations still load and can report refusal. DY019 maps organization and billing, DY030 maps sharing and webhooks. Exercise member, owner and read-only variants. Authz and Limits contribute no desktop route. DY021 and DY023 have no bundled provider here. |
