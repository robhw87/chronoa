# Chronoa Architecture — Design Summary

> Fork of ForgeERP with a partitioned, multi-tenant event-sourced design.
> This document captures the decisions, trade-offs, and starter path agreed during design review.

---

## 1. Core Design

Chronoa is an **event-sourced, multi-tenant ERP** where one logical entity is **partitioned across multiple streams by concern**, keyed by a composite stream key.

### Stream key (identity)

```
(org_id, org_site, record_type, record_id, sequence_number)
```

- `org_id` — organisation UUID (supplied by caller, from `OrgContext`/JWT; **never** DB-defaulted)
- `org_site` — composite string `"<org>|<site>"` (e.g. `"my_org|main"`)
- `record_type` — composite string `"<domain>|<subdomain>"` (e.g. `"inventory|mrp"`)
- `record_id` — aggregate UUID (supplied by caller, minted once at root creation; **never** DB-defaulted)
- `sequence_number` — monotonically increasing per stream

`record_type` is part of the **unique constraint**, so it is **identity, not metadata** — structurally immutable. It cannot be renamed via `UPDATE`; reclassification requires copy-forward migration (see §7).

### Design principle

**Complexity is per-domain and opt-in.** A domain with no satellites, no dependencies, no rules, and no config is, at runtime, identical to a single-aggregate system. Layers are added per domain, when a domain needs them, without touching other domains.

---

## 2. Stream Partitioning Model

### Root + satellites

- `domain|main` is the **root** stream. It owns `record_id` and is created first.
- `domain|sub` streams (e.g. `inventory|mrp`, `inventory|items`, `inventory|suppliers`) are **satellites** that reuse the same `record_id` and reference the root.
- Satellites are created **lazily** on first write (not at root creation). A satellite that is never used costs nothing.

### Satellite → root reference

The "foreign key" from satellite to root is **enforced in application code**, not by Postgres FK:

1. Before a satellite command runs, the dispatcher calls `ensure_root_exists(...)`.
2. Fast path: check the `domain|main` **projection**.
3. Fallback: check the **event store** (closes the projection-lag race).
4. Missing root → reject the command.

### Naming

- `main` is the reserved root subdomain (not `base`).
- Format enforced: `CHECK (record_type ~ '^[^|]+\|[^|]+$')` and `CHECK (org_site ~ '^[^|]+\|[^|]+$')`.
- No sentinel `record_id` values; org/domain-wide config uses a separate `record_type` (see §5).

---

## 3. Schema — `chronoa.main`

```sql
CREATE TABLE IF NOT EXISTS chronoa.main (
    id UUID PRIMARY KEY DEFAULT uuidv7(),

    org_id UUID NOT NULL,                 -- caller-supplied (OrgContext/JWT)
    org_site TEXT NOT NULL,               -- "my_org|main"
    record_type TEXT NOT NULL,            -- "inventory|mrp"
    record_id UUID NOT NULL,              -- caller-supplied; minted once at root creation
    sequence_number BIGINT NOT NULL,

    event_type TEXT NOT NULL,             -- e.g. "ItemCreated" (promoted out of payload)
    event_version INTEGER NOT NULL DEFAULT 1,
    occurred_at TIMESTAMPTZ NOT NULL,     -- domain time
    payload JSONB NOT NULL,
    metadata JSONB DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),  -- infrastructure time

    CONSTRAINT record_sequence_positive CHECK (sequence_number > 0),
    CONSTRAINT record_stream_unique
        UNIQUE (org_id, org_site, record_type, record_id, sequence_number),
    CONSTRAINT record_type_format CHECK (record_type ~ '^[^|]+\|[^|]+$'),
    CONSTRAINT org_site_format CHECK (org_site ~ '^[^|]+\|[^|]+$'),
    CONSTRAINT event_type_not_empty CHECK (event_type != '')
);

CREATE INDEX idx_stream
    ON chronoa.main (org_id, org_site, record_type, record_id, sequence_number);
CREATE INDEX idx_org_time
    ON chronoa.main (org_id, created_at);
```

### Field ownership

| Field             | Minted where                | When               |
| ----------------- | --------------------------- | ------------------ |
| `id` (event PK)   | DB default `uuidv7()`       | every row          |
| `org_id`          | org onboarding              | once per org       |
| `record_id`       | Rust, root-creation command | once per aggregate |
| `sequence_number` | event store (append)        | every row          |

### Event type vs record type

- `record_type` = **what stream this is** (analogous to ForgeERP `aggregate_type`).
- `event_type` = **what happened in this row** (analogous to ForgeERP `event_type`).
- They are **different** and must not be conflated. A row: `record_type='inventory|mrp'`, `event_type='MrpConfigured'`, `record_id=R`.

