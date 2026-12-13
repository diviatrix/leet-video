use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use thiserror::Error;
use uuid::Uuid;

use super::timeline::PROJECT_MANIFEST_VERSION;

pub const SOURCES_DIR: &str = "sources";
pub const DATA_DIR: &str = "data";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportKind {
    Video,
    Audio,
    Image,
    Tracking,
    Transcript,
    Highlights,
}

impl ImportKind {
    pub fn is_media(self) -> bool {
        matches!(self, Self::Video | Self::Audio | Self::Image)
    }

    pub fn is_data(self) -> bool {
        !self.is_media()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub id: Uuid,
    pub kind: ImportKind,
    pub origin: String,
    #[serde(default)]
    pub snapshot: Option<String>,
    pub data: String,
    #[serde(default)]
    pub parent: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    pub name: String,
    pub imports: Vec<ImportRecord>,
}

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported project version {found}, expected {expected}")]
    Version { expected: u32, found: u32 },
    #[error("duplicate import id {0}")]
    DuplicateId(Uuid),
    #[error("import {id}: unresolved parent {parent}")]
    UnresolvedParent { id: Uuid, parent: Uuid },
    #[error("import {id}: parent {parent} must be a media import")]
    ParentNotMedia { id: Uuid, parent: Uuid },
    #[error("import {0}: parent chain contains a cycle")]
    ParentCycle(Uuid),
    #[error("import {id}: {kind:?} import requires a media parent")]
    DataWithoutParent { id: Uuid, kind: ImportKind },
    #[error("data import {id}: duplicate {kind:?} import for media {parent}")]
    DuplicateDataImport {
        id: Uuid,
        parent: Uuid,
        kind: ImportKind,
    },
    #[error("media {parent} already has a {kind:?} data import {existing}")]
    DataSlotTaken {
        parent: Uuid,
        kind: ImportKind,
        existing: Uuid,
    },
    #[error("import {0}: origin must not be empty")]
    EmptyOrigin(Uuid),
    #[error("import {0}: snapshot must be a safe relative path inside sources/")]
    UnsafeSnapshot(Uuid),
}

fn snapshot_is_safe(path: &str) -> bool {
    let mut parts = path.split(['/', '\\']);
    if parts.next() != Some(SOURCES_DIR) {
        return false;
    }
    let mut nested = false;
    for part in parts {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        nested = true;
    }
    nested
}

pub fn data_rel_path(id: &Uuid) -> String {
    format!("{DATA_DIR}/{id}.json")
}

pub fn snapshot_rel_path(id: &Uuid, origin: &str) -> String {
    let ext = std::path::Path::new(origin)
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    if ext.is_empty() {
        format!("{SOURCES_DIR}/{id}")
    } else {
        format!("{SOURCES_DIR}/{id}.{ext}")
    }
}

