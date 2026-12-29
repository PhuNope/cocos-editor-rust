# GD4b FileSystem navigation and dependency owners

Goal: Windows editor user can find resources by path/type/UUID, pin favorites and revisit recent resources, and inspect direct persisted resource owners without editing sources.
- [ ] Project-local user settings for Favorites (128 max) and existing Recent (20); preserve legacy exact URL+ID match, resolve unique UUID after GD4a migration, no fallback to replacement path, keep unavailable entries removable. Never write project metadata on browsing.
- [ ] Assets toolbar All/Favorites/Recent, path/name/ID/type search, display full paths, pin/unpin including folders; existing open/inspect and DnD behaviors retained. Quick Open still revalidates exact current URL+UUID.
- [ ] Explicit dependency audit on saved scene, prefab/variant (including typed overrides), scriptable, renderer and material files. Typed Asset values and explicit prefab base/link; native material Effect via validated .meta UUID, sampler via typed IDs. Direct stored references only, not transitive or unsaved document state, no arbitrary string inference; invalid/oversized files visibly incomplete. Locate through fresh identity check. Bounded read and snapshot refresh.
- [ ] Tests: move/migration, replacement/collision, persistence, query filtering, typed traversal negative text controls, malformed/size limit, native Effect mapping, complete Windows ZIP/G0 and existing managed runtime gates.
Non-goals: import/reimport queue, dependency graph transitive and script-code inference, delete automation, Linux/macOS editor.