---

## 4. Command Execution Flow

```
Client
  → API (Axum): validate JWT → OrgContext
  → CommandDispatcher::dispatch(command)
      1. Resolve StreamKey (org_id, org_site, record_type, record_id)
      2. ensure_root_exists() (if satellite)
      3. LoadPlan = registry.plan_for(record_type)
      4. load_streams([target] + plan.dependencies)   ← BATCHED, one query
      5. Rehydrate aggregate from own events
      6. apply_external(dependency events)            ← mirrors root facts
      7. Resolve enabled rules (domain_rules, cached)
      8. Run invariant registry checks (blocking)
      9. handle(command) → new events
     10. append(events, ExpectedVersion::Exact(current))
     11. publish(EventEnvelope) → EventBus
  → Projections apply events → read models
  → AI runner (non-authoritative, optional)
```

### Concurrency

- Optimistic concurrency per stream: `ExpectedVersion::Exact`.
- Two-layer safety: `SELECT MAX(sequence_number)` check inside a transaction, **plus** the `UNIQUE` constraint (Postgres `23505` → `EventStoreError::Concurrency`).
- Fine-grained streams mean unrelated concerns (MRP vs suppliers) do **not** contend.

---

## 5. Dependency DAG (opt-in)

Dependencies are **declared** by each aggregate via `dependencies()`, built into a DAG **at startup**, validated, and precomputed into flat `LoadPlan`s.

### Startup sequence

```
1. Collect dependencies() from every registered Aggregate → edges
2. Build DAG
3. Validate:
     - every referenced record_type is declared (no typos)
     - acyclic (topological sort; fail on cycle)
     - depth ≤ MAX_DEPTH (e.g. 2)
     - every "domain|sub" transitively reaches "domain|main" (optional)
4. Precompute per-aggregate LoadPlan (transitive deps, topologically ordered)
5. Store LoadPlans in registry
```

**Any failure refuses to boot** — graph bugs become startup errors, not production hangs.

### Runtime

Dispatcher reads the precomputed `LoadPlan` (flat `Vec<RecordType>`). **No graph traversal, no recursion, no depth checks at runtime.**

### External event ordering

`apply_external` events must be applied deterministically. Order external events by `(occurred_at, record_type, sequence_number)`. Document this rule in `architecture.md` — changing it silently breaks mirror consistency.

---

## 6. Cross-Subdomain Invariants

### Where rules live (three layers, three jobs)

| Layer                 | Checks                                           | Where                                                                 | Timing                              |
| --------------------- | ------------------------------------------------ | --------------------------------------------------------------------- | ----------------------------------- |
| **Shape**             | types, nullability, enums, within-projection FKs | Projection table DDL                                                  | at projection write (backstop only) |
| **Policy (blocking)** | "MOQ requires stocked", thresholds               | **Invariant registry** in dispatcher, using aggregate state + mirrors | **before append**                   |
| **Policy (eventual)** | "supplier must exist" (advisory)                 | Cross-domain reader vs `domain                                        | main` projection                    | before append (advisory) or compensation |

**Business policy is never enforced in a projection** — a projection runs after commit and cannot reject the write.

### Mirror pattern

A satellite that needs a blocking check against root state mirrors the relevant root facts into its own aggregate via `apply_external`. Example: `inventory|mrp` mirrors `is_stocked` from `inventory|main` events. Mirrors must be covered by consistency tests — a root event added without a matching `apply_external` handler causes silent drift.

### Rule configuration — `domain_rules`

```sql
CREATE TABLE chronoa.domain_rules (
    org_id UUID NOT NULL,
    rule_id TEXT NOT NULL,           -- e.g. "mrp.moq_requires_stocked"
    enabled BOOLEAN NOT NULL DEFAULT true,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (org_id, rule_id)
);
```

- Rule **logic** lives in Rust (invariant registry).
- Rule **enable/disable** lives in this table, **cached per org**, invalidated on change.
- Missing row = enabled (default-on).
- **Source of truth is the `domain|config` event stream**; `domain_rules` is a **projection** of it (gives audit/history).

### Config streams

- `domain|config_org` — org/domain-wide config (one record per org; **no `record_id = org_id` sentinel**).
- `domain|config_item` — per-item overrides (`record_id = R`).
- Split into two `record_type`s (self-documenting, CHECK-able) rather than one with a sentinel.

---

## 7. `record_type` Immutability & Migration

### Why immutable

`record_type` is inside the `UNIQUE` constraint → it is a **coordinate of the event**, not a label. Changing it falsifies history, breaks projection cursors, orphans snapshots keyed on it, and dangles external references.

### What you _can't_ do

