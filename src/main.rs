use eco_transport_workload_scheduler::{Resource, Route, Workload, schedule};

fn main() {
    let resources = [Resource {
        id: "bus-42".into(),
        capacity: 1,
    }];
    let routes = [Route {
        id: "depot-to-station".into(),
        origin: "Central depot".into(),
        destination: "Riverside station".into(),
        duration_minutes: 25,
        resource_ids: vec!["bus-42".into()],
    }];
    let workloads = [
        Workload {
            id: "morning-trip".into(),
            route_id: "depot-to-station".into(),
            start_minute: 360,
            priority: 8,
            dependencies: Vec::new(),
        },
        Workload {
            id: "return-trip".into(),
            route_id: "depot-to-station".into(),
            start_minute: 390,
            priority: 5,
            dependencies: vec!["morning-trip".into()],
        },
    ];
    match schedule(&resources, &routes, &workloads) {
        Ok(plan) => {
            for item in plan.scheduled {
                println!(
                    "{}: {}–{} on {}",
                    item.id, item.start_minute, item.end_minute, item.route_id
                );
            }
            for item in plan.deferred {
                println!("{} deferred: {:?}", item.id, item.reason);
            }
        }
        Err(error) => {
            eprintln!("schedule failed: {error:?}");
            std::process::exit(1);
        }
    }
}
