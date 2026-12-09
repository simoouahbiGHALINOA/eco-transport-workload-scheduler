use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub id: String,
    pub capacity: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: String,
    pub origin: String,
    pub destination: String,
    pub duration_minutes: u32,
    pub resource_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workload {
    pub id: String,
    pub route_id: String,
    pub start_minute: u32,
    pub priority: u32,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledWorkload {
    pub id: String,
    pub route_id: String,
    pub start_minute: u32,
    pub end_minute: u32,
    pub priority: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredWorkload {
    pub id: String,
    pub reason: DeferredReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeferredReason {
    DependencyNotScheduled,
    DependencyNotComplete,
    ResourceCapacity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub scheduled: Vec<ScheduledWorkload>,
    pub deferred: Vec<DeferredWorkload>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleError {
    EmptyId,
    EmptyRouteEndpoint,
    DuplicateId,
    InvalidCapacity,
    InvalidDuration,
    RouteWithoutResources,
    UnknownRoute,
    UnknownResource,
    UnknownDependency,
    SelfDependency,
    DuplicateDependency,
    DependencyCycle,
    TimeOverflow,
}

pub fn schedule(
    resources: &[Resource],
    routes: &[Route],
    workloads: &[Workload],
) -> Result<Schedule, ScheduleError> {
    let mut resource_map = BTreeMap::new();
    for resource in resources {
        validate_id(&resource.id)?;
        if resource.capacity == 0 {
            return Err(ScheduleError::InvalidCapacity);
        }
        if resource_map
            .insert(resource.id.as_str(), resource)
            .is_some()
        {
            return Err(ScheduleError::DuplicateId);
        }
    }

    let mut route_map = BTreeMap::new();
    for route in routes {
        validate_id(&route.id)?;
        if route.origin.trim().is_empty() || route.destination.trim().is_empty() {
            return Err(ScheduleError::EmptyRouteEndpoint);
        }
        if route.duration_minutes == 0 {
            return Err(ScheduleError::InvalidDuration);
        }
        if route.resource_ids.is_empty() {
            return Err(ScheduleError::RouteWithoutResources);
        }
        let mut route_resources = BTreeSet::new();
        for resource_id in &route.resource_ids {
            if !resource_map.contains_key(resource_id.as_str()) {
                return Err(ScheduleError::UnknownResource);
            }
            if !route_resources.insert(resource_id.as_str()) {
                return Err(ScheduleError::DuplicateId);
            }
        }
        if route_map.insert(route.id.as_str(), route).is_some() {
            return Err(ScheduleError::DuplicateId);
        }
    }

    let mut workload_map = BTreeMap::new();
    for workload in workloads {
        validate_id(&workload.id)?;
        if !route_map.contains_key(workload.route_id.as_str()) {
            return Err(ScheduleError::UnknownRoute);
        }
        let route = route_map[workload.route_id.as_str()];
        workload
            .start_minute
            .checked_add(route.duration_minutes)
            .ok_or(ScheduleError::TimeOverflow)?;
        let mut dependencies = BTreeSet::new();
        for dependency in &workload.dependencies {
            if dependency == &workload.id {
                return Err(ScheduleError::SelfDependency);
            }
            if !dependencies.insert(dependency.as_str()) {
                return Err(ScheduleError::DuplicateDependency);
            }
        }
        if workload_map
            .insert(workload.id.as_str(), workload)
            .is_some()
        {
            return Err(ScheduleError::DuplicateId);
        }
    }
    for workload in workloads {
        for dependency in &workload.dependencies {
            if !workload_map.contains_key(dependency.as_str()) {
                return Err(ScheduleError::UnknownDependency);
            }
        }
    }
    ensure_acyclic(workloads, &workload_map)?;

    let mut pending = workloads.iter().collect::<Vec<_>>();
    let mut resolved = BTreeMap::<&str, Option<ScheduledWorkload>>::new();
    let mut scheduled = Vec::<ScheduledWorkload>::new();
    let mut deferred = Vec::<DeferredWorkload>::new();

    while !pending.is_empty() {
        let ready_index = pending
            .iter()
            .enumerate()
            .filter(|(_, workload)| {
                workload
                    .dependencies
                    .iter()
                    .all(|dependency| resolved.contains_key(dependency.as_str()))
            })
            .max_by(|(_, left), (_, right)| {
                left.priority
                    .cmp(&right.priority)
                    .then_with(|| right.id.cmp(&left.id))
            })
            .map(|(index, _)| index)
            .ok_or(ScheduleError::DependencyCycle)?;
        let workload = pending.remove(ready_index);
        let failed_dependency = workload
            .dependencies
            .iter()
            .any(|dependency| resolved[dependency.as_str()].is_none());
        if failed_dependency {
            deferred.push(DeferredWorkload {
                id: workload.id.clone(),
                reason: DeferredReason::DependencyNotScheduled,
            });
            resolved.insert(workload.id.as_str(), None);
            continue;
        }

        let route = route_map[workload.route_id.as_str()];
        let end_minute = workload
            .start_minute
            .checked_add(route.duration_minutes)
            .ok_or(ScheduleError::TimeOverflow)?;
        let dependency_not_complete = workload.dependencies.iter().any(|dependency| {
            resolved[dependency.as_str()]
                .as_ref()
                .is_some_and(|dependency| dependency.end_minute > workload.start_minute)
        });
        if dependency_not_complete {
            deferred.push(DeferredWorkload {
                id: workload.id.clone(),
                reason: DeferredReason::DependencyNotComplete,
            });
            resolved.insert(workload.id.as_str(), None);
            continue;
        }

        let exceeds_capacity = route.resource_ids.iter().any(|resource_id| {
            let capacity = resource_map[resource_id.as_str()].capacity;
            !has_capacity(
                &scheduled,
                &route_map,
                resource_id,
                workload.start_minute,
                end_minute,
                capacity,
            )
        });
        if exceeds_capacity {
            deferred.push(DeferredWorkload {
                id: workload.id.clone(),
                reason: DeferredReason::ResourceCapacity,
            });
            resolved.insert(workload.id.as_str(), None);
            continue;
        }

        let item = ScheduledWorkload {
            id: workload.id.clone(),
            route_id: workload.route_id.clone(),
            start_minute: workload.start_minute,
            end_minute,
            priority: workload.priority,
        };
        resolved.insert(workload.id.as_str(), Some(item.clone()));
        scheduled.push(item);
    }

    scheduled.sort_by(|left, right| {
        left.start_minute
            .cmp(&right.start_minute)
            .then_with(|| left.id.cmp(&right.id))
    });
    deferred.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(Schedule {
        scheduled,
        deferred,
    })
}

fn validate_id(id: &str) -> Result<(), ScheduleError> {
    if id.trim().is_empty() {
        Err(ScheduleError::EmptyId)
    } else {
        Ok(())
    }
}

fn ensure_acyclic(
    workloads: &[Workload],
    workload_map: &BTreeMap<&str, &Workload>,
) -> Result<(), ScheduleError> {
    fn visit<'a>(
        id: &'a str,
        workload_map: &BTreeMap<&'a str, &'a Workload>,
        visiting: &mut BTreeSet<&'a str>,
        visited: &mut BTreeSet<&'a str>,
    ) -> bool {
        if visited.contains(id) {
            return true;
        }
        if !visiting.insert(id) {
            return false;
        }
        for dependency in &workload_map[id].dependencies {
            if !visit(dependency, workload_map, visiting, visited) {
                return false;
            }
        }
        visiting.remove(id);
        visited.insert(id);
        true
    }

    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for workload in workloads {
        if !visit(&workload.id, workload_map, &mut visiting, &mut visited) {
            return Err(ScheduleError::DependencyCycle);
        }
    }
    Ok(())
}

fn has_capacity(
    scheduled: &[ScheduledWorkload],
    routes: &BTreeMap<&str, &Route>,
    resource_id: &str,
    start_minute: u32,
    end_minute: u32,
    capacity: usize,
) -> bool {
    let mut events = vec![(start_minute, 1_i8), (end_minute, -1_i8)];
    for item in scheduled {
        let uses_resource = routes[item.route_id.as_str()]
            .resource_ids
            .iter()
            .any(|used| used == resource_id);
        if uses_resource && item.start_minute < end_minute && start_minute < item.end_minute {
            events.push((item.start_minute, 1));
            events.push((item.end_minute, -1));
        }
    }
    events.sort_by_key(|(minute, delta)| (*minute, *delta));
    let mut active = 0_i32;
    for (_, delta) in events {
        active += i32::from(delta);
        if active > capacity as i32 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{DeferredReason, Resource, Route, ScheduleError, Workload, schedule};

    fn resources(capacity: usize) -> Vec<Resource> {
        vec![Resource {
            id: "bus-1".into(),
            capacity,
        }]
    }

    fn routes() -> Vec<Route> {
        vec![Route {
            id: "north".into(),
            origin: "Depot".into(),
            destination: "Station".into(),
            duration_minutes: 20,
            resource_ids: vec!["bus-1".into()],
        }]
    }

    fn workload(id: &str, start_minute: u32, priority: u32) -> Workload {
        Workload {
            id: id.into(),
            route_id: "north".into(),
            start_minute,
            priority,
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn prioritizes_conflicting_work_and_orders_the_returned_plan_by_start_time() {
        let result = schedule(
            &resources(1),
            &routes(),
            &[
                workload("later", 30, 2),
                workload("first", 0, 1),
                workload("conflict", 10, 9),
            ],
        )
        .expect("valid schedule");
        assert_eq!(
            result
                .scheduled
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec!["conflict", "later"]
        );
        assert_eq!(result.deferred[0].reason, DeferredReason::ResourceCapacity);
        assert_eq!(result.deferred[0].id, "first");
    }

    #[test]
    fn allows_overlapping_workloads_up_to_resource_capacity() {
        let result = schedule(
            &resources(2),
            &routes(),
            &[workload("one", 0, 1), workload("two", 10, 2)],
        )
        .expect("valid schedule");
        assert_eq!(result.scheduled.len(), 2);
        assert!(result.deferred.is_empty());
    }

    #[test]
    fn dependencies_must_be_scheduled_and_complete_first() {
        let mut follow_up = workload("follow-up", 15, 10);
        follow_up.dependencies.push("first".into());
        let result = schedule(
            &resources(2),
            &routes(),
            &[follow_up, workload("first", 0, 1)],
        )
        .expect("valid schedule");
        assert_eq!(result.scheduled.len(), 1);
        assert_eq!(result.deferred[0].id, "follow-up");
        assert_eq!(
            result.deferred[0].reason,
            DeferredReason::DependencyNotComplete
        );
    }

    #[test]
    fn rejects_dependency_cycles() {
        let mut first = workload("first", 0, 1);
        let mut second = workload("second", 20, 1);
        first.dependencies.push("second".into());
        second.dependencies.push("first".into());
        assert_eq!(
            schedule(&resources(2), &routes(), &[first, second]),
            Err(ScheduleError::DependencyCycle)
        );
    }

    #[test]
    fn rejects_routes_with_unknown_resources() {
        let mut route = routes().remove(0);
        route.resource_ids = vec!["missing".into()];
        assert_eq!(
            schedule(&resources(1), &[route], &[]),
            Err(ScheduleError::UnknownResource)
        );
    }
}
