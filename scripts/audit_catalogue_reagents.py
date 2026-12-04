#!/usr/bin/env python3
"""Compare catalogue recipes with packed CraftProfit client schematics."""
import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path


def schematics(paths):
    captures = defaultdict(set)
    skipped = defaultdict(set)
    for path in paths:
        for entry in filter(None, path.read_text(encoding='utf-8').strip().split(';')):
            spell, output, low, high, slots = entry.split(':')
            spell_id = int(spell, 36)
            basket = Counter()
            for slot in filter(None, slots.split('|')):
                quantity, *items = (int(value, 36) for value in slot.split('.'))
                if len(items) != 1 or min([quantity, *items]) <= 0:
                    skipped[spell_id].add('slot lacks a unique positive reagent')
                    break
                basket[items[0]] += quantity
            else:
                captures[spell_id].add((
                    int(output, 36) or None, int(low, 36), int(high, 36),
                    tuple(sorted(basket.items())),
                ))
    return captures, skipped


def audit(catalogue, sources):
    recipes = defaultdict(list)
    for profession, group in catalogue['professions'].items():
        for recipe in group['recipes']:
            recipes[recipe['spell_id']].append((profession, recipe))
    captures, skipped = schematics(sources)
    checked = Counter()
    missing, uncheckable, reagents, outputs = [], {}, {}, {}
    for spell in sorted(captures.keys() | skipped.keys()):
        if spell not in recipes:
            missing.append(spell)
            continue
        rows = recipes[spell]
        client = captures[spell]
        if len(rows) != 1 or len(client) != 1 or skipped[spell]:
            uncheckable[spell] = dict(catalogue_rows=len(rows), distinct_schematics=len(client),
                                      slot_issues=sorted(skipped[spell]))
            continue
        [(profession, recipe)] = rows
        [(output, low, high, basket)] = client
        expected = dict(basket)
        actual = Counter()
        for reagent in recipe['reagents']:
            actual[reagent['item_id']] += reagent['qty']
        checked[profession] += 1
        if actual != expected:
            reagents[spell] = dict(name=recipe['name'], catalogue=dict(actual), client=expected)
        result = recipe['result']
        if (result['item_id'], result['qty'], result['qty']) != (output, low, high):
            outputs[spell] = dict(name=recipe['name'], catalogue=result,
                                  client=dict(item_id=output, quantity_min=low, quantity_max=high))
    total = sum(map(len, recipes.values()))
    covered = sum(checked.values())
    return dict(catalogue_rows=total, checked=covered, unchecked_catalogue_rows=total-covered,
                checked_by_profession=dict(checked), client_only_spells=missing,
                uncheckable=uncheckable, reagent_disagreements=reagents, output_disagreements=outputs)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('catalogue', type=Path)
    parser.add_argument('schematics', type=Path, nargs='+')
    args = parser.parse_args()
    result = audit(json.loads(args.catalogue.read_text(encoding='utf-8')), args.schematics)
    print(json.dumps(result, indent=2, sort_keys=True))
    raise SystemExit(bool(result['reagent_disagreements'] or result['uncheckable']))
