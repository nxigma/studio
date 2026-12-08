//! Turns a `Resource` into the OS command that runs it, including the
//! environment Studio injects (port, discovery URLs, user env).

use nxigma_studio_core::{Resource, ResourceKind, StudioModel};
use tokio::process::Command;

/// Name of the container started for a resource.
pub(crate) fn container_name(resource: &Resource) -> String {
    format!("studio-{}", resource.name)
}

/// Human-readable preview of the command that launches `r`.
pub(crate) fn preview(r: &Resource) -> String {
    match &r.kind {
        ResourceKind::Project { path } => {
            let mut s = format!("cargo run --manifest-path {path}/Cargo.toml");
            if !r.args.is_empty() {
                s.push_str(" -- ");
                s.push_str(&r.args.join(" "));
            }
            s
        }
        ResourceKind::Executable { command, args } => {
            let all: Vec<&str> = args.iter().chain(&r.args).map(String::as_str).collect();
            let base = if all.is_empty() {
                command.clone()
            } else {
                format!("{command} {}", all.join(" "))
            };
            match &r.working_dir {
                Some(dir) => format!("{base} (in {dir})"),
                None => base,
            }
        }
        ResourceKind::Container { image } => {
            let mut parts = vec!["docker run --rm --name".to_owned(), container_name(r)];
            if let Some(p) = r.port {
                parts.push(format!("-p {p}:{p}"));
            }
            for (host, cont) in &r.volumes {
                parts.push(format!("-v {host}:{cont}"));
            }
            parts.push(image.clone());
            parts.extend(r.args.iter().cloned());
            parts.join(" ")
        }
    }
}

pub(crate) fn build(model: &StudioModel, r: &Resource, otlp_endpoint: Option<&str>) -> Command {
    let env = environment(model, r, otlp_endpoint);
    let mut cmd;
    match &r.kind {
        ResourceKind::Project { path } => {
            cmd = Command::new("cargo");
            cmd.args(["run", "--manifest-path"]).arg(format!("{path}/Cargo.toml"));
            if !r.args.is_empty() {
                cmd.arg("--").args(&r.args);
            }
        }
        ResourceKind::Executable { command, args } => {
            cmd = Command::new(command);
            cmd.args(args).args(&r.args);
        }
        ResourceKind::Container { image } => {
            cmd = Command::new("docker");
            cmd.args(["run", "--rm", "--name", &container_name(r)]);
            if let Some(p) = r.port {
                cmd.args(["-p", &format!("{p}:{p}")]);
            }
            for (host, cont) in &r.volumes {
                cmd.args(["-v", &format!("{host}:{cont}")]);
            }
            for (k, v) in &env {
                cmd.args(["-e", &format!("{k}={v}")]);
            }
            cmd.arg(image).args(&r.args);
            return cmd; // env is passed to the container, not the docker client
        }
    }
    if let Some(dir) = &r.working_dir {
        cmd.current_dir(dir);
    }
    cmd.envs(env);
    cmd
}

pub(crate) fn environment(model: &StudioModel, r: &Resource, otlp_endpoint: Option<&str>) -> Vec<(String, String)> {
    let mut env = vec![("STUDIO_RESOURCE_NAME".to_owned(), r.name.clone())];
    if let Some(p) = r.port {
        env.push(("PORT".into(), p.to_string()));
    }
    if let Some(endpoint) = otlp_endpoint {
        env.push(("OTEL_EXPORTER_OTLP_ENDPOINT".into(), endpoint.to_owned()));
        env.push(("OTEL_EXPORTER_OTLP_PROTOCOL".into(), "http/json".into()));
        env.push(("OTEL_SERVICE_NAME".into(), r.name.clone()));
    }
    // Aspire-style discovery: services__<name>__url and ConnectionStrings__<name>.
    for d in &r.references {
        let dep = &model.resources()[d.index()];
        if let Some(p) = dep.port {
            env.push((format!("services__{}__url", dep.name), format!("http://localhost:{p}")));
        }
        if let Some(cs) = &dep.connection_string {
            env.push((format!("ConnectionStrings__{}", dep.name), cs.clone()));
        }
    }
    env.extend(r.env.iter().cloned());
    env
}
