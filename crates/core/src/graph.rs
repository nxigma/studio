//! Dependency ordering.

use crate::error::ModelError;
use crate::resource::Resource;

/// Kahn's algorithm; dependencies come before dependents.
pub(crate) fn topo_order(resources: &[Resource]) -> Result<Vec<usize>, ModelError> {
    let mut indeg: Vec<usize> = resources.iter().map(|r| r.references.len()).collect();
    let mut ready: Vec<usize> = (0..resources.len()).filter(|&i| indeg[i] == 0).collect();
    let mut order = Vec::with_capacity(resources.len());
    while let Some(i) = ready.pop() {
        order.push(i);
        for (j, r) in resources.iter().enumerate() {
            let n = r.references.iter().filter(|d| d.index() == i).count();
            if n > 0 {
                indeg[j] -= n;
                if indeg[j] == 0 {
                    ready.push(j);
                }
            }
        }
    }
    if order.len() != resources.len() {
        let stuck = (0..resources.len())
            .filter(|i| !order.contains(i))
            .map(|i| resources[i].name.clone())
            .collect();
        return Err(ModelError::Cycle(stuck));
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::{DEFAULT_READY_TIMEOUT, ResourceId, ResourceKind};

    fn res(index: usize, name: &str, deps: &[usize]) -> Resource {
        Resource {
            id: ResourceId::new(index),
            name: name.into(),
            kind: ResourceKind::Project { path: name.into() },
            port: None,
            env: vec![],
            working_dir: None,
            volumes: vec![],
            args: vec![],
            references: deps.iter().map(|&d| ResourceId::new(d)).collect(),
            ready: None,
            ready_timeout: DEFAULT_READY_TIMEOUT,
            watch: false,
            openapi_path: None,
            connection_string: None,
            commands: Vec::new(),
        }
    }

    #[test]
    fn orders_dependencies_first() {
        // web -> api -> db, listed in the "wrong" order to prove it isn't insertion order.
        let rs = [res(0, "web", &[1]), res(1, "api", &[2]), res(2, "db", &[])];
        let names: Vec<_> = topo_order(&rs).unwrap().iter().map(|&i| rs[i].name.as_str()).collect();
        assert_eq!(names, ["db", "api", "web"]);
    }

    #[test]
    fn detects_cycle() {
        let rs = [res(0, "a", &[1]), res(1, "c", &[0]), res(2, "ok", &[])];
        assert_eq!(topo_order(&rs), Err(ModelError::Cycle(vec!["a".into(), "c".into()])));
    }
}
