# Native reference fixtures

These five unmodified JSON files were copied from the project's own Cocos engine fork at commit [6f485e3c6f68a148d00db738e866e67dbd80cae9](https://github.com/PhuNope/cc-engine-custom/tree/6f485e3c6f68a148d00db738e866e67dbd80cae9).

| Local file | Original engine path |
|---|---|
| scene-2d.scene | editor/assets/default_file_content/scene/scene-2d.scene |
| Sprite.prefab | editor/assets/default_prefab/ui/Sprite.prefab |
| Label.prefab | editor/assets/default_prefab/ui/Label.prefab |
| Button.prefab | editor/assets/default_prefab/ui/Button.prefab |
| Layout.prefab | editor/assets/default_prefab/ui/Layout.prefab |

They are reference data, not exported editor assets or complete importable projects. Asset references in them may require dependencies not included here. Do not regenerate them from the exporter under test. Run `node tools/check-scene-format.mjs` to check the mapping inventory. See [format contract](../../../docs/SCENE_FORMAT_MAPPING.md).

EV8: the empty retired callback field in the upstream Button fixture has been removed for current runtime use. Original bytes are preserved under tests/fixtures/event-migration/cocos38-Button-legacy.prefab (offline migration only).
