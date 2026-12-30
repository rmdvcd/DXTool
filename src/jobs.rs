use crate::model::json_string;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Risk {
    ReadOnly,
    Controlled,
    Destructive,
}

impl Risk {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::Controlled => "controlled",
            Self::Destructive => "destructive",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModuleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub risk: Risk,
    pub status: &'static str,
}

pub const MODULES: &[ModuleInfo] = &[
    ModuleInfo {
        id: "hardware",
        name: "Inventario de hardware",
        description: "CPU, placa base, memoria y sensores disponibles.",
        risk: Risk::ReadOnly,
        status: "available",
    },
    ModuleInfo {
        id: "disk_health",
        name: "Salud de discos",
        description: "Inventario de discos y datos SMART cuando están disponibles.",
        risk: Risk::ReadOnly,
        status: "partial",
    },
    ModuleInfo {
        id: "processes",
        name: "Procesos",
        description: "Lista de procesos; el control de procesos requiere un adaptador seguro.",
        risk: Risk::Controlled,
        status: "partial",
    },
    ModuleInfo {
        id: "storage_analysis",
        name: "Análisis de espacio",
        description: "Recorrido de solo lectura de archivos y carpetas.",
        risk: Risk::ReadOnly,
        status: "available",
    },
    ModuleInfo {
        id: "benchmark",
        name: "Benchmark de disco",
        description: "Lectura limitada de archivos; la escritura en disco permanece bloqueada.",
        risk: Risk::Controlled,
        status: "partial",
    },
    ModuleInfo {
        id: "partitions",
        name: "Particiones",
        description: "Planes de particionado, clonación y recuperación de particiones.",
        risk: Risk::Destructive,
        status: "planned",
    },
    ModuleInfo {
        id: "backup_restore",
        name: "Copias de seguridad",
        description: "Planes de copia y restauración de archivos e imágenes.",
        risk: Risk::Controlled,
        status: "planned",
    },
    ModuleInfo {
        id: "drivers",
        name: "Drivers",
        description: "Inventario, respaldo, actualización y reversión de drivers.",
        risk: Risk::Destructive,
        status: "planned",
    },
    ModuleInfo {
        id: "automation",
        name: "Automatización",
        description: "Ejecución controlada de scripts de PowerShell u otros intérpretes.",
        risk: Risk::Controlled,
        status: "planned",
    },
    ModuleInfo {
        id: "file_recovery",
        name: "Recuperación de archivos",
        description: "Escaneo y planes de recuperación sin sobrescribir la fuente.",
        risk: Risk::Destructive,
        status: "planned",
    },
    ModuleInfo {
        id: "security_scan",
        name: "Escaneo de seguridad",
        description: "Integración de un motor antivirus externo y reportes.",
        risk: Risk::Controlled,
        status: "planned",
    },
    ModuleInfo {
        id: "boot_media",
        name: "Medios de arranque",
        description: "Planes para Rufus, Ventoy y otros medios USB de arranque.",
        risk: Risk::Destructive,
        status: "planned",
    },
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JobPlan {
    pub module: String,
    pub operation: String,
    pub target: String,
    pub risk: Risk,
    pub requires_confirmation: bool,
    pub message: String,
}

impl JobPlan {
    pub fn to_json(&self) -> String {
        let mut json = String::from("{");
        json.push_str("\"module\":");
        json.push_str(&json_string(&self.module));
        json.push_str(",\"operation\":");
        json.push_str(&json_string(&self.operation));
        json.push_str(",\"target\":");
        json.push_str(&json_string(&self.target));
        json.push_str(",\"risk\":");
        json.push_str(&json_string(self.risk.as_str()));
        json.push_str(",\"requires_confirmation\":");
        json.push_str(if self.requires_confirmation { "true" } else { "false" });
        json.push_str(",\"execution\":\"plan_only\",");
        json.push_str("\"message\":");
        json.push_str(&json_string(&self.message));
        json.push('}');
        json
    }
}

/// Applications represented by each shared capability. The catalog describes
/// capabilities; it does not install, download, or execute the referenced tools.
pub fn module_references(id: &str) -> &'static [&'static str] {
    match id {
        "hardware" => &["CPU-Z", "HWiNFO"],
        "disk_health" => &["Hard Disk Sentinel", "Primochenko / HDD Regenerator"],
        "processes" => &["Task Manager"],
        "benchmark" => &["Disk Benchmark"],
        "partitions" => &["MiniTool Partition Wizard"],
        "backup_restore" => &["Acronis True Image"],
        "drivers" => &["Driver Manager", "Driver Booster"],
        "automation" => &["PowerShell"],
        "file_recovery" => &["Recuva"],
        "storage_analysis" => &["TreeWizard / analizador de disco"],
        "security_scan" => &["Antivirus portable"],
        "boot_media" => &["Rufus", "Ventoy"],
        _ => &[],
    }
}

