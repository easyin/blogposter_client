use crate::image_fetch::save_normalized_image;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BusinessImage {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtraBrowserProfile {
    pub id: String,
    #[serde(default = "default_profile_platform")]
    pub platform: String,
    pub label: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub accounts: HashMap<String, String>,
}

fn default_profile_platform() -> String {
    "all".to_string()
}

pub fn is_valid_browser_profile_platform(plat: &str) -> bool {
    matches!(
        plat,
        "all"
            | "naver"
            | "tistory"
            | "instagram"
            | "facebook"
            | "threads"
            | "youtube"
            | "tiktok"
            | "naver_tv"
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct ChannelDefaultProfiles {
    #[serde(default)]
    pub blog: Option<String>,
    #[serde(default)]
    pub cardnews: Option<String>,
    #[serde(default)]
    pub shorts: Option<String>,
    #[serde(default)]
    pub motion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BusinessProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub images: Vec<BusinessImage>,
    #[serde(default)]
    pub default_preset_id: Option<String>,
    #[serde(default)]
    pub extra_profiles: Vec<ExtraBrowserProfile>,
    #[serde(default)]
    pub default_profiles: ChannelDefaultProfiles,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportedBusinessImage {
    pub id: String,
    pub path: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub thumb_data_url: String,
}

pub fn sanitize_business_id(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

pub fn load_businesses_from(path: &Path) -> Result<Vec<BusinessProfile>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("업체정보 파일을 읽지 못했습니다: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items: Vec<BusinessProfile> =
        serde_json::from_str(&raw).map_err(|e| format!("업체정보 JSON 파싱 실패: {}", e))?;
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

pub fn save_businesses_to(path: &Path, items: &[BusinessProfile]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("업체정보 저장 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(items)
        .map_err(|e| format!("업체정보 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json)
        .map_err(|e| format!("업체정보 임시 파일 저장 실패: {}", e))?;
    std::fs::rename(&tmp_path, path)
        .map_err(|e| format!("업체정보 파일 저장 실패: {}", e))
}

pub fn upsert_business_in(
    path: &Path,
    mut incoming: BusinessProfile,
) -> Result<BusinessProfile, String> {
    let id_clean = incoming.id.trim().to_string();
    let name_clean = incoming.name.trim().to_string();
    if id_clean.is_empty() {
        return Err("INVALID_INPUT|업체 ID가 비어 있습니다.".to_string());
    }
    if name_clean.is_empty() {
        return Err("INVALID_INPUT|업체명을 입력해 주세요.".to_string());
    }
    incoming.id = id_clean;
    incoming.name = name_clean;
    incoming.category = incoming.category.trim().to_string();
    incoming.description = incoming.description.trim().to_string();
    incoming.default_preset_id = incoming
        .default_preset_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    for img in &mut incoming.images {
        img.id = img.id.trim().to_string();
        img.path = img.path.trim().to_string();
        img.label = img.label.trim().to_string();
    }
    incoming.images.retain(|img| !img.path.is_empty());

    let mut seen_prof_ids = std::collections::HashSet::new();
    let mut cleaned_profiles = Vec::new();
    for mut prof in incoming.extra_profiles {
        prof.id = prof.id.trim().to_string();
        prof.platform = prof.platform.trim().to_ascii_lowercase();
        if prof.platform.is_empty() {
            prof.platform = "all".to_string();
        }
        prof.label = prof.label.trim().to_string();
        if prof.label.is_empty() {
            prof.label = "추가 브라우저 프로필".to_string();
        }
        prof.account = prof
            .account
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty());
        prof.note = prof.note.trim().to_string();
        let mut clean_accounts = HashMap::new();
        for (k, v) in prof.accounts {
            let ck = k.trim().to_ascii_lowercase();
            let cv = v.trim().to_string();
            if !ck.is_empty() && !cv.is_empty() {
                clean_accounts.insert(ck, cv);
            }
        }
        prof.accounts = clean_accounts;
        if prof.id.is_empty() || !is_valid_browser_profile_platform(&prof.platform) {
            continue;
        }
        if seen_prof_ids.insert(prof.id.clone()) {
            cleaned_profiles.push(prof);
        }
    }
    incoming.extra_profiles = cleaned_profiles;

    let clean_def = |opt: Option<String>| {
        opt.map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && seen_prof_ids.contains(s))
    };
    incoming.default_profiles = ChannelDefaultProfiles {
        blog: clean_def(incoming.default_profiles.blog),
        cardnews: clean_def(incoming.default_profiles.cardnews),
        shorts: clean_def(incoming.default_profiles.shorts),
        motion: clean_def(incoming.default_profiles.motion),
    };

    let mut items = load_businesses_from(path)?;
    if let Some(existing) = items.iter_mut().find(|b| b.id == incoming.id) {
        existing.name = incoming.name;
        existing.category = incoming.category;
        existing.description = incoming.description;
        existing.images = incoming.images;
        existing.default_preset_id = incoming.default_preset_id;
        existing.extra_profiles = incoming.extra_profiles;
        existing.default_profiles = incoming.default_profiles;
        existing.updated_at = incoming.updated_at;
        incoming = existing.clone();
    } else {
        if incoming.created_at == 0 {
            incoming.created_at = incoming.updated_at;
        }
        items.push(incoming.clone());
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_businesses_to(path, &items)?;
    Ok(incoming)
}

pub fn delete_business_in(
    path: &Path,
    images_root: &Path,
    id: &str,
) -> Result<Vec<BusinessProfile>, String> {
    let mut items = load_businesses_from(path)?;
    items.retain(|b| b.id != id);
    save_businesses_to(path, &items)?;

    let safe_dir = images_root.join(sanitize_business_id(id));
    if safe_dir.exists() {
        let _ = std::fs::remove_dir_all(&safe_dir);
    }
    Ok(items)
}

pub fn import_business_images_into(
    images_root: &Path,
    business_id: &str,
    source_paths: &[String],
) -> Result<Vec<ImportedBusinessImage>, String> {
    let safe_id = sanitize_business_id(business_id);
    let dest_dir: PathBuf = images_root.join(&safe_id);
    std::fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("업체 이미지 저장 폴더 생성 실패: {}", e))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let mut out = Vec::new();
    for (idx, raw_src) in source_paths.iter().enumerate() {
        let src = raw_src.trim();
        if src.is_empty() {
            continue;
        }
        let src_path = Path::new(src);
        let img = image::open(src_path).map_err(|e| {
            format!(
                "IMAGE_GEN_ERROR|선택한 업체 이미지를 열지 못했습니다 ({}): {}",
                src, e
            )
        })?;

        let img_id = format!("bimg_{}_{}", stamp, idx);
        let dest = dest_dir.join(format!("biz_{}_{}.jpg", stamp, idx));
        let (width, height, thumb_data_url) = save_normalized_image(img, &dest)?;

        let label = src_path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("업체 이미지")
            .to_string();

        out.push(ImportedBusinessImage {
            id: img_id,
            path: dest.to_string_lossy().to_string(),
            label,
            width,
            height,
            thumb_data_url,
        });
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn business_crud_round_trip_and_delete_cleans_images() {
        let dir = std::env::temp_dir().join(format!(
            "bp_business_crud_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = dir.join("businesses.json");
        let imgs_root = dir.join("business-images");

        assert_eq!(load_businesses_from(&file).unwrap(), Vec::new());

        let safe_id = sanitize_business_id("biz-1");
        let biz_img_dir = imgs_root.join(&safe_id);
        std::fs::create_dir_all(&biz_img_dir).unwrap();
        let dummy_img = biz_img_dir.join("sample.jpg");
        std::fs::write(&dummy_img, b"dummy").unwrap();

        let created = upsert_business_in(
            &file,
            BusinessProfile {
                id: "biz-1".to_string(),
                name: "  연남동 로스터리 카페  ".to_string(),
                category: " 스페셜티 카페 ".to_string(),
                description: " 직접 로스팅한 원두와 말차 디저트 ".to_string(),
                images: vec![BusinessImage {
                    id: "img1".to_string(),
                    path: dummy_img.to_string_lossy().to_string(),
                    label: " 매장 외관 ".to_string(),
                }],
                default_preset_id: Some("  preset_cafe  ".to_string()),
                extra_profiles: vec![
                    ExtraBrowserProfile {
                        id: " acc_1 ".to_string(),
                        platform: " NAVER ".to_string(),
                        label: "  서브계정 1  ".to_string(),
                        account: Some(" sub_id ".to_string()),
                        note: " 서브 블로그용 ".to_string(),
                        accounts: HashMap::new(),
                    },
                    ExtraBrowserProfile {
                        id: "acc_1".to_string(),
                        platform: "naver".to_string(),
                        label: "중복 무시".to_string(),
                        account: None,
                        note: String::new(),
                        accounts: HashMap::new(),
                    },
                    ExtraBrowserProfile {
                        id: "acc_all".to_string(),
                        platform: "all".to_string(),
                        label: "마케팅 공용 프로필".to_string(),
                        account: None,
                        note: "인스타+유튜브".to_string(),
                        accounts: HashMap::new(),
                    },
                    ExtraBrowserProfile {
                        id: "acc_bad".to_string(),
                        platform: "unknown_plat".to_string(),
                        label: "미지원".to_string(),
                        account: None,
                        note: String::new(),
                        accounts: HashMap::new(),
                    },
                ],
                default_profiles: ChannelDefaultProfiles {
                    blog: Some(" acc_1 ".to_string()),
                    cardnews: Some("acc_all".to_string()),
                    shorts: Some("nonexistent_prof".to_string()),
                    motion: Some("acc_all".to_string()),
                },
                created_at: 1000,
                updated_at: 1000,
            },
        )
        .unwrap();
        assert_eq!(created.name, "연남동 로스터리 카페");
        assert_eq!(created.images[0].label, "매장 외관");
        assert_eq!(created.default_preset_id.as_deref(), Some("preset_cafe"));
        assert_eq!(created.extra_profiles.len(), 2);
        assert_eq!(created.extra_profiles[0].id, "acc_1");
        assert_eq!(created.extra_profiles[0].platform, "naver");
        assert_eq!(created.extra_profiles[0].label, "서브계정 1");
        assert_eq!(created.extra_profiles[0].account.as_deref(), Some("sub_id"));
        assert_eq!(created.extra_profiles[1].id, "acc_all");
        assert_eq!(created.extra_profiles[1].platform, "all");
        assert_eq!(created.default_profiles.blog.as_deref(), Some("acc_1"));
        assert_eq!(created.default_profiles.cardnews.as_deref(), Some("acc_all"));
        assert_eq!(created.default_profiles.shorts, None);
        assert_eq!(created.default_profiles.motion.as_deref(), Some("acc_all"));

        let updated = upsert_business_in(
            &file,
            BusinessProfile {
                id: "biz-1".to_string(),
                name: "연남동 로스터리".to_string(),
                category: "카페".to_string(),
                description: "수정된 설명".to_string(),
                images: vec![],
                default_preset_id: Some("   ".to_string()),
                extra_profiles: vec![],
                default_profiles: ChannelDefaultProfiles {
                    blog: Some("acc_1".to_string()),
                    cardnews: None,
                    shorts: None,
                    motion: None,
                },
                created_at: 2000,
                updated_at: 2000,
            },
        )
        .unwrap();
        assert_eq!(updated.created_at, 1000);
        assert_eq!(updated.name, "연남동 로스터리");
        assert_eq!(updated.default_preset_id, None);
        assert!(updated.extra_profiles.is_empty());
        assert_eq!(updated.default_profiles, ChannelDefaultProfiles::default());

        // Legacy JSON without default_preset_id / extra_profiles / default_profiles should deserialize cleanly.
        let legacy: BusinessProfile = serde_json::from_str(
            r#"{"id":"legacy","name":"구버전","created_at":1,"updated_at":1}"#,
        )
        .unwrap();
        assert_eq!(legacy.default_preset_id, None);
        assert!(legacy.extra_profiles.is_empty());
        assert_eq!(legacy.default_profiles, ChannelDefaultProfiles::default());

        let remaining = delete_business_in(&file, &imgs_root, "biz-1").unwrap();
        assert!(remaining.is_empty());
        assert!(!biz_img_dir.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_business_images_normalizes_and_creates_thumbnails() {
        let dir = std::env::temp_dir().join(format!(
            "bp_business_import_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let src_png = dir.join("cafe_interior.png");
        let img = DynamicImage::new_rgb8(640, 480);
        img.save(&src_png).unwrap();

        let imgs_root = dir.join("business-images");
        let imported = import_business_images_into(
            &imgs_root,
            "../evil/biz_abc",
            &[src_png.to_string_lossy().to_string()],
        )
        .unwrap();

        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].label, "cafe_interior");
        assert_eq!(imported[0].width, 640);
        assert_eq!(imported[0].height, 480);
        assert!(imported[0].thumb_data_url.starts_with("data:image/jpeg;base64,"));
        assert!(Path::new(&imported[0].path).is_file());
        assert!(imported[0].path.contains("evilbiz_abc"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
