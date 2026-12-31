# Native desktop reference map

Step 01 of the [Rust desktop plan](https://app.agentrq.com/pano/0oTnYsCmw0I).
This inventory records the Tauri reference. Native implementation, pixel
comparison and review remain open for every [checklist entry](https://app.agentrq.com/pano/0oTpIFAwab4).

## Reading the map

| Register | How to use it |
| --- | --- |
| [Fixtures](../../src/native/fixtures.tsv) | Find one of 603 permanent IDs. Paths start under `src/`. The part names an embedded element, expression, slot or renderer. Follow the screen IDs back to the same table. V001 means shared shell. Consumers include transitive imports and runtime providers, so a screen is a candidate until observed in that state. |
| [Routes](../../src/native/routes.tsv) | Follow the parent and each outlet to a screen ID. The 69 paths come from the pinned desktop `app.js`, including shell pages and page modes. The connection view V002 mounts separately from `agentrq/desktop/src/renderer/main.js`. The web admin table is excluded. |
| [Platform](../../src/native/platform.tsv) | Each line number points into the [Tauri checklist](desktop-tauri-parity.md), including its commands, events and manual instructions. Owners are proposed native responsibilities. Port the named test or manual step. Linux, macOS and Windows start open wherever applicable. The matrix covers all 114 rows, including the contract, three Tauri Node download members and both guest members. |
| [Linux observations](../../src/native/linux.tsv) | Each sample lists the requested route or action, actual matched records, mounted fixture IDs and counts by role, input type or tag. A mounted component may be hidden. The controls column counts DOM elements with layout rectangles, including containers with roles. |
| [Isolated states](../../src/native/isolated.tsv) | Join each newly observed owner to its fixture, input source and screenshot digest. Some A2UI children share a card. |
| [Boolean inputs](../../src/native/boolean.tsv) | Each compiler assignment points to a test observation or a WebKit replay in the task attachment. A dash means no declared Boolean prop. |
| [Billing and organization](../../src/native/billing.tsv) | The requested case, matched path, extra owners, visible control count and image digest distinguish real and simulated responses. |

## States to exercise

Run the [indexers](../../src/native/README.md) for each pin. Join each element
to its owner and each variant to the same ID. Apply the enclosing conditions
together. For example, the single-line field in C040 needs the field node and
excludes multiline. Test each loop with zero, one and many items, including
reordering and duplicate labels. Check supplied, omitted and fallback slots,
dynamic component changes, enter and leave interruptions and focus restoration
after a teleport. Capture hover, keyboard focus, pressed, disabled, selected,
empty, busy, failed and long content together wherever reachable. Cross these
with narrow and wide layouts, light and dark, and 100%, 150% and 200% scale
on each OS. Record why an impossible combination is excluded.

The compiler locates 7,849 desktop elements, including 1,986 inside or on
loops. The 123 location-specific rows cover 34 dynamic components, 47 slots,
12 teleports, six transitions, five outlets and 19 HTML sites. The input
matrix enumerates 796 boolean combinations across 298 Vue sources, including
the empty assignment for a component without flags. Non-boolean declarations,
template bindings, user data and provider responses require additional cases.

| Surface | Fixtures and transitions |
| --- | --- |
| Entry and identity | V002 blank, unreachable and saved server, V016 login and signup, V015 lock, OS006–007 auth and return. Try signed out, resumed callbacks, expired session, multiple profiles, missing account and missing IDs. |
| Shell and menus | V001, C031, C087, C134, U001–002, U030–034 and OS001–005. Collapse, switch tabs, drag, update, mute and reopen. Check native focus, tray and keyboard behavior against the platform rows. |
| Navigation and shortcuts | C097 and C022. Cmd/Ctrl+K finds tasks, N creates, W and M switch workspace and machine, P opens Pano, ? opens help. C/T select chat or trajectory. On lists / searches and C creates. In Projects use C and / for projects or issues, S to work on an issue. Check typing targets, dialogs, arrows, Enter and Escape. Test extension contributions via `useExtensionShortcuts.js`. |
| Desktop keys | OS002 and `tauri/core/src/menu.rs` cover the global Cmd/Ctrl+Shift+N, Cmd/Ctrl+backslash panel toggle, zoom, full screen, edit, reload and window commands. Repeat with guest focus. JS018–027 cover terminal paste, Escape, interrupt, Tab, reverse Tab, arrows and Return. |
| Nested chat | RV001–005, C080, V026. Open a task under a list or workspace, a board chat, Pano board or document chat and team chat. Change only the task ID, resize across the split breakpoint, navigate back and forward and check scroll and draft retention. |
| Dialogs and drawers | C069, DY006, TP006 and SL019 cover the shell. Check div and form, panel and standard, anchored and centered, widths, danger, icon, footer, backdrop, dismissal and focus return. Search fixtures for modal, dialog, popover and menu. C033, C034, C036, OS009 and JS002–008 cover Mermaid, math, HTML, zoom and fallback. JS030 covers extension drawers, including missing providers and failure. |
| Permissions | C013, C083, C133 and D001 cover approvals, consent and grants. C098, C099, U003–008 and U045–051 cover guest loading, permission request, allow, block, timeout, list, revoke, full view and failure. Repeat with an empty list, saved decisions and a removed site. |
| Generated content | DY018 dispatches the 20 A2UI types in A014. Check unknown type, model update, repeated children, pending and answered actions, failed validation, pinned and embedded cards. X001–017 cover the extension tree, including nested groups, tone, link refusal, changing options and preserved drafts. |
| Settings | V005 account tabs include general, notifications, presets, connections, profile and danger. V034 workspace tabs include general, automations, notifications, memories, presets, skills, git, Slack, input, storage, danger and contributed tabs. Test initial query, invalid query, explicit tab selection, fork restrictions and dirty navigation. |
| Server flags | Test all seven bundled add-ons in combination. Projects routes also need Teams. V019 replaces gated screens when off. Public invitations still load and can report refusal. DY019 maps organization and billing, DY030 maps sharing and webhooks. Exercise member, owner and read-only variants. Authz and Limits contribute no desktop route. DY021 and DY023 have no bundled provider here. |

## Linux evidence and remaining work

The reference used desktop `25089db` as inherited by `0291c64`, core
`8b60e90b` and Pro `82606113`. The debug Tauri shell ran with bundled
assets on Linux arm64 under Xvfb and WebKitGTK, with isolated SQLite data.
The 208 samples in task `0oTsMa6j211` comprise two connection states, 89
requests each against core and the Pro QA server, and 28 additional actions.
Pro enabled Teams, Projects and Webhooks. The QA server used the pinned
Playwright setup and its test-only license. No production account was used.

After a fixture settles, import `observe` from `src/native/observe.mjs` and run
`await session.evaluate('(' + observe.toString() + ')()')` with the
[driver](../../src/tauri/scripts/lib/webdriver.mjs). Use scratch profiles only.
Resolve Vue names using the source basename. Inspect the parent chain for
minified names. In this build `J` under ProjectMark was I013 and TeamBar was
I014. Exclude Vue router and transition wrappers from the component count.

The scan requested each path in table order with a sample workspace, task and
team, active filter and placeholder IDs elsewhere. It then tried 20 settings
queries. Redirects, empty and error states count only as observed outcomes.
In particular, a query change alone left the workspace General tab mounted.
Clicking Sharing and Webhooks mounted TM012 and WH006. The two generated cards
used the pinned `qa/tests/a2ui-inputs.spec.js` choice and form fixtures.

The initial scan mounted 164 of 298 Vue owners. A second run at `7d595fc`
used the same pins with Authn and Stripe enabled in an isolated Pro QA server.
The owner saw billing, the organization tab and the billing tab. Opening
`/no-plan` as owner returned to `/billing`. The `fixture-` samples inject a
billing error, an offer and a closed member account. Retry restored the real
tab. No payment or subscription was created.

The Linux archive on task `0oTsMa6j211` also covers the other 134 Vue owners
and JS001 in a Tauri test window. It replays test inputs with fixture
providers, including generated A2UI children and the extension form. Of
773 replays, 737 had layout boxes. Hidden states count as mounts. For the
796 Boolean assignments, 472 were observed by instrumenting Vue mounts and
updates in the pinned test suites and 324 by separate WebKit replays.
These counts describe reference coverage. They do not prove every backend
transition or provide native, accessibility or cross-platform approval.
Follow the [verification steps](../../src/native/README.md) to check the images.

## Upstream watch

Check each pin against the route test in CI. Desktop main `a9cd568` added
MarkdownFile. The separate planning preview at core `cb7b3de` and Pro
`cb1257e` has 70 patterns, including account analytics. It replaces the
Markdown-only preview with TextFile, adds CSV and plain text, and changes
archive visibility and task creation from forks. See the checklist for
the other additions. Keep those IDs separate from this v0.38.0 baseline.

Desktop registers add-ons alphabetically. Pro tests its Teams-first list.
The route suite checks both lists across all 128 server selections for
identical WebMCP tool names, input schemas and annotations after sorting.
Preserve desktop order when comparing behavior.

## Step 02 renderer evidence

[Task 0oTsNsHYTqp](https://app.agentrq.com/task/0oTsNsHYTqp) ·
[Replay](../../src/native/README.md#replay-the-step-02-renderer-fixtures) ·
[Revisions](../../src/native/capture/sources.json) ·
[Cases](../../src/native/capture/cases.mjs)

Linux ARM64 Playwright WebKit produced 576 pinned images and 1,344 preview
images across 800, 1023, 1024 and 1440 × 800 CSS pixels, light and dark,
1×, 1.5× and 2× device pixel ratios. Six videos cover the panel drag on
both builds and Markdown scroll, switch and dismissal on the preview.
All responses are synthetic. No provider was contacted. The isolated mounts
use component inputs. Screen examples mount the shared desktop app with
memory history. These are renderer references. Tauri shell, native display
scaling, pixel approval and physical-device comparisons stay open.

| Desktop 725706e with core 8b60e90 and Pro 8260611 | Preview with core cb7b3de and Pro cb1257e |
| --- | --- |
| C100 and TM013 list workspaces. Task rows live in the view. | C157–C161 add archive, activity marks, nested rows and shared tasks. TM013 shows individual activity. JS044 opens the parent form with north selected. Archived disappears with hasArchived false. |
| No C155, C156, JS043 or V036. | Maintenance, Markdown and CSV preview and source, plain text, comma and semicolon parsing, and account analytics. Root keeps the query and opens the list at 1023 and board at 1024 with board remembered. |
| AV007, AV008, B002 and C030. Account and organization use the core dialog. | Stripe supplies B005 when enabled. Core fallback remains. Both builds include failure, retry and closed member examples. |

Pro main points at core 015c1b3. The preview tests the requested two main
tips together. Never count its extra cases against the desktop gitlinks.
Each PNG has a JSON sidecar with the source triple, route, fixture inputs,
response paths and statuses, active control, keys, accessibility snapshot,
element rectangles, horizontal overflow, line starts by UTF-16 offset in
direct text nodes and a SHA-256 digest. Source switches focus the preview
radio then use Right. The archive toggle uses Enter. Fork actions use
Shift+F10 then Enter. The disabled deletion button is never submitted.

A separate Linux check of Pro 8883f8f with the same core covers the change
to assigned plan names and ended-plan messages. Of 56 light 1× examples at
1024 px, 52 matched the preview exactly. The other four changed only inside
the button behind a deletion dialog and reproduced on the same build.
Move the pointer off the opener before comparing. All 168 preview dialog
pairs then matched, as did 72 repeats on the desktop pins. See the
comparison hashes on task `0oTsNsHYTqp`. This last comparison used the
active Pro plan fixture and does not cover every assigned plan name.

Measure the sidebar scrollbar separately. On macOS WebKit the preview with
Archived has a 218 px row and a 6 px scrollbar. Without Archived the row
uses all 224 px. Compare row and scrollbar together before flagging drift.

## Shared controls

The [Step 06 gallery](../../src/native/gallery/README.md#shared-controls)
separates the pinned controls from upstream sidebar and menu additions.
Check the per-track interaction report for keyboard overlap at each blocker
count. Preserve the older wait-menu result when comparing desktop builds.
For C054 compare selected and disabled tools alongside the open menu.
For C116 check the bottom edge after five rows, then remove a blocker and
use Up to reach the last result above the simulated keyboard.
Leave checklist rows open until visual and interaction review is complete.