pub fn module_catalog_json() -> String {
    let mut json = String::from("{\"modules\":[");
    for (index, module) in MODULES.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        json.push_str("{\"id\":");
        json.push_str(&json_string(module.id));
        json.push_str(",\"name\":");
        json.push_str(&json_string(module.name));
        json.push_str(",\"description\":");
        json.push_str(&json_string(module.description));
        json.push_str(",\"risk\":");
        json.push_str(&json_string(module.risk.as_str()));
        json.push_str(",\"status\":");
        json.push_str(&json_string(module.status));
        json.push_str(",\"references\":[");
        for (reference_index, reference) in module_references(module.id).iter().enumerate() {
            if reference_index > 0 {
                json.push(',');
            }
            json.push_str(&json_string(reference));
        }
        json.push_str("]}");
    }
    json.push_str("]}");
    json
}

/// Build a non-executing plan. High-risk adapters must implement their own
/// confirmation and safety checks before any write operation is enabled.
pub fn plan_job(module: &str, operation: &str, target: &str) -> Result<JobPlan, String> {
    let info = MODULES
        .iter()
        .find(|module_info| module_info.id == module)
        .ok_or_else(|| format!("unknown module '{module}'"))?;
    if operation.trim().is_empty() {
        return Err("operation cannot be empty".to_string());
    }
    if target.trim().is_empty() {
        return Err("target cannot be empty".to_string());
    }
    if operation.len() > 200 || target.len() > 2_048 {
        return Err("operation or target is too long".to_string());
    }
    let requires_confirmation = info.risk != Risk::ReadOnly;
    let message = if info.status == "available" {
        "Plan de solo lectura listo; no se modificó el sistema.".to_string()
    } else {
        "Adaptador de ejecución pendiente; no se modificó el sistema.".to_string()
    };
    Ok(JobPlan {
        module: info.id.to_string(),
        operation: operation.trim().to_string(),
        target: target.trim().to_string(),
        risk: info.risk,
        requires_confirmation,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_all_modules() {
        let json = module_catalog_json();
        assert!(json.contains("\"hardware\""));
        assert!(json.contains("\"boot_media\""));
        assert_eq!(MODULES.len(), 12);
    }

    #[test]
    fn catalog_covers_all_sixteen_references() {
        let json = module_catalog_json();
        for reference in [
            "CPU-Z",
            "Hard Disk Sentinel",
            "Task Manager",
            "Disk Benchmark",
            "MiniTool Partition Wizard",
            "Acronis True Image",
            "Driver Manager",
            "Driver Booster",
            "HWiNFO",
            "Primochenko / HDD Regenerator",
            "PowerShell",
            "Recuva",
            "TreeWizard / analizador de disco",
            "Antivirus portable",
            "Rufus",
            "Ventoy",
        ] {
            assert!(json.contains(reference), "missing reference: {reference}");
        }
    }

    #[test]
    fn destructive_plan_requires_confirmation_and_never_executes() {
        let plan = plan_job("partitions", "resize", "/dev/test").unwrap();
        assert_eq!(plan.risk, Risk::Destructive);
        assert!(plan.requires_confirmation);
        assert!(plan.to_json().contains("\"execution\":\"plan_only\""));
    }

    #[test]
    fn invalid_plans_are_rejected() {
        assert!(plan_job("unknown", "scan", "/tmp").is_err());
        assert!(plan_job("hardware", "", "/tmp").is_err());
        assert!(plan_job("hardware", "scan", "").is_err());
    }
}
