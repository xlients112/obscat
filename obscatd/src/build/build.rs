use std::{error::Error, path::Path};

use sha2::{Digest, Sha256};
use tokio::fs;

use crate::{
    build::{
        models::{self, ImageEntry},
        utils::{auto_unpack, compres},
    },
    container::manifest::Manifest as ContainerManifest,
    deployment::manifest::Manifest as DeployManifest,
    log_error, log_info, log_success,
    runtime::internal::runtime_kill,
    supervisor::manifest::is_deployment_lock,
    utils::{BUNDLE_PATH, IMAGES_PATH, YOUKI_ROOT},
};

pub async fn image_build(
    container_id: &str,
    image_name: String,
    image_tag: String,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    // checking the container
    let state_path = format!("{}/{}", YOUKI_ROOT, container_id);
    let is_created = Path::new(&state_path).exists();

    if is_created {
        if is_deployment_lock(container_id)? {
            if let Err(e) = deployment_build(container_id, image_name, image_tag).await {
                log_error!("Failed to build image, unknown error: {}", e);
            }
        } else {
            if let Err(e) = container_build(container_id, image_name, image_tag).await {
                log_error!("Failed to build image, unknown error: {}", e);
            }
        }
    } else {
        log_error!("Container is not created, please restarted your container first.");
    }

    Ok(())
}

