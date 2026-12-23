# 0025. Authorize individual item reads separately

Accepted on 2026-12-13.

[ADR 0078](0078-runtime-tasks.md) replaces the optional item selector with an explicit access choice.

A participant wants to show Friday's note while keeping Monday's note private. The collection list and subscription rights in [ADR 0018](0018-private-readers.md) would reveal both.

## Decisions

Extend the typed reader request with an optional item address. With an item, derive the exact IDS item scope and only the Read right. Without one, retain the collection grant and its existing wire representation. Show the scope and all rights at the agent console. Require separate operator decisions for introductions and directory visibility. An item grant cannot establish an independent reader for collection backups or release a collection key.

## Consequences

The reader must know the item's address. A service grant alone permits no circuit or assignment lookup. The IDS checks each subsequent read, including one on a previously opened circuit. Track local withdrawal attempts until the provider confirms them. An earlier copy can persist. The [reader scenario](../../features/network/devices.feature) checks each decision independently.
