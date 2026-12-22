# mos_looks ScriptUI Editor Panel

`mos_looks_editor.jsx` is a dockable ScriptUI companion panel for the `mos_looks` (`mos.looks`) EffectCraft external helper. It provides tabbed editing across all four grading stages (`Subject`, `Color`, `Lens`, `Film`), 8 built-in presets, JSON import/export, and one-click writing of `preset`, `strength`, and `preset_json` to selected layers.

## Installation in EffectCraft

1. Ensure the `mos_looks` helper (`effectcraft-helper-mos-looks`) is installed and active (`EFFECTCRAFT_HELPERS=1` or **Effect ▸ Scan for Effect Helpers**).
2. Install the panel into your EffectCraft settings folder's `Scripts/ScriptUI Panels/` directory:
   - **UI**: **File ▸ Scripts ▸ Install ScriptUI Panel…** → pick `mos_looks_editor.jsx`.
   - **Linux**: `~/.config/effectcraft/Scripts/ScriptUI Panels/mos_looks_editor.jsx` (or `$XDG_CONFIG_HOME/effectcraft/Scripts/ScriptUI Panels/`).
   - **Windows**: `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\mos_looks_editor.jsx`.
   - **macOS**: `~/Library/Application Support/EffectCraft/Scripts/ScriptUI Panels/mos_looks_editor.jsx`.
3. Open **Window ▸ mos_looks_editor.jsx** to dock the panel.
   You can also run it once as a floating palette via **File ▸ Scripts ▸ Run Script File…**.

## Usage

- **Preset & Strength**: Selecting any of the 8 built-in presets populates all four tabs with the exact values from `helper/src/engine.rs`.
- **Stage Tabs**: Adjust `Subject`, `Color`, `Lens`, and `Film` parameters and stage enable switches.
- **Load / Save JSON**: Uses `File.openDialog` / `File.saveDialog`. If **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network** is disabled, the panel falls back gracefully with a status notice and exposes the serialized JSON in the text box so you can copy/paste via **Import Text**.
- **Read Layer / Apply to Selected Layer**: Reads or writes `mos.looks` (`preset`, `strength`, `preset_json`) on the selected layer(s) in the active composition, wrapped in a single undo group.

## Compatibility & Future Native Panel

- Written in ES3-compatible JavaScript with no `eval` (includes a standalone JSON serializer and recursive-descent parser).
- Uses only EffectCraft-supported ScriptUI controls (`panel`, `group`, `dropdownlist`, `checkbox`, `slider`, `edittext`, `button`, `statictext`, `tabbedpanel` / `tab`).
- Future versions can replace or complement this ScriptUI panel with a native `storytold/craft-extensions` UI panel while keeping the exact same `preset_json` schema (`version: 1`) and pure-Rust `engine.rs` grading core.