impl ProjectFile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            version: PROJECT_MANIFEST_VERSION,
            name: name.into(),
            imports: Vec::new(),
        }
    }

    pub fn from_json(json: &str) -> Result<Self, ProjectError> {
        let file: Self = serde_json::from_str(json)?;
        file.validate()?;
        Ok(file)
    }

    pub fn validate(&self) -> Result<(), ProjectError> {
        if self.version != PROJECT_MANIFEST_VERSION {
            return Err(ProjectError::Version {
                expected: PROJECT_MANIFEST_VERSION,
                found: self.version,
            });
        }
        let mut ids = HashSet::with_capacity(self.imports.len());
        for imp in &self.imports {
            if !ids.insert(imp.id) {
                return Err(ProjectError::DuplicateId(imp.id));
            }
        }
        let by_id: HashMap<Uuid, &ImportRecord> = self.imports.iter().map(|i| (i.id, i)).collect();
        for imp in &self.imports {
            match imp.parent {
                Some(parent) => {
                    let owner = by_id
                        .get(&parent)
                        .ok_or(ProjectError::UnresolvedParent { id: imp.id, parent })?;
                    if !owner.kind.is_media() {
                        return Err(ProjectError::ParentNotMedia { id: imp.id, parent });
                    }
                }
                None => {
                    if imp.kind.is_data() {
                        return Err(ProjectError::DataWithoutParent {
                            id: imp.id,
                            kind: imp.kind,
                        });
                    }
                }
            }
            if imp.origin.is_empty() {
                return Err(ProjectError::EmptyOrigin(imp.id));
            }
            if let Some(snapshot) = &imp.snapshot {
                if !snapshot_is_safe(snapshot) {
                    return Err(ProjectError::UnsafeSnapshot(imp.id));
                }
            }
        }
        for imp in &self.imports {
            let mut seen = HashSet::new();
            seen.insert(imp.id);
            let mut next = imp.parent;
            while let Some(parent) = next {
                if !seen.insert(parent) {
                    return Err(ProjectError::ParentCycle(imp.id));
                }
                next = by_id
                    .get(&parent)
                    .ok_or(ProjectError::UnresolvedParent { id: imp.id, parent })?
                    .parent;
            }
        }
        let mut data_keys: HashSet<(Uuid, ImportKind)> = HashSet::new();
        for imp in &self.imports {
            if imp.kind.is_data() {
                if let Some(parent) = imp.parent {
                    if !data_keys.insert((parent, imp.kind)) {
                        return Err(ProjectError::DuplicateDataImport {
                            id: imp.id,
                            parent,
                            kind: imp.kind,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn add_import(&mut self, record: ImportRecord) -> Result<(), ProjectError> {
        if let Some(parent) = record.parent {
            if record.kind.is_data() {
                if let Some(existing) = self
                    .imports
                    .iter()
                    .find(|i| i.parent == Some(parent) && i.kind == record.kind)
                {
                    return Err(ProjectError::DataSlotTaken {
                        parent,
                        kind: record.kind,
                        existing: existing.id,
                    });
                }
            }
        }
        self.imports.push(record);
        if let Err(err) = self.validate() {
            self.imports.pop();
            return Err(err);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn media_import(id: Uuid) -> ImportRecord {
        ImportRecord {
            id,
            kind: ImportKind::Video,
            origin: "/videos/stream.mkv".into(),
            snapshot: None,
            data: data_rel_path(&id),
            parent: None,
        }
    }

    fn data_import(id: Uuid, kind: ImportKind, parent: Uuid) -> ImportRecord {
        ImportRecord {
            id,
            kind,
            origin: "/docs/session.json".into(),
            snapshot: None,
            data: data_rel_path(&id),
            parent: Some(parent),
        }
    }

    fn project(imports: Vec<ImportRecord>) -> ProjectFile {
        ProjectFile {
            version: PROJECT_MANIFEST_VERSION,
            name: "My stream".into(),
            imports,
        }
    }

    const SCHEMA_PROJECT_JSON: &str = r#"{
      "version": 1,
      "name": "My stream",
      "imports": [
        {
          "id": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1",
          "kind": "video",
          "origin": "/home/user/Videos/stream.mkv",
          "snapshot": null,
          "data": "data/e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1.json",
          "parent": null
        },
        {
          "id": "f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c",
          "kind": "tracking",
          "origin": "/home/user/Documents/leet-video/20261210-203000.json",
          "snapshot": null,
          "data": "data/f7a8b9c0-d1e2-4f3a-c456-7d8e9f0a1b2c.json",
          "parent": "e6f7a8b9-c0d1-4e2f-b034-5c6d7e8f90a1"
        }
      ]
    }"#;

    #[test]
    fn schema_project_json_roundtrip() {
        let file = ProjectFile::from_json(SCHEMA_PROJECT_JSON).unwrap();
        assert_eq!(file.name, "My stream");
        assert_eq!(file.imports.len(), 2);
        assert_eq!(file.imports[0].kind, ImportKind::Video);
        assert_eq!(file.imports[1].kind, ImportKind::Tracking);
        let value = serde_json::to_value(&file).unwrap();
        let original: serde_json::Value = serde_json::from_str(SCHEMA_PROJECT_JSON).unwrap();
        assert_eq!(value, original);
    }

    #[test]
    fn import_record_nulls_survive_roundtrip() {
        let rec = media_import(uid(1));
        let json = serde_json::to_string(&rec).unwrap();
        assert!(json.contains("\"snapshot\":null"));
        assert!(json.contains("\"parent\":null"));
        let back: ImportRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back, rec);
    }

    #[test]
    fn origin_and_snapshot_together_are_valid_and_roundtrip() {
        let mut rec = media_import(uid(1));
        rec.snapshot = Some(format!("{SOURCES_DIR}/{}.mkv", rec.id));
        let file = project(vec![rec.clone()]);
        assert!(file.validate().is_ok());
        let json = serde_json::to_string(&rec).unwrap();
        let back: ImportRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back, rec);
    }

    #[test]
    fn snapshot_without_origin_rejected() {
        let mut rec = media_import(uid(1));
        rec.origin = String::new();
        rec.snapshot = Some(format!("{SOURCES_DIR}/{}.mkv", rec.id));
        let file = project(vec![rec]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::EmptyOrigin(id)) if id == uid(1)
        ));
    }

    #[test]
    fn empty_origin_rejected() {
        let mut rec = media_import(uid(1));
        rec.origin = String::new();
        let file = project(vec![rec]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::EmptyOrigin(id)) if id == uid(1)
        ));
    }

    #[test]
    fn snapshot_escaping_sources_rejected() {
        for snapshot in [
            "sources/../evil.mkv",
            "sources/sub/../../evil.mkv",
            "/etc/passwd",
            "evil.mkv",
            "data/evil.mkv",
        ] {
            let mut rec = media_import(uid(1));
            rec.snapshot = Some(snapshot.into());
            let file = project(vec![rec]);
            assert!(matches!(
                file.validate(),
                Err(ProjectError::UnsafeSnapshot(id)) if id == uid(1)
            ));
        }
    }

    #[test]
    fn duplicate_import_id_rejected() {
        let file = project(vec![media_import(uid(1)), media_import(uid(1))]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::DuplicateId(id)) if id == uid(1)
        ));
    }

    #[test]
    fn unresolved_parent_rejected() {
        let file = project(vec![data_import(uid(2), ImportKind::Tracking, uid(9))]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::UnresolvedParent { id, parent })
                if id == uid(2) && parent == uid(9)
        ));
    }

    #[test]
    fn parent_cycle_rejected() {
        let mut a = media_import(uid(1));
        a.parent = Some(uid(2));
        let mut b = media_import(uid(2));
        b.parent = Some(uid(1));
        let file = project(vec![a, b]);
        assert!(matches!(file.validate(), Err(ProjectError::ParentCycle(_))));
    }

    #[test]
    fn duplicate_data_import_per_media_rejected() {
        let file = project(vec![
            media_import(uid(1)),
            data_import(uid(2), ImportKind::Tracking, uid(1)),
            data_import(uid(3), ImportKind::Tracking, uid(1)),
        ]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::DuplicateDataImport { parent, kind, .. })
                if parent == uid(1) && kind == ImportKind::Tracking
        ));
    }

    #[test]
    fn distinct_data_kinds_per_media_are_valid() {
        let file = project(vec![
            media_import(uid(1)),
            data_import(uid(2), ImportKind::Tracking, uid(1)),
            data_import(uid(3), ImportKind::Transcript, uid(1)),
            data_import(uid(4), ImportKind::Highlights, uid(1)),
        ]);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn data_import_requires_media_parent() {
        let file = project(vec![data_import(uid(2), ImportKind::Tracking, uid(1))]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::UnresolvedParent { .. })
        ));
        let orphan = ImportRecord {
            parent: None,
            ..data_import(uid(2), ImportKind::Tracking, uid(1))
        };
        let file = project(vec![media_import(uid(1)), orphan]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::DataWithoutParent { id, .. }) if id == uid(2)
        ));
    }

    #[test]
    fn data_parent_must_be_media() {
        let file = project(vec![
            media_import(uid(1)),
            data_import(uid(2), ImportKind::Tracking, uid(1)),
            data_import(uid(3), ImportKind::Transcript, uid(2)),
        ]);
        assert!(matches!(
            file.validate(),
            Err(ProjectError::ParentNotMedia { id, parent })
                if id == uid(3) && parent == uid(2)
        ));
    }

    #[test]
    fn wrong_version_rejected() {
        let mut file = project(vec![media_import(uid(1))]);
        file.version = 7;
        assert!(matches!(
            file.validate(),
            Err(ProjectError::Version {
                expected: 1,
                found: 7
            })
        ));
    }

    #[test]
    fn data_rel_path_matches_layout() {
        let id = uid(1);
        assert_eq!(data_rel_path(&id), format!("data/{id}.json"));
    }

    #[test]
    fn snapshot_rel_path_matches_layout() {
        let id = uid(1);
        assert_eq!(
            snapshot_rel_path(&id, "/videos/stream.mkv"),
            format!("sources/{id}.mkv")
        );
        assert_eq!(
            snapshot_rel_path(&id, "/videos/STREAM.MKV"),
            format!("sources/{id}.MKV")
        );
        assert_eq!(
            snapshot_rel_path(&id, "/videos/noext"),
            format!("sources/{id}")
        );
    }

    #[test]
    fn add_import_appends_media_and_linked_data() {
        let mut file = project(vec![]);
        let media = media_import(uid(1));
        file.add_import(media.clone()).unwrap();
        let data = data_import(uid(2), ImportKind::Transcript, uid(1));
        file.add_import(data.clone()).unwrap();
        assert_eq!(file.imports, vec![media, data]);
        assert!(file.validate().is_ok());
    }

    #[test]
    fn add_import_slot_taken_names_existing_id() {
        let mut file = project(vec![
            media_import(uid(1)),
            data_import(uid(2), ImportKind::Tracking, uid(1)),
        ]);
        let second = data_import(uid(3), ImportKind::Tracking, uid(1));
        assert!(matches!(
            file.add_import(second),
            Err(ProjectError::DataSlotTaken {
                parent,
                kind: ImportKind::Tracking,
                existing,
            }) if parent == uid(1) && existing == uid(2)
        ));
        assert_eq!(file.imports.len(), 2);
    }

    #[test]
    fn add_import_distinct_kinds_share_one_media() {
        let mut file = project(vec![
            media_import(uid(1)),
            data_import(uid(2), ImportKind::Tracking, uid(1)),
        ]);
        file.add_import(data_import(uid(3), ImportKind::Highlights, uid(1)))
            .unwrap();
        assert_eq!(file.imports.len(), 3);
    }

    #[test]
    fn add_import_duplicate_id_keeps_manifest_untouched() {
        let mut file = project(vec![media_import(uid(1))]);
        assert!(matches!(
            file.add_import(media_import(uid(1))),
            Err(ProjectError::DuplicateId(id)) if id == uid(1)
        ));
        assert_eq!(file.imports.len(), 1);
    }

    #[test]
    fn add_import_unresolved_parent_keeps_manifest_untouched() {
        let mut file = project(vec![]);
        let data = data_import(uid(2), ImportKind::Tracking, uid(9));
        assert!(matches!(
            file.add_import(data),
            Err(ProjectError::UnresolvedParent { id, parent })
                if id == uid(2) && parent == uid(9)
        ));
        assert!(file.imports.is_empty());
    }

    #[test]
    fn add_import_data_without_parent_rejected() {
        let mut file = project(vec![]);
        let orphan = ImportRecord {
            parent: None,
            ..data_import(uid(2), ImportKind::Tracking, uid(1))
        };
        assert!(matches!(
            file.add_import(orphan),
            Err(ProjectError::DataWithoutParent { id, .. }) if id == uid(2)
        ));
        assert!(file.imports.is_empty());
    }

    #[test]
    fn add_import_invalid_origin_keeps_manifest_untouched() {
        let mut file = project(vec![]);
        let mut bad = media_import(uid(1));
        bad.origin = String::new();
        assert!(matches!(
            file.add_import(bad),
            Err(ProjectError::EmptyOrigin(id)) if id == uid(1)
        ));
        assert!(file.imports.is_empty());
    }
}