// build images
async fn deployment_build(
    container_id: &str,
    image_name: String,
    image_tag: String,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    log_info!("Building your container image from deployment...");

    // load lockfile manifest
    let manifest = DeployManifest::load_deploy_lock(container_id)?;
    let (_, svc) = manifest
        .frozen_manifest
        .service
        .iter()
        .find(|(svc_name, _)| container_id.contains(svc_name.as_str()))
        .ok_or_else(|| {
            log_error!(
                "Service container '{}' not found in lockfile deployment",
                container_id
            )
        })?;

    // kill container
    let signal = format!("SIGKILL").to_string();
    log_info!("Killing container {} signal: {}", container_id, signal);

    if let Err(e) = runtime_kill(container_id, &signal).await {
        log_error!("Failed to kill container. Error: {}", e);
    } else {
        log_info!("Container {} killed, Signal: {}", container_id, signal)
    }

    // double check container state
    // todo or skipped
    let rootfs_path = format!("{}/{}/rootfs", BUNDLE_PATH, container_id);
    // let upper_path = format!("{}/{}/upper", BUNDLE_PATH, container_id);

    let target_path = fs::canonicalize(&rootfs_path)
        .await
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or(rootfs_path.clone());

    if let Ok(mounts) = fs::read_to_string("/proc/mounts").await {
        let is_mounted = mounts.lines().any(|line| {
            line.split_whitespace().any(|fields| {
                fields == target_path
                    || fields
                        .split(&[',', ':', '='][..])
                        .any(|token| token == target_path)
            })
        });

        // check mounting container
        if !is_mounted {
            return Err(log_error!(
                    "Failed to build image, the container {} is not mounted now, Please restart your container first.",
                    container_id
                )
                .into());
        }
    };

    // kompres rootfs image
    log_info!("Compressed layerV1...: {}", svc.image);
    let base_folder_name = svc.image.replace(['/', ':'], "_");
    let image_path = format!("{}/{}/rootfs", IMAGES_PATH, base_folder_name);
    let temp_tar_image = format!("{}/blobs/.layerv1_{}.tar.gz", IMAGES_PATH, container_id);

    let (layerv1_digest, layerv1_diff_id, layerv1_size) =
        compres(&image_path, &temp_tar_image).await?;
    log_success!("Compressed layerV1 sucess!");
    log_info!("Digest : {}", layerv1_digest);
    log_info!("Size : {}", layerv1_size);

    log_info!("Saving layerV1 blobs...");
    let cleanv1_hash = layerv1_digest.replace("sha256:", "");
    let finalv1_blobs_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv1_hash);
    fs::rename(&temp_tar_image, finalv1_blobs_path).await?;
    log_success!("Saving layerv1 blobs sucess!");

    // kompres upper
    log_info!("Compressed layerV2 user applications...");
    let upper_path = format!("{}/{}/upper", BUNDLE_PATH, container_id);
    let temp_tar_upper = format!("{}/blobs/.layerv2_{}.tar.gz", IMAGES_PATH, container_id);

    let (layerv2_digest, layerv2_diff_id, layerv2_size) =
        compres(&upper_path, &temp_tar_upper).await?;
    log_success!("Compressed layerV2 sucess!");
    log_info!("Digest : {}", layerv2_digest);
    log_info!("Size : {}", layerv2_size);

    log_info!("Saving layerV2 blobs...");
    let cleanv2_hash = layerv2_digest.replace("sha256:", "");
    let finalv2_blobs_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv2_hash);
    fs::rename(&temp_tar_upper, finalv2_blobs_path).await?;
    log_success!("Saving layerv2 sucess!");

    // config.json
    let container_workdir = svc.workdir.clone().unwrap_or_else(|| "/".to_string());
    let container_env: Vec<String> = svc
        .env
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();
    let now_str = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(_n) => format!("1970-01-01T00:00:00Z"), // atau format sederhana lainnya
        Err(_) => "1970-01-01T00:00:00Z".to_string(),
    };

    log_info!("Creating image config.json...");
    let config = models::OciConfig {
        created: now_str.clone(),
        architecture: "amd64".to_string(),
        os: "Linux".to_string(),
        config: models::ContainerConfig {
            env: container_env,
            cmd: svc.command.clone(),
            working_dir: container_workdir,
        },
        rootfs: models::RootFs {
            r#type: "layers".to_string(),
            diff_ids: vec![layerv1_diff_id, layerv2_diff_id],
        },
        history: vec![
            models::HistoryEntry {
                created: now_str.clone(),
                created_by: format!("obscat build base {}", svc.image),
                empty_layer: Some(false),
            },
            models::HistoryEntry {
                created: now_str.clone(),
                created_by: format!("obscat upper layer {}", container_id),
                empty_layer: Some(false),
            },
        ],
    };

    let config_json_bytes = serde_json::to_vec(&config)?;
    let config_hash_array = Sha256::digest(&config_json_bytes);
    let config_hash_hex: String = config_hash_array
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();
    let config_digest = format! {"sha256:{}",  config_hash_hex};
    let config_size = config_json_bytes.len() as u64;

    let clean_config_hash = config_digest.replace("sha256:", "");
    let config_blob_path = format!("{}/blobs/{}", IMAGES_PATH, clean_config_hash);
    fs::write(config_blob_path, config_json_bytes).await?;
    log_success!("config blobs created!");

    // manifest.json
    log_info!("creating manifest.json...");
    let v1_tar_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv1_hash);
    let v1_metadata = fs::metadata(&v1_tar_path).await?;
    let v1_size = v1_metadata.len();

    let v2_tar_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv2_hash);
    let v2_metadata = fs::metadata(&v2_tar_path).await?;
    let v2_size = v2_metadata.len();

    let manifest_oci = models::OciManifest {
        schema_version: 2,
        media_type: "application/vnd.oci.image.manifest.v1+json".to_string(),
        config: models::Descriptor {
            media_type: "application/vnd.oci.image.config.v1+json".to_string(),
            size: config_size,
            digest: config_digest.clone(),
        },
        layers: vec![
            models::Descriptor {
                media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
                size: v1_size,
                digest: layerv1_digest.clone(),
            },
            models::Descriptor {
                media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
                size: v2_size,
                digest: layerv2_digest.clone(),
            },
        ],
    };

    let manifest_json_bytes = serde_json::to_vec(&manifest_oci)?;
    let manifest_hash_array = Sha256::digest(&manifest_json_bytes);
    let manifest_hash_hex: String = manifest_hash_array
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();
    let manifest_digest = format!("sha256:{}", manifest_hash_hex);
    let clean_manifest_hash = manifest_digest.replace("sha256:", "");

    let manifest_blob_path = format!("{}/blobs/{}", IMAGES_PATH, clean_manifest_hash);
    fs::write(&manifest_blob_path, &manifest_json_bytes).await?;
    log_success!("Saving manifest.json blobs success!");

    // unpack to usable image
    log_info!("Unpacking image to useable..");
    let layer_digests = vec![layerv1_digest.clone(), layerv2_digest.clone()];

    auto_unpack(image_name.clone(), image_tag.clone(), &layer_digests).await?;
    log_success!("Unpacking sucess, image can be used now!.");
    // TODO:
    // Daftarkan semua blobs tadi ke dalam index.json di host
    // root@localhost:/var/lib/obscatd/images# ls
    // arm64v8_busybox_latest	arm64v8_node_24  arm64v8_node_24-alpine  blobs	index.json

    // struktur contoh index.json
    //     root@localhost:/var/lib/obscatd/images# cat index.json
    // [
    //   {
    //     "name": "arm64v8/busybox",
    //     "tag": "latest",
    //     "size": 1915390,
    //     "layers": [
    //       "sha256:55d2dadd4bbc7132e31b89f47d8f7cc517cac013563328b707c933d42c4a2c07"
    //     ]
    //   },
    //   {
    //     "name": "arm64v8/node",
    //     "tag": "24-alpine",
    //     "size": 62304621,
    //     "layers": [
    //       "sha256:b90627b8f4292fd3cb63f0f27f0b11c37f04ba88ef3b78d4948ea0ace18c85e9",
    //       "sha256:5990dbc8d622cb596f58f9515f179915723cd1126e3b5264bfc403a1430e880d",
    //       "sha256:3722e830560e975eadfac7540e68a2e9cf887dd49b0683e7a2738e88a3887ab4",
    //       "sha256:99412228dfd5923a0c1f3e338b4e46e42052692e1cd302db569cf260061897bb"
    //     ]
    //   }
    // ]

    // daftarkan image hasil build agar bisa terdaftar di image list
    // tambahkan helper agar auto estrak atau opsional
    // fungsi save untuk kompres seluruh blobs image hasil build menjadi file tar
    // sesuaikan container_build dengan deployment_build (copy saja agar sama)

    log_info!("Register image to index.json...");

    let total_image_size = v1_size + v2_size + config_size + (manifest_json_bytes.len() as u64);
    let new_entry = ImageEntry {
        name: image_name.clone(),
        tag: image_tag.clone(),
        size: total_image_size,
        layers: vec![
            manifest_oci.layers[0].digest.clone(),
            manifest_oci.layers[1].digest.clone(),
        ],
        manifest: Some(manifest_digest.clone()),
    };

    let index_path = format!("{}/index.json", IMAGES_PATH);
    let mut index_list: Vec<ImageEntry> = match fs::read_to_string(&index_path).await {
        Ok(content) if !content.trim().is_empty() => serde_json::from_str(&content)?,
        _ => Vec::new(),
    };

    index_list.retain(|item| !(item.name == image_name.clone() && item.tag == image_tag.clone()));
    index_list.push(new_entry);

    let update_index = serde_json::to_string_pretty(&index_list)?;
    let temp_index_path = format!("{}/index.json.tmp", IMAGES_PATH);
    fs::write(&temp_index_path, &update_index).await?;
    fs::rename(&temp_index_path, &index_path).await?;

    log_success!("Building image {}:{} sucess!", image_name, image_tag);
    println!(
        "Image Information:\nName: {}\nTag: {}\nTotal Size (Byte): {}",
        image_name, image_tag, total_image_size
    );
    Ok(())
}

