use std::{fs, path::Path};

pub async fn cummon_version() -> Result<(), Box<dyn std::error::Error>> {
    let obscat_version = "v0.4.5".to_string();
    let obscatd_version = "v0.4.5".to_string();

    let status = "Stable release".to_string();
    println!(
        "Obscat version: {}\ndaemon version: {}\nstatus: {}",
        obscat_version, obscatd_version, status
    );
    Ok(())
}

pub async fn init_deployment(deploy_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let deploy_path = Path::new(deploy_name);
    if deploy_path.exists() {
        return Err(format!("Deployment folder {} is already exists", deploy_name).into());
    }

    let clean_name = deploy_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(deploy_name);

    let service_dir = deploy_path.join("service").join("web");
    fs::create_dir_all(&service_dir)?;

    let manifest_content = format!(
        r#"[package]
        name = "{}"
        version = "0.1.0"

        [service.web]
        image = "arm64v8/busybox:latest"
        destination = "/www"
        command = ["/bin/httpd", "-f", "-p", "80", "-h", "/www"]
        workdir = "/www"
        ports = "8080:80"

        [service.web.env]
        APP_ENV = "production"

        [service.web.resources]
        mem = "512M"
        cpu = 1.0
        pids = 200
"#,
        clean_name
    );

    fs::write(deploy_path.join("obscat.toml"), manifest_content)?;

    let sample_html = format!(
        "<h1>Hello from {}!</h1>\n<p>Running inside obscat container.</p>\n",
        clean_name
    );
    fs::write(service_dir.join("index.html"), sample_html)?;

    println!("Deployment folder has been sucess to create.");
    println!("go to inside Deployment folder, and edit manifest.toml config");
    println!(
        "or.. add new folder application on {}/service to create new application container instance.",
        clean_name
    );
    println!(
        "NOTE: nothing to build, {} is only your deployment space folder to manage your application container. read docs in github",
        clean_name
    );

    Ok(())
}

pub async fn init_manifest() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_path = Path::new("obscat.toml");
    if manifest_path.exists() {
        return Err("Manifest file is already exists.".into());
    }
    let manifest_content = r#"[package]
    name = "web-api"
    version = "0.1.0"

    [container]
    image = "alpine:latest"
    source = "."
    destination = "/app"
    command = ["/bin/sh", "-c", "httpd -f -p 80 -h /app"]
    workdir = "/app"
    ports = "8080:80"
    network_mode = "bridge"
    ip_address = "172.19.0.25"

    [container.env]
    APP_ENV = "production"
    PORT = "80"

    [container.resources]
    mem = "256M"
    cpu = 0.5
    pids = 128
"#;

    fs::write(manifest_path, manifest_content)?;
    println!("Manifest template has been created.");
    Ok(())
}
