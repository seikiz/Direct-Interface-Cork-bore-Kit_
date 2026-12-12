use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

use dick_kernel::{KernelError, Module, ModuleManifest, Result, ServiceRegistry};
use serde_json::json;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

pub struct BackupModule;

impl Module for BackupModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: "backup".into(),
            version: "0.1.0.0".into(),
            provides_services: vec!["backup.export".into(), "backup.restore".into()],
            requires: vec![],
        }
    }

    fn register(&self, registry: &ServiceRegistry) -> Result<()> {
        registry.register_service(
            "backup.export",
            Arc::new(|v| {
                let src = v.get("src_dir").and_then(|s| s.as_str()).ok_or_else(|| KernelError::InvalidPayload("src_dir".into()))?;
                let out = v.get("out_zip").and_then(|s| s.as_str()).ok_or_else(|| KernelError::InvalidPayload("out_zip".into()))?;
                let count = export_zip(Path::new(src), Path::new(out))?;
                Ok(json!({ "ok": true, "files": count, "path": out }))
            }),
        )?;
        registry.register_service(
            "backup.restore",
            Arc::new(|v| {
                let zip_path = v.get("zip_path").and_then(|s| s.as_str()).ok_or_else(|| KernelError::InvalidPayload("zip_path".into()))?;
                let dst = v.get("dst_dir").and_then(|s| s.as_str()).ok_or_else(|| KernelError::InvalidPayload("dst_dir".into()))?;
                let count = restore_zip(Path::new(zip_path), Path::new(dst))?;
                Ok(json!({ "ok": true, "files": count }))
            }),
        )?;
        Ok(())
    }
}

pub fn export_zip(src_dir: &Path, out_zip: &Path) -> Result<usize> {
    if let Some(parent) = out_zip.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(out_zip)?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0usize;

    for folder in ["saves", "roles", "worlds", "personas"] {
        let dir = src_dir.join(folder);
        if !dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&dir)?.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = format!("{}/{}", folder, entry.file_name().to_string_lossy());
                zip.start_file(name, opts)
                    .map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
                let bytes = std::fs::read(&p)?;
                zip.write_all(&bytes)?;
                count += 1;
            }
        }
    }
    let cfg = src_dir.join("config.json");
    if cfg.is_file() {
        zip.start_file("config.json", opts)
            .map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
        zip.write_all(&std::fs::read(&cfg)?)?;
        count += 1;
    }
    zip.finish()
        .map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
    Ok(count)
}

pub fn restore_zip(zip_path: &Path, dst_dir: &Path) -> Result<usize> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
    let mut count = 0usize;
    for i in 0..archive.len() {
        let mut item = archive
            .by_index(i)
            .map_err(|e| KernelError::InvalidPayload(e.to_string()))?;
        let Some(rel) = item.enclosed_name() else {
            continue;
        };
        let out_path = dst_dir.join(rel);
        if item.is_dir() {
            std::fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buf = Vec::new();
            item.read_to_end(&mut buf)?;
            std::fs::write(&out_path, buf)?;
            count += 1;
        }
    }
    Ok(count)
}