- Rename `inventory|items` → `inventory|assets` via `UPDATE`.
- Reclassify an existing stream's type.

### Correct migration = copy-forward

```
1. Create new stream (new record_id R') under the new record_type
2. Translate historical state into new events (AssetCreated, ...)
3. Append to old stream: ItemRetired { superseded_by: (assets, R') }
4. Redirect all new commands to the new stream
5. Keep the old stream forever (it is history)
```

- **Mint a new `record_id`** for the replacement (reusing R makes `record_id` ambiguous across types).
- **Retirement is an explicit terminal event**, not `StockAdjusted { qty: 0 }`. Zero ≠ retired.
- Dispatcher must **reject commands on retired streams** (aggregate state machine has a `Terminal` state).
- Translate **all** non-stock state (sku/uom/MRP/suppliers) explicitly — stock is one field.

### Signal

If reclassification happens **often**, the type boundary is wrong — merge the types into one with a discriminator field. Retire-and-recreate is for rare, deliberate corrections.

---

## 8. Projections & Read Models

### Role

- **Event log** = source of truth.
- **Snapshots** = cache aggregate state to speed up the **write path** (rehydration). Optional, rebuildable.
- **Projections** = denormalized views to speed up the **read path** (queries + cross-domain checks). Optional, rebuildable.

Correctness never depends on snapshots or projections.

### Projection design rules

1. **Shape, not policy.** Projection tables enforce types/nullability/enums/within-projection FKs. They **do not** enforce cross-stream business rules.
2. **No cross-projection FKs.** Projections consume multiple streams with no cross-stream ordering guarantee; an FK violation on out-of-order delivery becomes a poison message. **Denormalize** the fields you need instead.
3. **Within-projection FKs are fine** — ordering is guaranteed within a single stream.
4. **Delete restrictions.** One write path (projection `apply` + rebuild). `REVOKE DELETE, TRUNCATE` from the app role; a privileged rebuild role/function performs clears. Never FK projection → `chronoa.main`.
5. **Rebuild = clear + replay in `(org_id, org_site, record_type, record_id, sequence_number)` order**, tracking a cursor per consumed stream.

### Projection types

- **`domain|main` projection** — current state of roots; used for **cross-domain** existence/state checks.
- **`domain|sub` projection** — current state of a satellite concern; used for within-domain reads.

### Projection-first workflow (deploy ordering)

For a new subdomain, create in this order:

1. **Projection DDL** (shape: types, NOT NULL, within-projection FKs)
2. **Invariant registry entries** (Rust — policy)
3. **Aggregate handlers** (events + `handle`)
4. Deploy code
5. Events flow in

Schema → code → events. Projection DDL is for **shape and deploy ordering**, not policy enforcement.

---

## 9. Read Path

```
Client → API (JWT) → OrgContext → Query Handler → projection table(s) → JSON
```

- Queries hit the **read model** directly — no event replay.
- Tenant-scoped automatically (`org_id`, `org_site` filtered).
- Per-concern projections mean narrow, indexed reads for per-tab UIs.
- "Whole item" queries join N projection tables by `record_id` (the trade-off vs a single wide read model).

---

## 10. Multi-Tenancy

Defense in depth:

- `org_id` + `org_site` carried in `OrgContext` (from JWT).
- Every event-store query includes `org_id` (and `org_site`) in the predicate.
- Streams keyed by `(org_id, org_site, record_type, record_id)`.
- Projections filter by `org_id`/`org_site`.
- Optional Postgres RLS as a database-level backstop (`app.current_org_id`).
- `record_type` and `org_site` are **strings, not FK'd** (agreed: keep combined strings, don't split into columns — query ergonomics are handled by the composite index; typos are caught by dispatcher validation against the DAG's known types).

---

## 11. Snapshots

- Per-stream, keyed by `(org_id, org_site, record_type, record_id, version)`.
- Policy: every N events **per stream** (edit frequency drives snapshot need, not field count).
- Snapshot bytes are smaller than ForgeERP's (per concern), but there are more snapshot rows (one per satellite).
- Rehydration: load latest snapshot (`version <= target`), replay events with `sequence_number > snapshot.version`.
- Snapshot failure → fall back to full replay (correctness never depends on snapshots).

---

## 12. AI Layer (non-authoritative)

- Events on the bus optionally trigger per-tenant anomaly runners (background).
- AI reads the **read model**, writes insights to an insight sink (store + realtime bus → SSE).
- **Failures never affect command execution or event persistence.** Optional, separate layer.

---

## 13. Trade-offs vs ForgeERP

