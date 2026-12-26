# Prompt Motion 플레이북 (내재화 가이드)

> **출처**: [prompt-motion.com](https://prompt-motion.com) 공개 프롬프트 250건 · 공식 템플릿 2종 · 실증 블로그 가이드 6편 분석 및 내재화  
> **핵심 결론**: 획일적인 템플릿 조합(Remotion 고정 씬) 대신, **단일 HTML 파일 + 결정론적 `window.seek(t)` + 헤드리스 Chrome CDP + FFmpeg** 구조로 전환하면 렌더링 비용 0원, 프레임 단위 완성도, 자유로운 모션 디자인(UI 모핑, 키네틱 타이포, 리퀴드 글래스, 3D, Web Audio 사운드트랙)을 모두 확보할 수 있습니다.

---

## 1. 왜 단일 HTML(`window.seek(t)`) 엔진인가?

| 비교 항목 | 기존 Remotion 고정 템플릿 | Prompt Motion 단일 HTML 엔진 |
|---|---|---|
| 연출 자유도 | 12개 정형 씬 + 제한된 FX 조합 | HTML · CSS · SVG · Canvas · WebGL/Three.js 완전 자유 설계 |
| 장면 전환 | 오버랩 슬라이드/와이프 위주 | **동일 요소 모핑(Match-Morph)** — 컷·크로스페이드 없이 하나의 흐름으로 연결 |
| 미리보기 일치도 | 간이 DOM 근사치 (MP4와 차이 발생) | `<iframe sandbox>`에서 실제 렌더링 HTML을 1:1 그대로 `seek(t)` 재생 |
| 수정 워크플로우 | 파라미터 몇 개만 조정 가능 | **Plan → Check → Fix** 루프 — 비트별 스토리보드 점프 + AI 부분 수정 |
| 런타임 의존성 | React/Remotion 번들링 필요 | Node 22+ · Chrome · FFmpeg만으로 즉시 렌더링 (추가 npm 패키지 0개) |
| 렌더링 비용 | 로컬 0원 | **로컬 0원** (필요 시 Web Audio API 자체 사운드트랙 합성 포함) |

> **호환성**: 기존에 저장된 Remotion 프로젝트와 AI 영상용 `ShortsEditor`는 그대로 유지되며, 새로 생성하는 모션그래픽은 기본적으로 Prompt Motion HTML 엔진으로 동작합니다.

---

## 2. 8대 고품질 아키타입 (Archetypes)

| 아키타입 ID | 이름 | 비주얼 테제 & 핵심 기법 | 추천 용도 |
|---|---|---|---|
| `single_take_morph` | 싱글테이크 UI 모핑 | 하나의 도형이 버튼→로더→플레이어→슬라이더→토글→차트→명령 팔레트로 컷 없이 변형. 듀얼 스프링 리퀴드 인디케이터, 루프 일치 | 앱·SaaS 기능 소개, 인터랙션 쇼케이스 |
| `keynote_product` | 키노트 제품 런칭 | 따뜻한 오프화이트 또는 딥 네이비 캔버스, 마스크 리빌, 6날 아이리스/플러드 전환, 커서 클릭/드래그, 로그 스케일 줌 | 신제품·신메뉴·브랜드 런칭 필름 |
| `kinetic_poster` | 키네틱 스트리트 포스터 | 엄격한 3~4색(예: `#0A0A0A`, 포인트 2색), Display/Grotesque/Mono 3종 서체, 1/16박 스태거, 출력 오프셋(±2~4px), 글자 마스크 와이프 | 릴스·쇼츠 오프닝, 강한 메시지 전달 |
| `editorial_explainer` | 에디토리얼 설명 영상 | 5단계 스토리(문제→해결→3단계 작동→근거→엔딩), 선명한 타이포와 도식 중심 SVG 모션, 군더더기 없는 여백 | 서비스 설명, 브랜드 스토리, 가이드 |
| `glass_showcase` | 리퀴드 글래스 쇼케이스 | 실제 사진 위에 얹힌 반투명 프로스트 글래스 컨트롤, 가장자리 굴절 림 라이트, 사진 색상을 추출한 은은한 오라 배경 | 뷰티·라이프스타일·감성 브랜드·앱 UI |
| `realtime_3d` | 시네마틱 3D 씬 | Three.js/WebGL2 또는 순수 SVG/CSS 3D 원근 카메라, 달리·크레인·랙포커스 무빙, ACES 톤매핑, 부드러운 그림자 | 공간감 있는 티저, 오브젝트 하이라이트 |
| `brand_showreel` | 브랜드 쇼릴 | 120BPM 매 비트마다 하나의 기법(키네틱 타이포→도형 모핑→2D→3D→데이터/UI→엔드타이틀)을 끊김 없이 연결, 첫 프레임과 끝 프레임 일치 | 포트폴리오, 브랜드 아이덴티티 필름 |
| `social_promo` | 소셜 프로모션·특가 | 짧은 비트 컷과 강한 대비의 핵심 숫자/가격/혜택 강조, 컷마다 1개의 시선 중심, 모바일 9:16 가독성(`>= 32px`+) 최적화 | 할인 이벤트, 오픈 프로모션, SNS 광고 |

---

## 3. 6-Tag XML 프롬프트 아키텍처

Prompt Motion의 상위 좋아요 프롬프트들이 공통으로 채택한 구조입니다.

1. **`<inputs>`**: 제품명, 한 줄 약속, 실제 이미지/영상 소재, 브랜드 컬러, 목표 길이·BPM 확보 (비어 있으면 합리적 기본값 사용).
2. **`<direction>`**: 비주얼 테제 한 줄, 최대 3색 + 흑/백 팔레트, 1~2개 서체 조합, 일관된 카메라 언어, 그리고 명시적인 **`Banned:`(금지 목록)**.
3. **`<structure>`**: BPM 기반 비트 그리드(`120 BPM = 0.5초/비트`)와 씬별 연결 설계 — **이전 장면의 요소가 변형되어 다음 장면이 되어야 함**.
4. **`<build>`**: 결정론적 `window.seek(t)` 계약, 닫힌 형식 스프링(Closed-form Spring), 로그 스케일 카메라 줌, `OfflineAudioContext` 사운드트랙, 서브프레임 모션 블러.
5. **`<gotchas>`**: Chromium/CSS 렌더링 함정 사전 차단 목록.
6. **`<start>`**: 콘셉트 + 비트 스토리보드(시간 | 화면 요소 | 움직임 | 목적) 제시 후 제작·검수·부분 수정.

---

## 4. Anti-AI-Slop 금지 목록 (Banned List)

> 실증 분석 결과(Prompt Motion 230건): **금지 목록을 명시한 프롬프트는 중앙값 좋아요 56 vs 전체 7 (약 8배 상승)**.

- **과장된 AI 클리셰 금지**: 파티클 폭발, 과한 네온 글로우, 렌즈 플레어, 쇼크웨이브 링, RGB 스플릿, 무의미한 카메라 쉐이크
- **장식용 HUD 금지**: 모서리 프레임, 의미 없는 타임코드/좌표 텍스트, 가짜 미래형 대시보드
- **게으른 전환 금지**: 단순 크로스페이드, 블러 인/아웃, 제자리에서 천천히 회전만 하는 도형, 템플릿 카드 나열
- **탄성 과잉 금지**: 만화 같은 과도한 바운스 이징 → **작은 오버슈트 이하의 절제된 스프링**
- **죽은 시간 금지**: `0.5~1초` 이상 아무 움직임이 없는 정지 구간
- **비결정론적 코드 금지**: `Math.random()`, `setInterval`, `setTimeout`, CSS `@keyframes` / `transition`, 프레임 간 누적 상태 변수

---

## 5. 결정론적 엔지니어링 원칙

### ① 순수 함수 `window.seek(t)` 계약
```js
// t는 초 단위 절대 시간 (0 <= t <= DURATION_SEC)
window.seek = function (t) {
  const ct = Math.max(0, Math.min(DURATION_SEC, Number(t) || 0));
  // 모든 transform, opacity, clip-path, text, SVG 속성을 ct만으로 계산
};
```
- 같은 `t`를 어떤 순서로 호출해도 항상 동일한 프레임이 렌더링되어야 합니다.
- 랜덤 값이 필요하면 `mulberry32(seed)` 같은 시드 PRNG만 사용합니다.

### ② 닫힌 형식 스프링 (Closed-Form Step Response)
```js
function spring(t, stiffness = 260, damping = 26, mass = 1) {
  if (t <= 0) return 0;
  const w0 = Math.sqrt(stiffness / mass);
  const zeta = damping / (2 * Math.sqrt(stiffness * mass));
  if (zeta < 1) {
    const wd = w0 * Math.sqrt(1 - zeta * zeta);
    return 1 - Math.exp(-zeta * w0 * t) * (Math.cos(wd * t) + (zeta * w0 / wd) * Math.sin(wd * t));
  }
  return 1 - Math.exp(-w0 * t) * (1 + w0 * t);
}
```
- 타깃이 여러 번 바뀔 때는 각 변화 시점의 스프링 응답을 합산(`sum(spring(t - t_i))`)하면 순수 시간 함수로 유지됩니다.

### ③ 로그 스케일 카메라 줌 & 속도 곡선
- `zoom`을 선형 보간하면 멀 때는 느리고 가까울 때는 급발진합니다. 항상 `Math.exp(lerp(Math.log(z0), Math.log(z1), ease(p)))`로 보간하세요.
- 연속으로 줌 인 → 줌 아웃을 뒤집지 않고, 씬마다 한 방향의 의도된 움직임을 줍니다.

### ④ Chromium 렌더링 주의사항 (Gotchas)
- **흐릿한 텍스트 방지**: 카메라로 확대/축소하는 요소에 `will-change: transform`을 걸지 마세요.
- **리퀴드 글래스**: `backdrop-filter: url()` SVG displacement는 Chromium에서 오동작할 수 있습니다. 대신 배경 요소를 복제해 `filter: blur()` + 림 라이트/하이라이트로 구현하거나 캔버스 복사본을 사용하세요.
- **`preserve-3d` 평탄화**: `preserve-3d` 요소 자체에 `opacity < 1`이나 `filter`를 주면 3D가 납작해집니다. 바깥 래퍼에 적용하세요.
- **전체 화면 플러드**: 화면을 덮는 원형 확장은 대각선 끝까지 오버스케일하고 `0.3~0.35초` 이상 확보해야 번쩍임(플래시)처럼 보이지 않습니다.
- **한글 타이포그래피**: `word-break: keep-all`, Pretendard + 디스플레이/세리프 조합, 헤드라인 끝 마침표 생략, 1080px 기준 최소 32px 이상 가독성 확보.

### ⑤ 모션 블러 & 사운드트랙
- **모션 블러**: `motion-renderer/render-html.mjs`에서 `60fps 모션블러` 옵션을 선택하면 출력 프레임당 3개 서브프레임을 캡처한 뒤 `ffmpeg tmix`로 자연스럽게 블렌딩합니다.
- **자체 사운드트랙**: 사용자가 배경음을 첨부하지 않으면 HTML이 `window.renderAudioWav()`(Web Audio `OfflineAudioContext`)로 비트에 맞춘 킥/하이햇/히트 WAV를 합성해 FFmpeg가 `-14 LUFS`로 자동 노멀라이즈·믹싱합니다.

---

## 6. Plan → Check → Fix 반복 워크플로우

1. **Plan (기획·생성)**: 아키타입·비율·길이·BPM·주제와 소재를 입력해 첫 HTML 모션그래픽과 비트 스토리보드를 생성합니다.
2. **Check (검수)**: 2단계 미리보기에서 비트 스토리보드 각 행을 클릭해 해당 시점의 프레임을 즉시 확인합니다. (글자 잘림, 겹침, 여백, 대비, 가독성)
3. **Fix (정밀 수정)**: 전체를 처음부터 다시 만들지 않고, **AI 수정 요청**에 한 번에 1~2가지 피드백(예: *"헤드라인 더 크게, 마지막 CTA hold 0.5초 더 길게"*)을 입력해 기존 HTML을 외과적으로 개선합니다.
