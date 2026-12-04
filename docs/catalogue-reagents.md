# Catalogue reagent quantities

Both builders download the wowforever.ninja profession indexes. The
[shared corrections file](../python/catalogue_reagent_corrections.json) records
the output and both full reagent baskets for each corrected spell. A build
accepts the recorded published basket or the verified client basket, emits
client quantities, and preserves page order. A changed output, third basket,
or duplicate spell aborts before writing the catalogue. A missing spell
produces a warning on standard error. Use a new client extract to check whether
the saved correction still matches the game.

Run `everledger refresh catalogue` or `python/everledger refresh catalogue`
before generating a fresh market snapshot. Ship the corrections file alongside
the Python builder. The Rust binary embeds the same file. All consumers take
the quantities from the rebuilt catalogue. The addon reader retains its client
schematic check.

## December 3, 2026 audit

The live MacBook CLI returned these pre-hotfix quantities from the same
catalogue used by the hourly schema 3 snapshot producer. The November 21 patch
was on an archived branch outside both installed producer lineages.

| Spell | Corrected reagent | Published → client | Other client reagents |
| --- | --- | ---: | --- |
| 3758 Green Woolen Bag | Bolt of Woolen Cloth | 4 → 5 | 1 Green Dye, 1 Fine Thread |
| 6688 Red Woolen Bag | Bolt of Woolen Cloth | 4 → 5 | 1 Red Dye, 1 Fine Thread |
| 6693 Green Silk Pack | Bolt of Silk Cloth | 4 → 5 | 3 Heavy Leather, 3 Fine Thread, 1 Green Dye |
| 6695 Black Silk Pack | Bolt of Silk Cloth | 5 → 6 | 1 Black Dye, 4 Fine Thread |
| 12079 Red Mageweave Bag | Bolt of Mageweave | 4 → 5 | 2 Red Dye, 2 Heavy Silken Thread |

The December 3 MacBook CraftProfit cache supplies four of the five entries.
Green Silk Pack was absent from both saved caches. Its full basket comes from
ForeverDB's November 29 client extract for build 1.60.1.71139. Blizzard's
November 11 notes corroborate the five bolt changes.
[ForeverDB spell 6693](https://foreverdb.net/spell/6693) ·
[Blizzard hotfix notes](https://us.forums.blizzard.com/en/wow/t/wow-forever-hotfixes-december-3-2026/2403040)

The audit uses CraftProfit's `recipeCache` in the MacBook's
`_forever_/WTF/SavedVariables/Blizzard_Console.lua` (the November 21 archive
and December 3 capture) plus the single ForeverDB entry. Extract only the
packed cache chunks, in order, with a semicolon between chunks. The entries
are `spell:output:min:max:slots`, with base-36 numbers and semicolon delimiters.
Slots are `quantity.item[.alternative...]`, separated by pipes. The audit
requires a unique catalogue row and one agreed schematic with a single choice
per slot, sums quantities by item ID, and compares both missing/extra items
and quantity changes. It reports disagreements independently of ordering.

```sh
python3 scripts/audit_catalogue_reagents.py catalogue.json \
    client-nov21.txt client-current.txt client-foreverdb-6693.txt
```

| Audit input | SHA-256 of packed text |
| --- | --- |
| `client-nov21.txt` | `cae5683547eef3b4bba1cfb70f9a431287efb7120e511e7bb8fc6ec790101336` |
| `client-current.txt` | `3fe9d0ab457f34f56487f2e9f142437fb50665f96c0534d1683edfbf5ccc8761` |
| `client-foreverdb-6693.txt` | `9f975074ba2fde706058cbadb5710cd191e43f55bc4bd99c8e3c0802812f8e09` |

The captures supplied 374 distinct spell IDs, of which 371 matched a
checkable catalogue row. The 3 client-only IDs were 3420, 8681, and 435841.
Of 2,235 catalogue rows, 366 matched before the fix, 5 had reagent
disagreements, and 1,864 lacked a checkable second source. All five reagent
disagreements above are corrected. The audit still flags spell 7420,
Enchant Chest – Inferior Stamina. Its reagents match, both sources lack an
output item ID, and its saved client yield is 2 against a catalogue
default of 1. It has no market margin.

## Scan replay

Both builders fetched all 12 live profession pages into empty data
directories. The resulting 2,235 recipes had zero reagent differences
against the 371 checkable schematics. The same AHledger response from
December 4 at 04:08:12 UTC (December 3 at 11:08:12 p.m. Eastern) fed
both CLIs and the schema 3 producer. Its SHA-256 was
`635b00a812ce3efc7dcce3c3f0a42b534c9aa1017cc44a5462b3d5b7f506e051`.

Black Silk Pack's six-bolt basket cost 6,810c, up from 5,911c. Its CLI
planning margin was 22c, down from the stale estimate of 921c. A Lua
replay through the MacBook's EverledgerMarket reader returned the schematic
conflict on all five original rows and a priced row for all five rebuilt
rows. The Lua check supplied the captured schematic data through a stub of
the client API. Rust and Python agreed on every snapshot recipe result and
exactly the five affected rows changed on the captured scan.

## Learnings

Parser and language parity can confirm the same stale upstream values.
Check recipe facts against an independently captured source and record the
denominator. Keep one verified copy of each complete basket so an unrelated
reagent change triggers review. Trace the scheduled producer as well as the
installed CLI when they have separate release lineages.
