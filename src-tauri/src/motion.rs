use crate::gemini::BusinessContext;
use crate::image_gen::{self, ImagePromptInput, ImageSettings};
use crate::env_check;
use crate::shorts::{ensure_node_bin, ensure_remotion_runtime};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn default_aspect() -> String {
    "9:16".to_string()
}
fn default_template() -> String {
    "hero_reveal".to_string()
}
fn default_duration() -> u32 {
    6
}
fn default_fps() -> u32 {
    30
}
fn default_primary() -> String {
    "#1E293B".to_string()
}
fn default_secondary() -> String {
    "#0F172A".to_string()
}
fn default_accent() -> String {
    "#F59E0B".to_string()
}
fn default_text_color() -> String {
    "#FFFFFF".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MotionTemplateInfo {
    pub id: String,
    pub name: String,
    pub ref_code: String,
    pub badge: String,
    pub recommended_aspect: String,
    pub default_duration: u32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MotionCallout {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub x_pct: f64,
    #[serde(default)]
    pub y_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MotionSlideItem {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub price: String,
    #[serde(default = "default_primary")]
    pub bg_color: String,
    #[serde(default)]
    pub image_path: Option<String>,
}

fn default_one_f64() -> f64 {
    1.0
}
fn default_transition() -> String {
    "crossfade".to_string()
}
fn default_bg_fx() -> String {
    "auto".to_string()
}
fn default_text_anim() -> String {
    "spring_up".to_string()
}
fn default_camera_motion() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MotionImageSlot {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image_prompt: String,
    #[serde(default)]
    pub assigned_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MotionScene {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_template")]
    pub effect_type: String,
    #[serde(default)]
    pub duration_sec: f64,
    #[serde(default = "default_transition")]
    pub transition: String,
    #[serde(default = "default_bg_fx")]
    pub bg_fx: String,
    #[serde(default)]
    pub overlay_fx: Vec<String>,
    #[serde(default = "default_text_anim")]
    pub text_anim: String,
    #[serde(default = "default_camera_motion")]
    pub camera_motion: String,
    #[serde(default)]
    pub stat_value: String,
    #[serde(default)]
    pub stat_label: String,
    #[serde(default)]
    pub eyebrow: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub subheadline: String,
    #[serde(default)]
    pub cta_text: String,
    #[serde(default = "default_primary")]
    pub primary_color: String,
    #[serde(default = "default_secondary")]
    pub secondary_color: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    #[serde(default = "default_text_color")]
    pub text_color: String,
    #[serde(default)]
    pub image_slot_id: Option<String>,
    #[serde(default)]
    pub hero_image_path: Option<String>,
    #[serde(default)]
    pub beat_words: Vec<String>,
    #[serde(default)]
    pub callouts: Vec<MotionCallout>,
    #[serde(default)]
    pub original_price: String,
    #[serde(default)]
    pub sale_price: String,
    #[serde(default)]
    pub discount_badge: String,
    #[serde(default)]
    pub marquee_text: String,
    #[serde(default)]
    pub items: Vec<MotionSlideItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MotionProject {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default = "default_template")]
    pub template_id: String,
    #[serde(default = "default_aspect")]
    pub aspect_ratio: String,
    #[serde(default = "default_duration")]
    pub duration_sec: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub subheadline: String,
    #[serde(default)]
    pub eyebrow: String,
    #[serde(default)]
    pub cta_text: String,
    #[serde(default)]
    pub brand_name: String,
    #[serde(default)]
    pub disclaimer: String,
    #[serde(default = "default_primary")]
    pub primary_color: String,
    #[serde(default = "default_secondary")]
    pub secondary_color: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    #[serde(default = "default_text_color")]
    pub text_color: String,
    #[serde(default)]
    pub hero_image_path: Option<String>,
    #[serde(default)]
    pub audio_path: Option<String>,
    #[serde(default = "default_one_f64")]
    pub audio_volume: f64,
    #[serde(default)]
    pub ai_rationale: String,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default)]
    pub needed_images: Vec<MotionImageSlot>,
    #[serde(default)]
    pub scenes: Vec<MotionScene>,
    #[serde(default = "default_bg_fx")]
    pub bg_fx: String,
    #[serde(default)]
    pub overlay_fx: Vec<String>,
    #[serde(default = "default_text_anim")]
    pub text_anim: String,
    #[serde(default = "default_camera_motion")]
    pub camera_motion: String,
    #[serde(default)]
    pub stat_value: String,
    #[serde(default)]
    pub stat_label: String,
    #[serde(default)]
    pub beat_words: Vec<String>,
    #[serde(default)]
    pub callouts: Vec<MotionCallout>,
    #[serde(default)]
    pub original_price: String,
    #[serde(default)]
    pub sale_price: String,
    #[serde(default)]
    pub discount_badge: String,
    #[serde(default)]
    pub marquee_text: String,
    #[serde(default)]
    pub items: Vec<MotionSlideItem>,
    #[serde(default)]
    pub rendered_video_path: Option<String>,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: Vec<String>,
    #[serde(default)]
    pub uploads: Vec<crate::shorts::ShortsUploadRecord>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanMotionRequest {
    pub topic: String,
    #[serde(default)]
    pub template_id: String,
    #[serde(default = "default_aspect")]
    pub aspect_ratio: String,
    #[serde(default = "default_duration")]
    pub duration_sec: u32,
    #[serde(default)]
    pub business_id: Option<String>,
    #[serde(default)]
    pub business_context: Option<BusinessContext>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub text_model: Option<String>,
    #[serde(default)]
    pub uploaded_image_paths: Vec<String>,
    #[serde(default)]
    pub audio_path: Option<String>,
    #[serde(default)]
    pub image_provider: Option<String>,
    #[serde(default)]
    pub image_model: Option<String>,
    #[serde(default)]
    pub recent_effect_history: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CliJsonEnvelope {
    response: Option<String>,
    status: Option<String>,
    error: Option<Value>,
}

pub fn list_motion_templates() -> Vec<MotionTemplateInfo> {
    vec![
        MotionTemplateInfo {
            id: "hero_reveal".to_string(),
            name: "히어로 등장".to_string(),
            ref_code: "#51".to_string(),
            badge: "제품·브랜드".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "회전 빛줄기·반짝이·사선 광택 스위프와 함께 대표 이미지와 헤드라인을 강렬하게 등장시킵니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "shorts_beat".to_string(),
            name: "비트 쇼츠 광고".to_string(),
            ref_code: "#54".to_string(),
            badge: "120BPM".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "30fps 기준 15프레임(120BPM) 박자에 맞춰 핵심 단어가 슬램 전환된 뒤 바운스 낙하로 시선을 잡습니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "feature_callout".to_string(),
            name: "특징 콜아웃".to_string(),
            ref_code: "#53".to_string(),
            badge: "설명·스펙".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "사진 위 3개 포인트에서 SVG 꺾은선 콜아웃과 펄스 링이 그려지며 핵심 장점을 깔끔하게 짚어줍니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "discount_promo".to_string(),
            name: "가격·할인 배지".to_string(),
            ref_code: "#55".to_string(),
            badge: "프로모션".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "무한 스크롤 띠·진자 카드·회전 별 할인 배지·기존가 취소선 후 새 가격이 팝인되는 특가 광고 템플릿입니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "product_carousel".to_string(),
            name: "라인업 캐러셀".to_string(),
            ref_code: "#52·#57".to_string(),
            badge: "다중 상품".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 8,
            description: "배경색이 부드럽게 전환되며 3D 원근 캐러셀과 바닥 반사 효과로 여러 메뉴·제품을 소개합니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "kinetic_story".to_string(),
            name: "키네틱 카드".to_string(),
            ref_code: "#45·#12".to_string(),
            badge: "이미지 불필요".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "3D 회전 글래스 카드와 형광펜 하이라이트 타이포그래피로 사진 없이도 세련된 영상을 완성합니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "split_showcase".to_string(),
            name: "스플릿 쇼케이스".to_string(),
            ref_code: "#51·#02".to_string(),
            badge: "분할 화면".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 5,
            description: "대각/수직 분할 레이아웃으로 한쪽엔 사진 줌, 반대쪽엔 에디토리얼 카피와 CTA를 대비시킵니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "stat_counter".to_string(),
            name: "숫자 카운터".to_string(),
            ref_code: "#09·#15".to_string(),
            badge: "지표·성과".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 5,
            description: "핵심 숫자 카운트업, SVG 원형 게이지 링, 막대 지표 애니메이션으로 성과·특장점을 각인시킵니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "magazine_editorial".to_string(),
            name: "매거진 에디토리얼".to_string(),
            ref_code: "#05b·#16".to_string(),
            badge: "룩북·감성".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "풀블리드 배경 사진 위 뷰파인더 십자선, 세로 인덱스, 거대 매거진 타이틀로 화보 감성을 만듭니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "polaroid_collage".to_string(),
            name: "폴라로이드 콜라주".to_string(),
            ref_code: "#45·#47".to_string(),
            badge: "다중 컷".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 6,
            description: "마스킹 테이프가 붙은 폴라로이드 카드 2~3장이 시간차로 겹쳐 떨어지며 감성적인 콜라주를 완성합니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "kinetic_marquee".to_string(),
            name: "키네틱 마키 월".to_string(),
            ref_code: "#54·#12".to_string(),
            badge: "타이포 벽".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 5,
            description: "서로 반대 방향으로 흐르는 솔리드·아웃라인 대형 타이포 월 위에 중앙 히어로 배지와 CTA를 띄웁니다.".to_string(),
        },
        MotionTemplateInfo {
            id: "spotlight_quote".to_string(),
            name: "스포트라이트 인용".to_string(),
            ref_code: "#41·#13".to_string(),
            badge: "후기·스토리".to_string(),
            recommended_aspect: "9:16".to_string(),
            default_duration: 5,
            description: "무대 스포트라이트 조명과 따옴표 인용 카드, 타이핑 모션, 반응 칩으로 후기나 핵심 문장을 강조합니다.".to_string(),
        },
    ]
}

fn normalize_template_id(raw: &str) -> String {
    match raw.trim() {
        "shorts_beat"
        | "feature_callout"
        | "discount_promo"
        | "product_carousel"
        | "kinetic_story"
        | "split_showcase"
        | "stat_counter"
        | "magazine_editorial"
        | "polaroid_collage"
        | "kinetic_marquee"
        | "spotlight_quote" => raw.trim().to_string(),
        _ => "hero_reveal".to_string(),
    }
}

fn normalize_transition(raw: &str) -> String {
    match raw.trim() {
        "fade" | "crossfade" => "crossfade".to_string(),
        "slide" | "whip_left" => "whip_left".to_string(),
        "whip_up" => "whip_up".to_string(),
        "zoom" | "zoom_through" => "zoom_through".to_string(),
        "iris_open"
        | "diagonal_wipe"
        | "shutter_split"
        | "glitch_cut"
        | "flash_burst"
        | "flip_3d"
        | "ribbon_sweep"
        | "cut" => raw.trim().to_string(),
        _ => "crossfade".to_string(),
    }
}

fn normalize_bg_fx(raw: &str) -> String {
    match raw.trim() {
        "aurora_mesh"
        | "starburst"
        | "cyber_grid"
        | "liquid_blobs"
        | "halftone_pop"
        | "speed_lines"
        | "diagonal_stripes"
        | "parallax_waves"
        | "minimal_editorial" => raw.trim().to_string(),
        _ => "auto".to_string(),
    }
}

fn normalize_overlay_fx(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        let key = item.trim();
        let valid = matches!(
            key,
            "sparkles"
                | "light_leak"
                | "confetti_burst"
                | "film_grain"
                | "glitch_rgb"
                | "scanlines"
                | "floating_marquee"
                | "neon_frame"
                | "pulse_rings"
                | "kinetic_bg_text"
                | "vignette_cinema"
                | "beat_flash"
        );
        if valid && !out.iter().any(|x| x == key) {
            out.push(key.to_string());
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

fn normalize_text_anim(raw: &str) -> String {
    match raw.trim() {
        "slam_impact"
        | "mask_reveal"
        | "wave_chars"
        | "typewriter"
        | "blur_focus"
        | "glitch_in"
        | "highlighter" => raw.trim().to_string(),
        _ => "spring_up".to_string(),
    }
}

fn normalize_camera_motion(raw: &str) -> String {
    match raw.trim() {
        "push_in"
        | "pull_out"
        | "pan_left"
        | "pan_right"
        | "handheld"
        | "tilt_3d"
        | "beat_zoom" => raw.trim().to_string(),
        _ => "none".to_string(),
    }
}

fn normalize_aspect(raw: &str) -> String {
    match raw.trim() {
        "16:9" | "1:1" => raw.trim().to_string(),
        _ => "9:16".to_string(),
    }
}

pub fn sanitize_motion_project(mut project: MotionProject) -> MotionProject {
    let now = now_epoch_ms();
    project.id = project.id.trim().to_string();
    if project.id.is_empty() {
        project.id = format!("motion_{}", now);
    }
    project.template_id = normalize_template_id(&project.template_id);
    project.aspect_ratio = normalize_aspect(&project.aspect_ratio);
    project.duration_sec = project.duration_sec.clamp(3, 30);
    project.fps = 30;
    project.bg_fx = normalize_bg_fx(&project.bg_fx);
    project.overlay_fx = normalize_overlay_fx(&project.overlay_fx);
    project.text_anim = normalize_text_anim(&project.text_anim);
    project.camera_motion = normalize_camera_motion(&project.camera_motion);
    for sc in &mut project.scenes {
        sc.effect_type = normalize_template_id(&sc.effect_type);
        sc.transition = normalize_transition(&sc.transition);
        sc.bg_fx = normalize_bg_fx(&sc.bg_fx);
        sc.overlay_fx = normalize_overlay_fx(&sc.overlay_fx);
        sc.text_anim = normalize_text_anim(&sc.text_anim);
        sc.camera_motion = normalize_camera_motion(&sc.camera_motion);
        sc.duration_sec = sc.duration_sec.clamp(1.0, 15.0);
    }
    project.title = project.title.trim().to_string();
    project.topic = project.topic.trim().to_string();
    if project.title.is_empty() {
        project.title = if !project.headline.trim().is_empty() {
            project.headline.trim().chars().take(40).collect()
        } else {
            "새 모션그래픽".to_string()
        };
    }
    project.business_id = project
        .business_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.hero_image_path = project
        .hero_image_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.rendered_video_path = project
        .rendered_video_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    project.caption = project.caption.trim().to_string();
    project.hashtags = project
        .hashtags
        .into_iter()
        .map(|h| h.trim().trim_start_matches('#').trim().to_string())
        .filter(|h| !h.is_empty())
        .take(20)
        .collect();
    if project.created_at == 0 {
        project.created_at = now;
    }
    project.updated_at = now;
    project
}

pub fn load_motion_projects_from(path: &Path) -> Result<Vec<MotionProject>, String> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("모션그래픽 목록 읽기 실패: {}", e))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items: Vec<MotionProject> = serde_json::from_str(&raw)
        .map_err(|e| format!("모션그래픽 목록 파싱 실패: {}", e))?;
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

pub fn save_motion_projects_to(path: &Path, items: &[MotionProject]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("모션그래픽 폴더 생성 실패: {}", e))?;
    }
    let bytes = serde_json::to_vec_pretty(items)
        .map_err(|e| format!("모션그래픽 저장 직렬화 실패: {}", e))?;
    std::fs::write(path, bytes).map_err(|e| format!("모션그래픽 목록 저장 실패: {}", e))
}

pub fn upsert_motion_project_in(
    path: &Path,
    project: MotionProject,
) -> Result<MotionProject, String> {
    let cleaned = sanitize_motion_project(project);
    let mut items = load_motion_projects_from(path)?;
    if let Some(existing) = items.iter_mut().find(|p| p.id == cleaned.id) {
        let preserved_created = existing.created_at;
        *existing = cleaned.clone();
        if preserved_created > 0 {
            existing.created_at = preserved_created;
        }
    } else {
        items.push(cleaned.clone());
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_motion_projects_to(path, &items)?;
    Ok(cleaned)
}

pub fn delete_motion_project_in(
    path: &Path,
    videos_root: &Path,
    id: &str,
) -> Result<Vec<MotionProject>, String> {
    let mut items = load_motion_projects_from(path)?;
    items.retain(|p| p.id != id);
    save_motion_projects_to(path, &items)?;
    let safe_dir = videos_root.join(crate::business::sanitize_business_id(id));
    if safe_dir.exists() {
        let _ = std::fs::remove_dir_all(&safe_dir);
    }
    Ok(items)
}

pub fn build_motion_plan_prompt(req: &PlanMotionRequest) -> String {
    let ratio = normalize_aspect(&req.aspect_ratio);
    let dur = req.duration_sec.clamp(4, 30);
    let uploaded_cnt = req.uploaded_image_paths.len();
    let has_audio = req
        .audio_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some();

    let art_presets: &[(&str, &str, &str, &str, &str)] = &[
        ("Editorial Cream", "#F5F0E6", "#E7DEC8", "#D95D39", "#1C1917"),
        ("Electric Cyber", "#120A2E", "#070312", "#00F5D4", "#FFFFFF"),
        ("Swiss Poster", "#111111", "#000000", "#FF3B30", "#FFFFFF"),
        ("Warm Botanical", "#1B4332", "#081C15", "#D8F3DC", "#FFFFFF"),
        ("Pop Tangerine", "#FFF3E2", "#FFE0B5", "#FF5400", "#1E1B18"),
        ("Royal Cobalt", "#1D3557", "#0D1B2A", "#E63946", "#F8FAFC"),
        ("Retro Y2K Violet", "#2E1065", "#0F0728", "#F472B6", "#FFFFFF"),
        ("Champagne Luxury", "#272420", "#12100E", "#E5C185", "#FAF7F2"),
        ("Ocean Mint", "#0B3954", "#061A2B", "#2EC4B6", "#FFFFFF"),
        ("Pastel Lavender", "#F3E8FF", "#E9D5FF", "#7C3AED", "#1E1B4B"),
    ];
    let topic_hash = req
        .topic
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    let seed_idx = (topic_hash.wrapping_add(now_epoch_ms() as usize)) % art_presets.len();
    let (mood_name, p_col, s_col, a_col, t_col) = art_presets[seed_idx];

    let mut prompt = format!(
        "당신은 Remotion 기반 모션그래픽 크리에이티브 디렉터입니다.\n\
         단조롭게 컷당 효과 1개씩만 나열하지 마세요. 각 컷마다 **배경 FX(`bg_fx`) + 메인 씬(`effect_type`) + 중첩 오버레이 1~3개(`overlay_fx`) + 텍스트 모션(`text_anim`) + 카메라 모션(`camera_motion`)**을 겹쳐서 입체적이고 창의적인 멀티레이어 모션그래픽을 설계하고, 컷과 컷 사이에도 역동적인 전환(`transition`)을 배치하세요.\n\n\
         [추천 아트 디렉션 시드] {mood_name} (`{p_col}` / `{s_col}` / `{a_col}` / `{t_col}`) — 주제에 더 어울리는 다른 강렬한 팔레트도 자유롭게 변형하세요.\n\n\
         [메인 씬 아키타입 (effect_type, 12종)]\n\
         - `hero_reveal`: 회전 빛줄기·광택 스위프 제품/브랜드 등장\n\
         - `shorts_beat`: 120BPM(15f) 박자 단어 슬램 오프닝\n\
         - `feature_callout`: 사진 위 3포인트 SVG 꺾은선 콜아웃\n\
         - `discount_promo`: 무한 스크롤 띠·별 할인 배지·취소선 가격 (**할인/가격/특가 주제일 때만 사용**)\n\
         - `product_carousel`: 3D 원근 캐러셀 다중 라인업\n\
         - `kinetic_story`: 3D 회전 글래스 카드 + 형광펜 타이포\n\
         - `split_showcase`: 대각/수직 분할 화면 (사진 줌 + 에디토리얼 카피)\n\
         - `stat_counter`: 대형 숫자 카운트업 + 원형 SVG 게이지 + 막대 지표 (`stat_value`, `stat_label` 필수)\n\
         - `magazine_editorial`: 풀블리드 배경 사진 + 뷰파인더 십자선 + 거대 매거진 타이틀\n\
         - `polaroid_collage`: 마스킹 테이프 붙은 폴라로이드 카드 시간차 콜라주\n\
         - `kinetic_marquee`: 반대 방향으로 흐르는 솔리드·아웃라인 대형 타이포 월\n\
         - `spotlight_quote`: 무대 스포트라이트 + 따옴표 인용/후기 카드 + 반응 칩\n\n\
         [배경 모션 레이어 (bg_fx, 10종)]\n\
         - `auto` | `aurora_mesh` | `starburst` | `cyber_grid` | `liquid_blobs` | `halftone_pop` | `speed_lines` | `diagonal_stripes` | `parallax_waves` | `minimal_editorial`\n\n\
         [중첩 오버레이 레이어 (overlay_fx, 0~3개 동시 중첩)]\n\
         - `sparkles` | `light_leak` | `confetti_burst` | `film_grain` | `glitch_rgb` | `scanlines` | `floating_marquee` | `neon_frame` | `pulse_rings` | `kinetic_bg_text` | `vignette_cinema` | `beat_flash`\n\n\
         [컷 사이 전환 효과 (transition, 12종 — 이전 씬에서 현재 씬으로 들어올 때 겹침 재생)]\n\
         - `whip_left` | `whip_up` | `zoom_through` | `iris_open` | `diagonal_wipe` | `shutter_split` | `glitch_cut` | `flash_burst` | `flip_3d` | `ribbon_sweep` | `crossfade` | `cut`\n\n\
         [텍스트 애니메이션 (text_anim, 8종)]\n\
         - `spring_up` | `slam_impact` | `mask_reveal` | `wave_chars` | `typewriter` | `blur_focus` | `glitch_in` | `highlighter`\n\n\
         [카메라 모션 (camera_motion, 8종)]\n\
         - `none` | `push_in` | `pull_out` | `pan_left` | `pan_right` | `handheld` | `tilt_3d` | `beat_zoom`\n\n\
         [창의적 설계 & 중복 방지 원칙]\n\
         - 2~5개 씬으로 구성하고, 모든 `scenes[].duration_sec`의 합이 목표 **{dur}초** 근처가 되게 배분하세요.\n\
         - **모든 씬마다** 서로 다른 `effect_type`을 조합하고, `overlay_fx`는 1~3개를 과감하게 겹치세요(단, 가독성을 해치지 않게 조절).\n\
         - **모든 컷 경계(씬 2 이후)**에는 서로 다른 역동적 `transition`(`whip_left`, `whip_up`, `zoom_through`, `iris_open`, `diagonal_wipe`, `shutter_split`, `glitch_cut`, `flash_burst`, `flip_3d`, `ribbon_sweep`)을 사용하고, 같은 전환을 연속으로 쓰지 마세요.\n\
         - 매번 `shorts_beat -> hero_reveal -> discount_promo` 패턴으로만 생성하지 마세요! `split_showcase`, `magazine_editorial`, `polaroid_collage`, `stat_counter`, `kinetic_marquee`, `spotlight_quote`를 적극 활용하세요.\n\
         - `needed_images`에 필요한 이미지 슬롯(1~3개)을 한국어 설명(`description`)과 영문 `image_prompt`(텍스트·워터마크 금지)로 정의하세요.\n\n\
         [입력 정보]\n\
         - 주제/프롬프트: {topic}\n\
         - 비율: {ratio} / 목표 총 길이: {dur}초\n\
         - 사용자 첨부 이미지 수: {uploaded_cnt}장\n\
         - 사용자 첨부 오디오: {audio_txt}\n",
        mood_name = mood_name,
        p_col = p_col,
        s_col = s_col,
        a_col = a_col,
        t_col = t_col,
        ratio = ratio,
        dur = dur,
        topic = req.topic.trim(),
        uploaded_cnt = uploaded_cnt,
        audio_txt = if has_audio { "있음 (리듬감 있는 전환·배경음 싱크)" } else { "없음" },
    );

    if !req.recent_effect_history.is_empty() {
        prompt.push_str(&format!(
            "- **최근 사용 이력 (중복 회피 대상)**: {} — 이번 영상에서는 위와 다른 `effect_type` 조합, 다른 `transition`, 다른 컬러 팔레트를 우선 선택하세요!\n",
            req.recent_effect_history.join(", ")
        ));
    }

    if let Some(inst) = req.instructions.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        prompt.push_str(&format!("- 추가 지시: {}\n", inst));
    }

    if let Some(biz) = req.business_context.as_ref() {
        prompt.push_str(&format!(
            "\n[연동 업체정보]\n- 상호: {}\n- 업종: {}\n- 소개: {}\n",
            biz.name.trim(),
            biz.category.trim(),
            biz.description.trim().chars().take(400).collect::<String>()
        ));
    }

    prompt.push_str(&format!(
        "\n아래 JSON 스키마로만 응답하세요(코드펜스 외 다른 설명 금지):\n\
        {{\n\
          \"title\": \"프로젝트 이름\",\n\
          \"ai_rationale\": \"왜 이 레이어 조합·전환·팔레트를 선택했는지 한 줄 설명\",\n\
          \"eyebrow\": \"상단 짧은 배지\",\n\
          \"headline\": \"대표 헤드라인\",\n\
          \"subheadline\": \"서브 카피\",\n\
          \"cta_text\": \"하단 CTA 문구\",\n\
          \"brand_name\": \"브랜드명\",\n\
          \"disclaimer\": \"\",\n\
          \"primary_color\": \"{p_col}\",\n\
          \"secondary_color\": \"{s_col}\",\n\
          \"accent_color\": \"{a_col}\",\n\
          \"text_color\": \"{t_col}\",\n\
          \"bg_fx\": \"aurora_mesh\",\n\
          \"overlay_fx\": [\"light_leak\", \"film_grain\"],\n\
          \"text_anim\": \"mask_reveal\",\n\
          \"camera_motion\": \"push_in\",\n\
          \"needed_images\": [\n\
            {{\"id\": \"img_1\", \"label\": \"대표 이미지\", \"description\": \"배경이 깔끔한 대표 사진\", \"image_prompt\": \"Editorial studio photography, dramatic lighting, no text, no watermark\"}}\n\
          ],\n\
          \"scenes\": [\n\
            {{\n\
              \"id\": \"sc_1\",\n\
              \"effect_type\": \"<12종 중 주제에 맞는 씬 아키타입>\",\n\
              \"duration_sec\": 3.0,\n\
              \"transition\": \"<12종 중 전환>\",\n\
              \"bg_fx\": \"<10종 중 배경 모션>\",\n\
              \"overlay_fx\": [\"<오버레이1>\", \"<오버레이2>\"],\n\
              \"text_anim\": \"<8종 중 텍스트 모션>\",\n\
              \"camera_motion\": \"<8종 중 카메라 모션>\",\n\
              \"stat_value\": \"\",\n\
              \"stat_label\": \"\",\n\
              \"eyebrow\": \"BADGE\",\n\
              \"headline\": \"핵심 한 줄\",\n\
              \"subheadline\": \"\",\n\
              \"cta_text\": \"\",\n\
              \"image_slot_id\": \"img_1\",\n\
              \"beat_words\": [\"키워드1\", \"키워드2\", \"키워드3\"],\n\
              \"callouts\": [],\n\
              \"original_price\": \"\",\n\
              \"sale_price\": \"\",\n\
              \"discount_badge\": \"\",\n\
              \"marquee_text\": \"\",\n\
              \"items\": []\n\
            }}\n\
          ]\n\
        }}",
        p_col = p_col,
        s_col = s_col,
        a_col = a_col,
        t_col = t_col,
    ));
    prompt
}

fn unwrap_cli_json_response(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if let Ok(env) = serde_json::from_str::<CliJsonEnvelope>(trimmed) {
        if let Some(status) = env.status.as_deref() {
            if status.eq_ignore_ascii_case("ERROR") {
                return Err(format!("AI_CLI_ERROR|{:?}", env.error));
            }
        }
        if let Some(resp) = env.response {
            return Ok(resp);
        }
    }
    Ok(trimmed.to_string())
}

fn extract_json_block(raw: &str) -> Option<String> {
    let s = raw.trim();
    if let Some(start) = s.find("```json") {
        let rest = &s[start + 7..];
        if let Some(end) = rest.find("```") {
            return Some(rest[..end].trim().to_string());
        }
    }
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    if end >= start {
        Some(s[start..=end].to_string())
    } else {
        None
    }
}

fn parse_callouts(v: Option<&Value>) -> Vec<MotionCallout> {
    v.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    let label = c.get("label").and_then(Value::as_str)?.trim().to_string();
                    if label.is_empty() {
                        return None;
                    }
                    Some(MotionCallout {
                        label,
                        detail: c.get("detail").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                        x_pct: c.get("x_pct").and_then(Value::as_f64).unwrap_or(50.0).clamp(15.0, 85.0),
                        y_pct: c.get("y_pct").and_then(Value::as_f64).unwrap_or(50.0).clamp(22.0, 78.0),
                    })
                })
                .take(3)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_items(v: Option<&Value>) -> Vec<MotionSlideItem> {
    v.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|it| {
                    let name = it.get("name").and_then(Value::as_str)?.trim().to_string();
                    if name.is_empty() {
                        return None;
                    }
                    Some(MotionSlideItem {
                        name,
                        tag: it.get("tag").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                        price: it.get("price").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                        bg_color: it.get("bg_color").and_then(Value::as_str).unwrap_or("#1E293B").trim().to_string(),
                        image_path: None,
                    })
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_str_vec(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .take(6)
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_motion_plan_json(raw: &str, req: &PlanMotionRequest) -> Result<MotionProject, String> {
    let inner = unwrap_cli_json_response(raw)?;
    let json_text = extract_json_block(&inner).unwrap_or_else(|| inner.trim().to_string());
    let val: Value = serde_json::from_str(&json_text)
        .map_err(|e| format!("PARSE_ERROR|AI 모션 기획 JSON 파싱 실패: {}|{}", e, inner.chars().take(300).collect::<String>()))?;

    let str_field = |k: &str, fallback: &str| -> String {
        val.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_string()
    };

    let primary_color = str_field("primary_color", "#1E293B");
    let secondary_color = str_field("secondary_color", "#0F172A");
    let accent_color = str_field("accent_color", "#F59E0B");
    let text_color = str_field("text_color", "#FFFFFF");
    let headline = str_field("headline", &req.topic.chars().take(20).collect::<String>());
    let subheadline = str_field("subheadline", "");
    let eyebrow = str_field("eyebrow", "MOTION GRAPHICS");
    let cta_text = str_field("cta_text", "자세히 보기");
    let beat_words_top = {
        let bw = parse_str_vec(val.get("beat_words"));
        if bw.is_empty() {
            vec!["오늘".to_string(), "기분".to_string(), "리프레시".to_string()]
        } else {
            bw
        }
    };
    let callouts_top = parse_callouts(val.get("callouts"));
    let items_top = parse_items(val.get("items"));
    let bg_fx_top = normalize_bg_fx(&str_field("bg_fx", "auto"));
    let overlay_fx_top = normalize_overlay_fx(&parse_str_vec(val.get("overlay_fx")));
    let text_anim_top = normalize_text_anim(&str_field("text_anim", "spring_up"));
    let camera_motion_top = normalize_camera_motion(&str_field("camera_motion", "push_in"));
    let stat_value_top = str_field("stat_value", "");
    let stat_label_top = str_field("stat_label", "");

    let mut needed_images: Vec<MotionImageSlot> = val
        .get("needed_images")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(idx, s)| MotionImageSlot {
                    id: s
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("img_{}", idx + 1)),
                    label: s
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or("필요 이미지")
                        .trim()
                        .to_string(),
                    description: s
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    image_prompt: s
                        .get("image_prompt")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    assigned_path: None,
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default();

    // Auto-assign uploaded images in order onto needed_images slots
    for (idx, path) in req
        .uploaded_image_paths
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .enumerate()
    {
        if let Some(slot) = needed_images.get_mut(idx) {
            slot.assigned_path = Some(path.to_string());
        } else if needed_images.len() < 4 {
            needed_images.push(MotionImageSlot {
                id: format!("img_{}", idx + 1),
                label: format!("첨부 이미지 {}", idx + 1),
                description: "사용자가 첨부한 이미지".to_string(),
                image_prompt: String::new(),
                assigned_path: Some(path.to_string()),
            });
        }
    }

    let slot_path_map: std::collections::HashMap<String, String> = needed_images
        .iter()
        .filter_map(|s| s.assigned_path.clone().map(|p| (s.id.clone(), p)))
        .collect();

    let mut scenes: Vec<MotionScene> = val
        .get("scenes")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .enumerate()
                .map(|(i, s)| {
                    let s_str = |k: &str, fb: &str| -> String {
                        s.get(k)
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|x| !x.is_empty())
                            .unwrap_or(fb)
                            .to_string()
                    };
                    let slot_id = s
                        .get("image_slot_id")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(str::to_string);
                    let hero_img = slot_id
                        .as_ref()
                        .and_then(|id| slot_path_map.get(id).cloned())
                        .or_else(|| req.uploaded_image_paths.first().cloned());
                    let transition = normalize_transition(&s_str("transition", "crossfade"));
                    let bw = parse_str_vec(s.get("beat_words"));
                    let ov = normalize_overlay_fx(&parse_str_vec(s.get("overlay_fx")));
                    MotionScene {
                        id: s_str("id", &format!("sc_{}", i + 1)),
                        effect_type: normalize_template_id(&s_str("effect_type", "hero_reveal")),
                        duration_sec: s.get("duration_sec").and_then(Value::as_f64).unwrap_or(3.0).clamp(1.0, 15.0),
                        transition,
                        bg_fx: normalize_bg_fx(&s_str("bg_fx", &bg_fx_top)),
                        overlay_fx: if s.get("overlay_fx").is_some() { ov } else { overlay_fx_top.clone() },
                        text_anim: normalize_text_anim(&s_str("text_anim", &text_anim_top)),
                        camera_motion: normalize_camera_motion(&s_str("camera_motion", &camera_motion_top)),
                        stat_value: s_str("stat_value", ""),
                        stat_label: s_str("stat_label", ""),
                        eyebrow: s_str("eyebrow", &eyebrow),
                        headline: s_str("headline", &headline),
                        subheadline: s_str("subheadline", ""),
                        cta_text: s_str("cta_text", ""),
                        primary_color: s_str("primary_color", &primary_color),
                        secondary_color: s_str("secondary_color", &secondary_color),
                        accent_color: s_str("accent_color", &accent_color),
                        text_color: s_str("text_color", &text_color),
                        image_slot_id: slot_id,
                        hero_image_path: hero_img,
                        beat_words: if bw.is_empty() { beat_words_top.clone() } else { bw },
                        callouts: parse_callouts(s.get("callouts")),
                        original_price: s_str("original_price", ""),
                        sale_price: s_str("sale_price", ""),
                        discount_badge: s_str("discount_badge", ""),
                        marquee_text: s_str("marquee_text", ""),
                        items: parse_items(s.get("items")),
                    }
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default();

    let first_template = scenes
        .first()
        .map(|s| s.effect_type.clone())
        .unwrap_or_else(|| normalize_template_id(&req.template_id));

    if scenes.is_empty() {
        let half = (req.duration_sec.clamp(4, 30) as f64) / 2.0;
        scenes.push(MotionScene {
            id: "sc_1".to_string(),
            effect_type: first_template.clone(),
            duration_sec: half,
            transition: "crossfade".to_string(),
            bg_fx: "aurora_mesh".to_string(),
            overlay_fx: vec!["light_leak".to_string(), "sparkles".to_string()],
            text_anim: "mask_reveal".to_string(),
            camera_motion: "push_in".to_string(),
            stat_value: String::new(),
            stat_label: String::new(),
            eyebrow: eyebrow.clone(),
            headline: headline.clone(),
            subheadline: subheadline.clone(),
            cta_text: String::new(),
            primary_color: primary_color.clone(),
            secondary_color: secondary_color.clone(),
            accent_color: accent_color.clone(),
            text_color: text_color.clone(),
            image_slot_id: needed_images.first().map(|s| s.id.clone()),
            hero_image_path: req.uploaded_image_paths.first().cloned(),
            beat_words: beat_words_top.clone(),
            callouts: callouts_top.clone(),
            original_price: str_field("original_price", ""),
            sale_price: str_field("sale_price", ""),
            discount_badge: str_field("discount_badge", "SPECIAL"),
            marquee_text: str_field("marquee_text", "MOTION GRAPHICS"),
            items: items_top.clone(),
        });
        scenes.push(MotionScene {
            id: "sc_2".to_string(),
            effect_type: "magazine_editorial".to_string(),
            duration_sec: half,
            transition: "diagonal_wipe".to_string(),
            bg_fx: "cyber_grid".to_string(),
            overlay_fx: vec!["film_grain".to_string(), "kinetic_bg_text".to_string()],
            text_anim: "slam_impact".to_string(),
            camera_motion: "pull_out".to_string(),
            stat_value: String::new(),
            stat_label: String::new(),
            eyebrow: eyebrow.clone(),
            headline: headline.clone(),
            subheadline: subheadline.clone(),
            cta_text: cta_text.clone(),
            primary_color: primary_color.clone(),
            secondary_color: secondary_color.clone(),
            accent_color: accent_color.clone(),
            text_color: text_color.clone(),
            image_slot_id: None,
            hero_image_path: None,
            beat_words: beat_words_top.clone(),
            callouts: Vec::new(),
            original_price: String::new(),
            sale_price: String::new(),
            discount_badge: String::new(),
            marquee_text: String::new(),
            items: Vec::new(),
        });
    }

    let default_brand = req
        .business_context
        .as_ref()
        .map(|b| b.name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("MY BRAND");

    let total_dur: u32 = scenes
        .iter()
        .map(|s| s.duration_sec)
        .sum::<f64>()
        .round()
        .clamp(3.0, 30.0) as u32;

    let now = now_epoch_ms();
    Ok(sanitize_motion_project(MotionProject {
        id: format!("motion_{}", now),
        title: str_field("title", &headline),
        topic: req.topic.trim().to_string(),
        template_id: first_template,
        aspect_ratio: req.aspect_ratio.clone(),
        duration_sec: total_dur,
        fps: 30,
        business_id: req.business_id.clone(),
        headline,
        subheadline,
        eyebrow,
        cta_text,
        brand_name: str_field("brand_name", default_brand),
        disclaimer: str_field("disclaimer", ""),
        primary_color,
        secondary_color,
        accent_color,
        text_color,
        hero_image_path: req.uploaded_image_paths.first().cloned(),
        audio_path: req.audio_path.clone(),
        audio_volume: 1.0,
        ai_rationale: str_field("ai_rationale", ""),
        image_provider: req.image_provider.clone(),
        image_model: req.image_model.clone(),
        needed_images,
        scenes,
        bg_fx: bg_fx_top,
        overlay_fx: overlay_fx_top,
        text_anim: text_anim_top,
        camera_motion: camera_motion_top,
        stat_value: stat_value_top,
        stat_label: stat_label_top,
        beat_words: beat_words_top,
        callouts: callouts_top,
        original_price: str_field("original_price", ""),
        sale_price: str_field("sale_price", ""),
        discount_badge: str_field("discount_badge", "SPECIAL"),
        marquee_text: str_field("marquee_text", "MOTION GRAPHICS"),
        items: items_top,
        rendered_video_path: None,
        caption: String::new(),
        hashtags: Vec::new(),
        uploads: Vec::new(),
        created_at: now,
        updated_at: now,
    }))
}

pub async fn generate_motion_slot_image(
    project: &MotionProject,
    slot_id: Option<&str>,
    provider: &str,
    model: Option<&str>,
    settings: &ImageSettings,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<MotionProject, String> {
    let mut updated = sanitize_motion_project(project.clone());
    let targets: Vec<usize> = match slot_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(sid) => updated
            .needed_images
            .iter()
            .enumerate()
            .filter(|(_, s)| s.id == sid)
            .map(|(i, _)| i)
            .collect(),
        None => updated
            .needed_images
            .iter()
            .enumerate()
            .filter(|(_, s)| s.assigned_path.as_deref().map(str::trim).unwrap_or("").is_empty())
            .map(|(i, _)| i)
            .collect(),
    };
    if targets.is_empty() {
        return Err("INVALID_INPUT|생성할 이미지 슬롯이 없습니다.".to_string());
    }
    let (w, h) = match updated.aspect_ratio.as_str() {
        "16:9" => (1280u32, 720u32),
        "1:1" => (1024u32, 1024u32),
        _ => (720u32, 1280u32),
    };
    let prompts: Vec<ImagePromptInput> = targets
        .iter()
        .map(|&idx| {
            let slot = &updated.needed_images[idx];
            let raw_prompt = if !slot.image_prompt.trim().is_empty() {
                slot.image_prompt.trim().to_string()
            } else {
                format!(
                    "Clean high-end commercial photography for {}, {}, no text, no watermark",
                    updated.topic, slot.label
                )
            };
            ImagePromptInput {
                index: idx,
                prompt: raw_prompt,
                caption: slot.label.clone(),
                ref_image_path: None,
                extra_ref_paths: Vec::new(),
                aspect_ratio: Some(updated.aspect_ratio.clone()),
                width: Some(w),
                height: Some(h),
            }
        })
        .collect();

    let save_dir = env_check::motion_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&save_dir)
        .map_err(|e| format!("이미지 저장 폴더 생성 실패: {}", e))?;

    on_progress(&format!("필요 이미지 {}장 생성 중 ({})...", prompts.len(), provider));
    let results = image_gen::generate_images_batch_into(
        &save_dir,
        "slot",
        provider,
        model,
        &prompts,
        settings,
        on_progress,
    )
    .await?;

    for res in results {
        if let Some(slot) = updated.needed_images.get_mut(res.index) {
            let sid = slot.id.clone();
            slot.assigned_path = Some(res.path.clone());
            for sc in &mut updated.scenes {
                if sc.image_slot_id.as_deref() == Some(&sid) {
                    sc.hero_image_path = Some(res.path.clone());
                }
            }
            if updated.hero_image_path.is_none() {
                updated.hero_image_path = Some(res.path);
            }
        }
    }
    updated.image_provider = Some(provider.to_string());
    updated.image_model = model.map(str::to_string);
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

pub async fn plan_motion_project(
    agy_path: &str,
    req: &PlanMotionRequest,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<MotionProject, String> {
    if req.topic.trim().is_empty() {
        return Err("INVALID_INPUT|모션그래픽 주제를 입력해 주세요.".to_string());
    }
    on_progress("AI가 프롬프트를 분석해 모션그래픽 효과 조합을 설계하는 중...");
    let prompt = build_motion_plan_prompt(req);
    let raw = crate::gemini::run_ai_prompt(
        agy_path,
        &prompt,
        req.text_model.as_deref(),
        &std::env::temp_dir(),
        140,
        "TIMEOUT|AI 모션 기획 응답 시간이 초과되었습니다 (140초).",
        false,
    )
    .await?;
    parse_motion_plan_json(&raw, req)
}

pub async fn render_motion_project(
    project: &MotionProject,
    chrome_path: Option<&str>,
    on_progress: &(dyn Fn(&str) + Send + Sync),
) -> Result<MotionProject, String> {
    let mut updated = sanitize_motion_project(project.clone());
    let node_bin = ensure_node_bin(on_progress).await?;
    let (render_script, work_root) = ensure_remotion_runtime(&node_bin, on_progress).await?;

    let project_dir = env_check::motion_videos_dir()
        .join(crate::business::sanitize_business_id(&updated.id));
    std::fs::create_dir_all(&project_dir)
        .map_err(|e| format!("모션그래픽 출력 폴더 생성 실패: {}", e))?;

    let stamp = now_epoch_ms();
    let out_file: PathBuf = project_dir.join(format!("combo_{}_{}.mp4", updated.template_id, stamp));
    let spec_file = project_dir.join(format!("motion_spec_{}.json", stamp));
    let cache_dir = env_check::app_data_dir().join("remotion-cache");

    let slot_paths: std::collections::HashMap<String, String> = updated
        .needed_images
        .iter()
        .filter_map(|s| s.assigned_path.clone().map(|p| (s.id.clone(), p)))
        .collect();

    let items_json: Vec<Value> = updated
        .items
        .iter()
        .map(|it| {
            json!({
                "name": it.name,
                "tag": it.tag,
                "price": it.price,
                "bg_color": it.bg_color,
                "imagePath": it.image_path.clone().unwrap_or_default(),
            })
        })
        .collect();

    let scenes_json: Vec<Value> = updated
        .scenes
        .iter()
        .map(|sc| {
            let resolved_hero = sc
                .hero_image_path
                .clone()
                .or_else(|| sc.image_slot_id.as_ref().and_then(|id| slot_paths.get(id).cloned()))
                .or_else(|| updated.hero_image_path.clone())
                .unwrap_or_default();
            let sc_items: Vec<Value> = sc
                .items
                .iter()
                .map(|it| {
                    json!({
                        "name": it.name,
                        "tag": it.tag,
                        "price": it.price,
                        "bg_color": it.bg_color,
                        "imagePath": it.image_path.clone().unwrap_or_default(),
                    })
                })
                .collect();
            json!({
                "id": sc.id,
                "effectType": sc.effect_type,
                "durationSec": sc.duration_sec,
                "transition": sc.transition,
                "bgFx": sc.bg_fx,
                "overlayFx": sc.overlay_fx,
                "textAnim": sc.text_anim,
                "cameraMotion": sc.camera_motion,
                "statValue": sc.stat_value,
                "statLabel": sc.stat_label,
                "eyebrow": sc.eyebrow,
                "headline": sc.headline,
                "subheadline": sc.subheadline,
                "ctaText": sc.cta_text,
                "primaryColor": sc.primary_color,
                "secondaryColor": sc.secondary_color,
                "accentColor": sc.accent_color,
                "textColor": sc.text_color,
                "heroImagePath": resolved_hero,
                "beatWords": sc.beat_words,
                "callouts": sc.callouts,
                "originalPrice": sc.original_price,
                "salePrice": sc.sale_price,
                "discountBadge": sc.discount_badge,
                "marqueeText": sc.marquee_text,
                "items": sc_items,
            })
        })
        .collect();

    let spec = json!({
        "templateId": updated.template_id,
        "aspectRatio": updated.aspect_ratio,
        "durationSec": updated.duration_sec,
        "fps": updated.fps,
        "headline": updated.headline,
        "subheadline": updated.subheadline,
        "eyebrow": updated.eyebrow,
        "ctaText": updated.cta_text,
        "brandName": updated.brand_name,
        "disclaimer": updated.disclaimer,
        "primaryColor": updated.primary_color,
        "secondaryColor": updated.secondary_color,
        "accentColor": updated.accent_color,
        "textColor": updated.text_color,
        "heroImagePath": updated.hero_image_path.clone().unwrap_or_default(),
        "audioPath": updated.audio_path.clone().unwrap_or_default(),
        "audioVolume": updated.audio_volume,
        "bgFx": updated.bg_fx,
        "overlayFx": updated.overlay_fx,
        "textAnim": updated.text_anim,
        "cameraMotion": updated.camera_motion,
        "statValue": updated.stat_value,
        "statLabel": updated.stat_label,
        "beatWords": updated.beat_words,
        "callouts": updated.callouts,
        "originalPrice": updated.original_price,
        "salePrice": updated.sale_price,
        "discountBadge": updated.discount_badge,
        "marqueeText": updated.marquee_text,
        "items": items_json,
        "scenes": scenes_json,
    });
    let spec_bytes = serde_json::to_vec_pretty(&spec)
        .map_err(|e| format!("모션그래픽 설정 직렬화 실패: {}", e))?;
    std::fs::write(&spec_file, spec_bytes)
        .map_err(|e| format!("모션그래픽 스펙 저장 실패: {}", e))?;

    on_progress("리모션 모션그래픽 렌더러 시작 중...");

    use tokio::io::{AsyncBufReadExt, BufReader};
    let mut cmd = tokio::process::Command::new(&node_bin);
    cmd.arg(&render_script)
        .arg("--composition")
        .arg("MotionStudio")
        .arg("--spec")
        .arg(&spec_file)
        .arg("--out")
        .arg(&out_file)
        .arg("--cache-dir")
        .arg(&cache_dir)
        .current_dir(&work_root)
        .env("PATH", env_check::augmented_path_for_bin(Some(&node_bin)))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    if let Some(cp) = chrome_path.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--browser").arg(cp);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("리모션 프로세스 실행 실패: {}", e))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stderr_handle = tokio::spawn(async move {
        let mut s = String::new();
        if let Some(se) = stderr {
            let mut reader = BufReader::new(se).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if s.len() < 4000 {
                    s.push_str(&line);
                    s.push('\n');
                }
            }
        }
        s
    });

    if let Some(so) = stdout {
        let mut reader = BufReader::new(so).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if let Some(rest) = line.strip_prefix("PROGRESS:") {
                let msg = rest.split_once(':').map(|(_, m)| m).unwrap_or(rest);
                on_progress(msg.trim());
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("리모션 프로세스 대기 실패: {}", e))?;
    let stderr_buf = stderr_handle.await.unwrap_or_default();
    let _ = std::fs::remove_file(&spec_file);

    if !status.success() || !out_file.is_file() {
        return Err(format!(
            "REMOTION_ERROR|모션그래픽 렌더링에 실패했습니다.|{}",
            stderr_buf.trim().chars().take(600).collect::<String>()
        ));
    }

    updated.rendered_video_path = Some(out_file.to_string_lossy().to_string());
    updated.updated_at = now_epoch_ms();
    Ok(updated)
}

pub fn read_remotion_guide() -> Result<(String, String), String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(root) = manifest.parent() {
        candidates.push(root.join("docs").join("remotion-motion-guide.md"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("docs").join("remotion-motion-guide.md"));
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(6) {
            candidates.push(anc.join("docs").join("remotion-motion-guide.md"));
        }
    }
    for c in candidates {
        if c.is_file() {
            let content = std::fs::read_to_string(&c)
                .map_err(|e| format!("가이드 파일 읽기 실패: {}", e))?;
            return Ok((c.to_string_lossy().to_string(), content));
        }
    }
    Err("docs/remotion-motion-guide.md 파일을 찾을 수 없습니다.".to_string())
}

pub fn format_motion_caption_with_hashtags(project: &MotionProject) -> String {
    let body = if !project.caption.trim().is_empty() {
        project.caption.trim()
    } else if !project.headline.trim().is_empty() {
        project.headline.trim()
    } else {
        project.title.trim()
    };
    let tags: Vec<String> = project
        .hashtags
        .iter()
        .map(|h| h.trim().trim_start_matches('#').trim())
        .filter(|h| !h.is_empty())
        .map(|h| format!("#{}", h.replace(' ', "")))
        .collect();
    match (body.is_empty(), tags.is_empty()) {
        (true, true) => project.title.trim().to_string(),
        (false, true) => body.to_string(),
        (true, false) => tags.join(" "),
        (false, false) => format!("{}\n\n{}", body, tags.join(" ")),
    }
}

pub fn record_motion_upload_in(
    path: &Path,
    project_id: &str,
    mut record: crate::shorts::ShortsUploadRecord,
) -> Result<MotionProject, String> {
    let mut items = load_motion_projects_from(path)?;
    let Some(target) = items.iter_mut().find(|p| p.id == project_id.trim()) else {
        return Err("모션그래픽 프로젝트를 찾을 수 없습니다.".to_string());
    };
    record.platform = record.platform.trim().to_ascii_lowercase();
    if record.uploaded_at == 0 {
        record.uploaded_at = now_epoch_ms() as i64;
    }
    target.uploads.push(record);
    target.updated_at = now_epoch_ms();
    let updated = target.clone();
    save_motion_projects_to(path, &items)?;
    Ok(updated)
}

pub fn export_motion_video_to(project: &MotionProject, dest_dir: &Path) -> Result<String, String> {
    let src_str = project
        .rendered_video_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "INVALID_INPUT|먼저 리모션 MP4 렌더링을 완료해 주세요.".to_string())?;
    let src = Path::new(src_str);
    if !src.is_file() {
        return Err(format!("렌더링된 MP4 파일을 찾을 수 없습니다: {}", src.display()));
    }
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("내보내기 폴더 생성 실패: {}", e))?;
    let safe_title: String = project
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || ('가'..='힣').contains(&c) || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let prefix = if safe_title.trim_matches('_').is_empty() {
        "motion".to_string()
    } else {
        safe_title.trim_matches('_').to_string()
    };
    let target = dest_dir.join(format!("{}_{}.mp4", prefix, project.template_id));
    std::fs::copy(src, &target).map_err(|e| format!("MP4 복사 실패: {}", e))?;
    Ok(target.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_motion_templates_has_all_twelve_templates() {
        let list = list_motion_templates();
        assert_eq!(list.len(), 12);
        for id in [
            "hero_reveal",
            "shorts_beat",
            "feature_callout",
            "discount_promo",
            "product_carousel",
            "kinetic_story",
            "split_showcase",
            "stat_counter",
            "magazine_editorial",
            "polaroid_collage",
            "kinetic_marquee",
            "spotlight_quote",
        ] {
            assert!(list.iter().any(|t| t.id == id), "missing template {}", id);
        }
    }

    #[test]
    fn parse_motion_plan_unwraps_cli_envelope_and_maps_combo_scenes() {
        let req = PlanMotionRequest {
            topic: "성수동 말차라떼 신메뉴".to_string(),
            template_id: "auto".to_string(),
            aspect_ratio: "9:16".to_string(),
            duration_sec: 8,
            business_id: None,
            business_context: None,
            instructions: None,
            text_model: None,
            uploaded_image_paths: vec!["/tmp/matcha.png".to_string()],
            audio_path: Some("/tmp/bgm.mp3".to_string()),
            image_provider: Some("kie".to_string()),
            image_model: None,
            recent_effect_history: vec!["shorts_beat".to_string()],
        };
        let raw = r##"{"status":"SUCCESS","response":"{\"title\":\"말차라떼 쇼츠\",\"ai_rationale\":\"비트로 시선을 잡고 히어로 등장과 콜아웃으로 마무리\",\"headline\":\"진한 말차 한 잔\",\"accent_color\":\"#22C55E\",\"bg_fx\":\"aurora_mesh\",\"overlay_fx\":[\"sparkles\",\"light_leak\",\"film_grain\",\"invalid_fx\"],\"needed_images\":[{\"id\":\"img_1\",\"label\":\"말차라떼 컵\",\"description\":\"깔끔한 배경의 말차라떼 사진\",\"image_prompt\":\"matcha latte studio photo\"}],\"scenes\":[{\"id\":\"sc_1\",\"effect_type\":\"split_showcase\",\"duration_sec\":3,\"transition\":\"fade\",\"bg_fx\":\"liquid_blobs\",\"overlay_fx\":[\"light_leak\",\"film_grain\"],\"text_anim\":\"mask_reveal\",\"camera_motion\":\"push_in\",\"headline\":\"진한 말차\",\"image_slot_id\":\"img_1\",\"beat_words\":[\"진함\",\"부드러움\",\"성수\"]},{\"id\":\"sc_2\",\"effect_type\":\"stat_counter\",\"duration_sec\":5,\"transition\":\"iris_open\",\"stat_value\":\"98%\",\"stat_label\":\"재구매율\",\"headline\":\"오늘 만나보세요\",\"image_slot_id\":\"img_1\"}]}"}"##;
        let proj = parse_motion_plan_json(raw, &req).unwrap();
        assert_eq!(proj.scenes.len(), 2);
        assert_eq!(proj.scenes[0].effect_type, "split_showcase");
        assert_eq!(proj.scenes[0].transition, "crossfade");
        assert_eq!(proj.scenes[0].bg_fx, "liquid_blobs");
        assert_eq!(proj.scenes[0].overlay_fx, vec!["light_leak", "film_grain"]);
        assert_eq!(proj.scenes[0].text_anim, "mask_reveal");
        assert_eq!(proj.scenes[0].camera_motion, "push_in");
        assert_eq!(proj.scenes[1].effect_type, "stat_counter");
        assert_eq!(proj.scenes[1].transition, "iris_open");
        assert_eq!(proj.scenes[1].stat_value, "98%");
        assert_eq!(proj.scenes[1].stat_label, "재구매율");
        assert_eq!(proj.overlay_fx, vec!["sparkles", "light_leak", "film_grain"]);
        assert_eq!(proj.scenes[0].hero_image_path.as_deref(), Some("/tmp/matcha.png"));
        assert_eq!(proj.needed_images[0].assigned_path.as_deref(), Some("/tmp/matcha.png"));
        assert_eq!(proj.audio_path.as_deref(), Some("/tmp/bgm.mp3"));
        assert_eq!(proj.duration_sec, 8);
        assert_eq!(proj.accent_color, "#22C55E");
    }

    #[test]
    fn build_motion_plan_prompt_includes_layers_and_recent_history() {
        let req = PlanMotionRequest {
            topic: "스튜디오 브랜딩".to_string(),
            template_id: "auto".to_string(),
            aspect_ratio: "9:16".to_string(),
            duration_sec: 12,
            business_id: None,
            business_context: None,
            instructions: None,
            text_model: None,
            uploaded_image_paths: vec![],
            audio_path: None,
            image_provider: None,
            image_model: None,
            recent_effect_history: vec!["shorts_beat".to_string(), "#1E293B".to_string()],
        };
        let prompt = build_motion_plan_prompt(&req);
        assert!(prompt.contains("polaroid_collage"));
        assert!(prompt.contains("iris_open"));
        assert!(prompt.contains("overlay_fx"));
        assert!(prompt.contains("shorts_beat"));
        assert!(prompt.contains("중복 회피"));
    }

    #[test]
    fn legacy_motion_json_deserializes_with_defaults_and_clamps_30s() {
        let legacy = r#"{"id":"old_1","title":"구버전","duration_sec":25}"#;
        let parsed: MotionProject = serde_json::from_str(legacy).unwrap();
        let norm = sanitize_motion_project(parsed);
        assert_eq!(norm.duration_sec, 25);
        assert_eq!(norm.bg_fx, "auto");
        assert_eq!(norm.text_anim, "spring_up");
        assert_eq!(norm.camera_motion, "none");
        assert!(norm.overlay_fx.is_empty());
        assert!(norm.caption.is_empty());
        assert!(norm.uploads.is_empty());
    }

    #[test]
    fn motion_project_persistence_roundtrip() {
        let dir = std::env::temp_dir().join(format!("bp_motion_test_{}", now_epoch_ms()));
        let file = dir.join("motion_projects.json");
        let p = sanitize_motion_project(MotionProject {
            id: "m_test_1".to_string(),
            title: "테스트 모션".to_string(),
            topic: "런칭".to_string(),
            template_id: "discount_promo".to_string(),
            aspect_ratio: "9:16".to_string(),
            duration_sec: 6,
            fps: 30,
            business_id: None,
            headline: "오픈 특가".to_string(),
            subheadline: "딱 3일간".to_string(),
            eyebrow: "EVENT".to_string(),
            cta_text: "지금 주문".to_string(),
            brand_name: "TEST".to_string(),
            disclaimer: "".to_string(),
            primary_color: "#1E293B".to_string(),
            secondary_color: "#0F172A".to_string(),
            accent_color: "#F59E0B".to_string(),
            text_color: "#FFFFFF".to_string(),
            hero_image_path: None,
            audio_path: None,
            audio_volume: 1.0,
            ai_rationale: "테스트 조합".to_string(),
            image_provider: None,
            image_model: None,
            needed_images: vec![],
            scenes: vec![],
            bg_fx: "aurora_mesh".to_string(),
            overlay_fx: vec!["light_leak".to_string()],
            text_anim: "mask_reveal".to_string(),
            camera_motion: "push_in".to_string(),
            stat_value: "".to_string(),
            stat_label: "".to_string(),
            beat_words: vec!["특가".to_string()],
            callouts: vec![],
            original_price: "20,000원".to_string(),
            sale_price: "14,000원".to_string(),
            discount_badge: "30% OFF".to_string(),
            marquee_text: "LIMITED".to_string(),
            items: vec![],
            rendered_video_path: None,
            caption: String::new(),
            hashtags: Vec::new(),
            uploads: Vec::new(),
            created_at: 0,
            updated_at: 0,
        });
        let saved = upsert_motion_project_in(&file, p).unwrap();
        let loaded = load_motion_projects_from(&file).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, saved.id);
        assert_eq!(loaded[0].sale_price, "14,000원");
        assert_eq!(loaded[0].ai_rationale, "테스트 조합");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_remotion_guide_finds_markdown_doc() {
        let (path, content) = read_remotion_guide().unwrap();
        assert!(path.ends_with("docs/remotion-motion-guide.md"));
        assert!(content.contains("44개 예제"));
        assert!(content.contains("#51"));
    }
}
