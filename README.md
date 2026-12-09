# ECO Transport Workload Scheduler

A deterministic Rust library and CLI for planning passenger-transport work against routes, vehicles/resources, and job dependencies.

## Features

- Validates route, resource, and workload identifiers and references.
- Enforces resource capacities across half-open trip intervals.
- Processes dependency-ready workloads in priority order, with stable ID tie-breaking.
- Defers work when a dependency cannot be scheduled, is incomplete at departure, or a required resource is full.
- Detects dependency cycles and time overflow before returning a plan.

Times are integer minutes from the start of the service day. Route duration comes from the route record; each route consumes one unit of every listed resource.

## Run

```powershell
cargo run
```

## Validate

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --all-targets
```

## Library example

Create `Resource`, `Route`, and `Workload` values, then call:

```rust
let result = eco_transport_workload_scheduler::schedule(&resources, &routes, &workloads)?;
```

The result contains ordered `scheduled` trips and per-workload deferral reasons. See [`docs/architecture.md`](docs/architecture.md) and the [project page](https://simoouahbighalinoa.github.io/eco-transport-workload-scheduler/).