// container build
async fn container_build(
    container_id: &str,
    image_name: String,
    image_tag: String,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    let manifest = ContainerManifest::load_container_lock(container_id)
        .map_err(|e| format!("Failed to load container lock: {}", e))?;
    let svc = &manifest.frozen_manifest.container;

    // kill container
    let signal = format!("SIGKILL").to_string();
    log_info!("Killing container {} signal: {}", container_id, signal);

    if let Err(e) = runtime_kill(container_id, &signal).await {
        log_error!("Failed to kill container. Error: {}", e);
    } else {
        log_info!("Container {} killed, Signal: {}", container_id, signal)
    }

    // double check container state
    // todo or skipped
    let rootfs_path = format!("{}/{}/rootfs", BUNDLE_PATH, container_id);
    // let upper_path = format!("{}/{}/upper", BUNDLE_PATH, container_id);

    let target_path = fs::canonicalize(&rootfs_path)
        .await
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or(rootfs_path.clone());

    if let Ok(mounts) = fs::read_to_string("/proc/mounts").await {
        let is_mounted = mounts.lines().any(|line| {
            line.split_whitespace().any(|fields| {
                fields == target_path
                    || fields
                        .split(&[',', ':', '='][..])
                        .any(|token| token == target_path)
            })
        });

        // check mounting container
        if !is_mounted {
            return Err(log_error!(
                    "Failed to build image, the container {} is not mounted now, Please restart your container first.",
                    container_id
                )
                .into());
        }
    };

    // kompres rootfs image
    log_info!("Compressed layerV1...: {}", svc.image);
    let base_folder_name = svc.image.replace(['/', ':'], "_");
    let image_path = format!("{}/{}/rootfs", IMAGES_PATH, base_folder_name);
    let temp_tar_image = format!("{}/blobs/.layerv1_{}.tar.gz", IMAGES_PATH, container_id);

    let (layerv1_digest, layerv1_diff_id, layerv1_size) =
        compres(&image_path, &temp_tar_image).await?;
    log_success!("Compressed layerV1 sucess!");
    log_info!("Digest : {}", layerv1_digest);
    log_info!("Size : {}", layerv1_size);

    log_info!("Saving layerV1 blobs...");
    let cleanv1_hash = layerv1_digest.replace("sha256:", "");
    let finalv1_blobs_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv1_hash);
    fs::rename(&temp_tar_image, finalv1_blobs_path).await?;
    log_success!("Saving layerv1 blobs sucess!");

    // kompres upper
    log_info!("Compressed layerV2 user applications...");
    let upper_path = format!("{}/{}/upper", BUNDLE_PATH, container_id);
    let temp_tar_upper = format!("{}/blobs/.layerv2_{}.tar.gz", IMAGES_PATH, container_id);

    let (layerv2_digest, layerv2_diff_id, layerv2_size) =
        compres(&upper_path, &temp_tar_upper).await?;
    log_success!("Compressed layerV2 sucess!");
    log_info!("Digest : {}", layerv2_digest);
    log_info!("Size : {}", layerv2_size);

    log_info!("Saving layerV2 blobs...");
    let cleanv2_hash = layerv2_digest.replace("sha256:", "");
    let finalv2_blobs_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv2_hash);
    fs::rename(&temp_tar_upper, finalv2_blobs_path).await?;
    log_success!("Saving layerv2 sucess!");

    // config.json
    let container_workdir = svc.workdir.clone().unwrap_or_else(|| "/".to_string());
    let container_env: Vec<String> = svc
        .env
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();
    let now_str = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(_n) => format!("1970-01-01T00:00:00Z"), // atau format sederhana lainnya
        Err(_) => "1970-01-01T00:00:00Z".to_string(),
    };

    log_info!("Creating image config.json...");
    let config = models::OciConfig {
        created: now_str.clone(),
        architecture: "amd64".to_string(),
        os: "Linux".to_string(),
        config: models::ContainerConfig {
            env: container_env,
            cmd: svc.command.clone(),
            working_dir: container_workdir,
        },
        rootfs: models::RootFs {
            r#type: "layers".to_string(),
            diff_ids: vec![layerv1_diff_id, layerv2_diff_id],
        },
        history: vec![
            models::HistoryEntry {
                created: now_str.clone(),
                created_by: format!("obscat build base {}", svc.image),
                empty_layer: Some(false),
            },
            models::HistoryEntry {
                created: now_str.clone(),
                created_by: format!("obscat upper layer {}", container_id),
                empty_layer: Some(false),
            },
        ],
    };

    let config_json_bytes = serde_json::to_vec(&config)?;
    let config_hash_array = Sha256::digest(&config_json_bytes);
    let config_hash_hex: String = config_hash_array
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();
    let config_digest = format! {"sha256:{}",  config_hash_hex};
    let config_size = config_json_bytes.len() as u64;

    let clean_config_hash = config_digest.replace("sha256:", "");
    let config_blob_path = format!("{}/blobs/{}", IMAGES_PATH, clean_config_hash);
    fs::write(config_blob_path, config_json_bytes).await?;
    log_success!("config blobs created!");

    // manifest.json
    log_info!("creating manifest.json...");
    let v1_tar_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv1_hash);
    let v1_metadata = fs::metadata(&v1_tar_path).await?;
    let v1_size = v1_metadata.len();

    let v2_tar_path = format!("{}/blobs/{}", IMAGES_PATH, cleanv2_hash);
    let v2_metadata = fs::metadata(&v2_tar_path).await?;
    let v2_size = v2_metadata.len();

    let manifest_oci = models::OciManifest {
        schema_version: 2,
        media_type: "application/vnd.oci.image.manifest.v1+json".to_string(),
        config: models::Descriptor {
            media_type: "application/vnd.oci.image.config.v1+json".to_string(),
            size: config_size,
            digest: config_digest.clone(),
        },
        layers: vec![
            models::Descriptor {
                media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
                size: v1_size,
                digest: layerv1_digest.clone(),
            },
            models::Descriptor {
                media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
                size: v2_size,
                digest: layerv2_digest.clone(),
            },
        ],
    };

    let manifest_json_bytes = serde_json::to_vec(&manifest_oci)?;
    let manifest_hash_array = Sha256::digest(&manifest_json_bytes);
    let manifest_hash_hex: String = manifest_hash_array
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect();
    let manifest_digest = format!("sha256:{}", manifest_hash_hex);
    let clean_manifest_hash = manifest_digest.replace("sha256:", "");

    let manifest_blob_path = format!("{}/blobs/{}", IMAGES_PATH, clean_manifest_hash);
    fs::write(&manifest_blob_path, &manifest_json_bytes).await?;
    log_success!("Saving manifest.json blobs success!");

    // unpack to usable image
    log_info!("Unpacking image to useable..");
    let layer_digests = vec![layerv1_digest.clone(), layerv2_digest.clone()];

    auto_unpack(image_name.clone(), image_tag.clone(), &layer_digests).await?;
    log_success!("Unpacking sucess, image can be used now!.");

    // TODO:
    // Daftarkan semua blobs tadi ke dalam index.json di host
    // root@localhost:/var/lib/obscatd/images# ls
    // arm64v8_busybox_latest	arm64v8_node_24  arm64v8_node_24-alpine  blobs	index.json

    // struktur contoh index.json
    //     root@localhost:/var/lib/obscatd/images# cat index.json
    // [
    //   {
    //     "name": "arm64v8/busybox",
    //     "tag": "latest",
    //     "size": 1915390,
    //     "layers": [
    //       "sha256:55d2dadd4bbc7132e31b89f47d8f7cc517cac013563328b707c933d42c4a2c07"
    //     ]
    //   },
    //   {
    //     "name": "arm64v8/node",
    //     "tag": "24-alpine",
    //     "size": 62304621,
    //     "layers": [
    //       "sha256:b90627b8f4292fd3cb63f0f27f0b11c37f04ba88ef3b78d4948ea0ace18c85e9",
    //       "sha256:5990dbc8d622cb596f58f9515f179915723cd1126e3b5264bfc403a1430e880d",
    //       "sha256:3722e830560e975eadfac7540e68a2e9cf887dd49b0683e7a2738e88a3887ab4",
    //       "sha256:99412228dfd5923a0c1f3e338b4e46e42052692e1cd302db569cf260061897bb"
    //     ]
    //   }
    // ]

    // daftarkan image hasil build agar bisa terdaftar di image list
    // tambahkan helper agar auto estrak atau opsional
    // fungsi save untuk kompres seluruh blobs image hasil build menjadi file tar
    // sesuaikan container_build dengan deployment_build (copy saja agar sama)

    log_info!("Register image to index.json...");
    let total_image_size = v1_size + v2_size + config_size + (manifest_json_bytes.len() as u64);

    let new_entry = ImageEntry {
        name: image_name.clone(),
        tag: image_tag.clone(),
        size: total_image_size,
        layers: vec![
            manifest_oci.layers[0].digest.clone(),
            manifest_oci.layers[1].digest.clone(),
        ],
        manifest: Some(manifest_digest.clone()),
    };

    let index_path = format!("{}/index.json", IMAGES_PATH);
    let mut index_list: Vec<ImageEntry> = match fs::read_to_string(&index_path).await {
        Ok(content) if !content.trim().is_empty() => serde_json::from_str(&content)?,
        _ => Vec::new(),
    };

    index_list.retain(|item| !(item.name == image_name.clone() && item.tag == image_tag.clone()));
    index_list.push(new_entry);

    let update_index = serde_json::to_string_pretty(&index_list)?;
    let temp_index_path = format!("{}/index.json.tmp", IMAGES_PATH);
    fs::write(&temp_index_path, &update_index).await?;
    fs::rename(&temp_index_path, &index_path).await?;

    log_success!("Building image {}:{} sucess!", image_name, image_tag);
    println!(
        "Image Information:\nName: {}\nTag: {}\nTotal Size (Byte): {}",
        image_name, image_tag, total_image_size
    );

    Ok(())
}
