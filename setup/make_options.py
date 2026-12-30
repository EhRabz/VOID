"""Writes the options of both F10 menus from the launcher's list.

launcher/src/engine-options.json is the one list of the game's own options (Screen Effects, Experimental and the
others). The launcher reads it as it is. After a change of it, run this file: it writes the same list for the menus.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NATIVE, CLASSIC = 'native/game/crates/darner-pc/src/panels/f10/options.rs', 'engine/crates/larp-hle/src/settings/options.rs'
# Native's own, which Classic's menu does not list.
NOT_IN_CLASSIC = {'frame_pacing', 'neural_rendering_model', 'neural_rendering_style', 'tree_detail_distance'}


def text(value):
    return json.dumps(value, ensure_ascii=False)


def table(options, native):
    lines = ['// Made by setup/make_options.py from launcher/src/engine-options.json. Change that list, not this file.',
             'use super::look::{BatchField, Extra};', '', 'pub(super) const EXTRA: &[Extra] = &[']
    for o in options:
        values, names, first = list(o['values']), list(o['names']), 0
        if o['default']:
            first = values.index(o['default'])
        else:
            values.insert(0, 'default')
            names.insert(0, 'Default')
        lists = [', '.join(map(text, part)) for part in (values, names)]
        lines.append(f'    Extra {{ field: BatchField {{ key: {text(o["key"])}, label: {text(o["label"])}, choices: &[{lists[0]}], default: {first}, '
                     f'switch: {str(o["kind"] == "switch").lower()}, optional: false, description: {text(o["hint"])} }}, names: &[{lists[1]}], '
                     f'slider: {str(o["kind"] == "slider").lower()}, classic: {text(o["classic"])}, tab: {text(o["tab"])}, section: {text(o["section"])} }},')
    return '\n'.join(lines + ['];', ''])


if __name__ == '__main__':
    options = json.loads((ROOT / 'launcher/src/engine-options.json').read_text(encoding='utf-8'))
    for path, listed in ((NATIVE, options), (CLASSIC, [o for o in options if o['key'] not in NOT_IN_CLASSIC])):
        (ROOT / path).write_text(table(listed, path == NATIVE), encoding='utf-8', newline='\n')
        print('Wrote', path)
