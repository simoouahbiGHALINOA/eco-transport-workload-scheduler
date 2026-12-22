# Architecture

The crate is a pure, deterministic planning core. It accepts a resource inventory, route catalog, and workload batch, validates cross-references, then returns scheduled and deferred work without mutating its inputs.

## Domain model

- **Resource** defines a named vehicle/resource pool and its concurrent capacity.
- **Route** identifies origin, destination, duration, and all resources consumed for the whole trip.
- **Workload** requests a route at a fixed service-day minute, with a priority and prerequisite workload IDs.
- **Schedule** separates ordered `ScheduledWorkload` entries from deferred entries with typed reasons.

## Planning flow

1. Validate unique non-empty IDs, positive capacity/duration, route resource references, workload route references, dependency references, and interval overflow.
2. Detect dependency cycles before scheduling.
3. Repeatedly choose a dependency-ready workload with the highest priority; ties use lexical ID order.
4. Require every dependency to have completed by the workload's requested start.
5. Sweep half-open intervals `[start, end)` for each resource and enforce its capacity.
6. Return trips ordered by start minute and ID, plus stable deferral records.

The input time unit is minutes from the service-day origin. The scheduler does not move fixed departure times; capacity conflicts are deferred rather than silently shifted. Resource capacity greater than one permits concurrent trips, including trips that touch only at an endpoint.

## Error and deferral boundaries

Malformed input is returned as `ScheduleError` (for example unknown routes/resources, duplicate IDs, or dependency cycles). Valid workloads that cannot be placed are retained as `DeferredWorkload` with `ResourceCapacity`, `DependencyNotScheduled`, or `DependencyNotComplete`.

## Validation

Run formatting, strict Clippy, tests, and a build with:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --all-targets
```