| Dimension                | ForgeERP                                | Chronoa                                                       |
| ------------------------ | --------------------------------------- | ------------------------------------------------------------- |
| Stream key               | `(tenant_id, aggregate_id)`             | `(org_id, org_site, record_type, record_id, sequence_number)` |
| Aggregate granularity    | One fat aggregate per entity            | Root + per-concern satellites                                 |
| Cross-stream atomicity   | Free (one append)                       | **Not atomic** — needs saga for multi-stream ops              |
| Concurrency              | Coarse (all edits to one item conflict) | **Fine** (unrelated concerns don't contend)                   |
| Rehydration cost         | Grows with aggregate age                | **Bounded** per satellite                                     |
| Projections              | One stream → one row                    | **Joins across streams** (denormalized)                       |
| Cross-aggregate coupling | Implicit, unchecked                     | **Explicit DAG, validated at boot**                           |
| Config/rules             | Code (or unspecified)                   | Event-sourced + `domain_rules` projection                     |
| Type mutability          | `aggregate_type` looks mutable          | **Structurally immutable** (copy-forward only)                |
| Ops/engineering effort   | Lower                                   | **Higher** (more workers, cursors, machinery)                 |

### Performance profile

| Metric                                 | Who wins | Notes                                                                  |
| -------------------------------------- | -------- | ---------------------------------------------------------------------- |
| Per-command latency (fresh aggregate)  | ForgeERP | ~2–4× (1 vs ~3 stream loads) — **mitigated by batched `load_streams`** |
| Per-command latency (mature aggregate) | Chronoa  | Bounded replay vs growing aggregate                                    |
| Read latency (per-concern)             | Chronoa  | Narrow projections                                                     |
| Read latency ("whole item")            | ForgeERP | One wide row vs joins                                                  |
| Throughput under contention            | Chronoa  | Fewer `409` retries                                                    |
| Storage                                | ~tie     | Within 10–20%                                                          |
| Ops / engineering                      | ForgeERP | Chronoa is more machinery                                              |

### The one performance decision that matters

**`load_streams(&[StreamKey]) -> HashMap<StreamKey, Vec<StoredEvent>>` must be a single batched query** (`WHERE (org_id, org_site, record_type, record_id) IN (...)`), built at Phase 1 even though Phase 1 passes one key. Retrofitting this is expensive; getting it wrong makes Chronoa feel ~3× slower per write.

---

## 14. Starter Path (build order)

Complexity is opt-in per domain. Build the **extension points** early; build the **machinery** only when a domain needs it.

### Phase 1 — simple domains only

- `chronoa.main` schema as in §3. No `domain_rules`, no satellite tables.
- Rust: `StreamKey`, `Aggregate` trait with `dependencies() -> &[]` and `invariants() -> &[]`, `EventStore::load_streams(&[StreamKey])` (batched), `CommandDispatcher::dispatch` = batched load → rehydrate → `handle` → append → publish.
- One domain end-to-end (root only).
- **This is ForgeERP-shaped code.** You pay nothing for unused machinery.

### Phase 2 — first satellite (when a client asks)

- Add `domain|sub` stream + aggregate + projection.
- Add DAG builder/validator + `LoadPlan` + `apply_external` (mirrors).
- `domain|main` is unchanged; other domains are unchanged.

### Phase 3 — first policy rule

- Add `domain|config_*` stream + `domain_rules` table + cache.
- Add invariant registry entries for the rule.
- Still additive.

### Phase 4 — first cross-stream atomic operation

- Add a saga/process manager for that one operation.
- Other commands unchanged.

### Validation checkpoint

After Phase 2, confirm that adding a satellite to **one** domain required **zero changes** to other domains and to `domain|main`'s events. If it did, the opt-in claim has a hole — find it before production.

### Explicitly deferred

Do **not** build the DAG validator, invariant registry, config layer, or mirror system before the first domain needs them. Build the trait _shapes_ (so additions are additive); not the _implementations_.

---

## 15. Non-Negotiable Decisions

1. **Atomicity = stream boundary.** Draw subdomain boundaries by **co-change + atomicity + contention**, not field count.
2. **`org_id` and `record_id` are caller-supplied**, never DB-defaulted.
3. **`load_streams` is batched** from day one.
4. **Business policy is enforced before append** (invariant registry), never in a projection.
5. **No cross-projection FKs** — denormalize instead.
6. **Retirement is an explicit terminal event** (`ItemRetired { superseded_by }`), not a zero-value.
7. **Mint a new `record_id`** when replacing an aggregate; the pointer event is the link.
8. **`record_type` is immutable by design** — migrations are copy-forward, never renames.
9. **External event ordering** (`apply_external`) is `(occurred_at, record_type, sequence_number)` — document it, don't change it silently.
10. **Mirrors must have consistency tests** — root events added without matching `apply_external` handlers cause silent drift.

---
