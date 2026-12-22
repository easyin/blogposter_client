# 리모션(Remotion) 모션그래픽 총정리 가이드

> **출처**: [AI CITY BUILDERS · 리모션 실습 갤러리 (CONNECT AI LAB)](https://www.aicitybuilders.com/remotion)  
> **핵심 요약**: React/TypeScript 코드로 영상을 제작하는 **Remotion 4.x** 기반 **8개 카테고리 · 44개 예제**와 실전 제작 원칙·트러블슈팅을 한 문서로 정리한 레퍼런스입니다. **로컬 렌더링 비용 0원**으로 제품 광고, 캐릭터 애니메이션, 쇼츠 자막, 3D 쇼케이스 등을 제작할 수 있습니다.

---

## 1. 기본 세팅 & 작업 흐름

### 3단계 작업 흐름
1. **프로젝트 준비**: Node.js 설치 후 Remotion 프로젝트 생성
2. **장면 코드 작성**: `src/Scene.tsx`에 모션그래픽 코드 작성(또는 예제 복사 후 이미지·텍스트·색상 교체)
3. **미리보기 & 렌더링**: 로컬 Chrome/Chromium으로 `h264`/`yuv420p` MP4 출력 (API 과금 없음)

### 최초 1회 필수 파일 2개

**`src/font.ts`** — 한글 웹폰트(Pretendard Variable) 로드:
```ts
import {loadFont} from '@remotion/fonts';

export const FONT = 'Pretendard';
loadFont({
  family: FONT,
  url: 'https://cdn.jsdelivr.net/npm/pretendard@1.3.9/dist/web/variable/woff2/PretendardVariable.woff2',
  weight: '45 920',
  format: 'woff2',
});
```

**`src/Root.tsx`** — `<Composition>` 등록 (`durationInFrames`, `fps`, `width`, `height`는 예제 상단 주석에 맞춤):
```tsx
import {Composition} from 'remotion';
import {Scene} from './Scene';

export const RemotionRoot = () => (
  <Composition
    id="Scene"
    component={Scene}
    durationInFrames={180}
    fps={30}
    width={1280}
    height={720}
  />
);
```

### 이 프로젝트(`blogposter_client`) 연동 구조
- `remotion/src/Root.tsx`: `ShortsEditor`(AI 생성 영상 자막·NLE 편집) + `MotionStudio`(순수 코드 모션그래픽) 두 컴포지션 등록
- `remotion/render.mjs`: `--composition <id> --spec <json> --out <mp4> [--browser <chrome>] [--cache-dir <dir>]` 실행
- `src-tauri/src/motion.rs`: 이 문서(`docs/remotion-motion-guide.md`)를 앱 내 가이드 모달로 표시하고, AI 모션 기획 프롬프트에 핵심 연출 규칙을 반영

---

## 2. 8개 카테고리 · 44개 예제 전체 카탈로그

### 1) 제품 광고 만들기 (7개) — `#51`–`#57`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#51** | 히어로 등장 | 6초 · 1280×720 (`180f`) | `AbsoluteFill`, `Img`, `interpolate`, `random`, `spring` | `spring()`으로 제품 상승, `repeating-conic-gradient` 회전 빛줄기 + 라디얼 마스크, `WebkitMaskImage` + `screen` 사선 빛 쓸기, `random(seed)` 고정 4갈래 SVG 반짝이 14개, 착지 플래시. **팁**: 배경 중앙을 밝고 외곽을 어둡게 깔면 제품이 떠 보임. |
| **#52** | 제품 캐러셀 | 8초 · 1280×720 (`240f`) | `interpolateColors`, `spring`, `Img` | 여러 `spring()`을 합산한 진행값 `p`로 중앙 제품만 `scale(1)`·선명(`blur(0)`), 주변은 축소·흐림. 배경색은 `interpolateColors()`로 전환, 대형 배경 번호 `01/02/03` + 상단 페이지 점. |
| **#53** | 특징 콜아웃 | 6초 · 1280×720 (`180f`) | `@remotion/paths` (`evolvePath`) | 제품 위 비율 좌표(`u, v` 0~1)에서 꺾은선(`점 → 45° 사선 → 수평선`)이 `evolvePath()`로 그려지며 특징 라벨 표시, 앵커 링 펄스 효과. |
| **#54** | 세로 쇼츠 광고 | 6.67초 · 1080×1920 (`200f`) | `Audio`, `Sequence`, `spring`, `@remotion/sfx` (`ding`, `whoosh`) | 30fps에서 **15프레임 = 120BPM 한 박자**. 박자마다 단어 슬램(`slam`) + 배경색 전환, `damping: 7` 바운스 낙하, `Math.sin * Math.exp` 감쇠 흔들림, 비트 펄스 + 효과음. |
| **#55** | 가격·할인 배지 | 6초 · 1280×720 (`180f`) | `@remotion/rough-notation` (`StrikeThrough`) | `%` 모듈로 무한 스크롤 상단 띠 + 진자 흔들림 가격표 + 22꼭짓점 SVG 별 할인 배지(`30% OFF`) + 기존가 취소선 후 약 0.5초 간격으로 새 가격 등장. |
| **#56** | 캐릭터가 소개하는 광고 | 7초 · 1280×720 (`210f`) | `spring`, `random`, `clipPath` | `transformOrigin: '50% 100%'` 캐릭터 등장 + 말풍선, 오른쪽 제품 슬라이드 인 + 과즙/파티클 폭발 + `clipPath: inset()` 하단 자막 바. 허리가 잘린 캐릭터는 화면 하단 끝에 밀착. |
| **#57** | 라인업 3D 쇼케이스 | 6초 · 1280×720 (`180f`) | `perspective`, `rotateY`, `scaleY(-1)` | 스포트라이트(`clipPath + blur`), SVG 타원 원기둥 받침대, 3D 회전대 배치, 무대를 `scaleY(-1)`로 뒤집고 `WebkitMaskImage` 페이드아웃한 바닥 반사(opacity ~0.3). |

### 2) 캐릭터로 만들기 (7개) — `#41`–`#47`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#41** | 등장 + 말풍선 | 6초 · 1280×720 (`180f`) | `Easing.in(Easing.quad)`, `spring` | 낙하 후 착지 순간 `Math.exp * Math.cos`로 **부피 유지 Squash & Stretch**(`50% 100%` 기준 `sy` 감소분만큼 `sx` 확대), 무대 턱으로 하단 단면 가림, 말풍선 타이핑 커서(`slice(0, chars)`). |
| **#42** | 살아 있는 대기 동작 | 6초 · 1280×720 (`180f`) | `@remotion/noise` (`noise2D`), `@remotion/shapes` (`Heart`) | `Math.sin()` 숨쉬기(`scaleY` ±1.2%) + 회전(±1.6°), 서로 다른 주기(3초/4초)의 `noise2D` 부유감, 머리 위 `! → ? → ♥` 감정 아이콘. |
| **#43** | 점프하며 이동 | 6초 · 1280×720 (`180f`) | `@remotion/paths` (`getLength`, `getPointAtLength`), `random` | 2차 베지어 `Q` 포물선 경로로 3회 점프(웅크림 8f → 체공 24f → 착지 18f), 높이에 반비례하는 그림자 + 착지 먼지. |
| **#44** | 패럴랙스 장면 | 6초 · 1280×720 (`180f`) | `interpolate`, `random` | 하늘·먼 산·도시·앞 언덕·반딧불 레이어 2장 연결 후 `% W` 무한 스크롤. 멀수록 느리고 흐리게(`blur`)·저채도, 가까울수록 빠르고 선명하게 + 카메라 푸시인(`scale` 1→1.07). |
| **#45** | 강의 프로필 카드 | 6초 · 1280×720 (`180f`) | `perspective`, `rotateY`/`rotateX`, `spring` | 3D 카드 회전 등장(`-75° → 0°`), 원형 상반신 크롭, 사선 `linear-gradient` 광택 스위프(`left: -100% → 200%`). |
| **#46** | 캐릭터 군단 연결 | 6초 · 1280×720 (`180f`) | `@remotion/paths` (`evolvePath`, `getPointAtLength`) | 정사각형 얼굴 8개 `spring()` 스태거 등장 → 2겹 빛나는 연결선 그리기 → 선 위를 이동하는 빛 알갱이. |
| **#47** | 스티커 효과 | 6초 · 1280×720 (`180f`) | `@remotion/effects` (`outline`, `dropShadow`, `glow`, `scale`) | `<Img effects={[...]} width={w} height={h} />`로 흰 테두리·그림자·후광 비교. **주의**: 맨 앞에 `scale({scale: 0.9})`를 넣어야 테두리 잘림 방지. 화면당 WebGL 캔버스 4개 이하 권장. |

### 3) 기본기 (3개) — `#01a`–`#01c`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#01a** | 애니메이션 기초 | 5초 · 1280×720 (`150f`) | `useCurrentFrame`, `useVideoConfig`, `interpolate`, `Easing`, `spring` | `extrapolateLeft/Right: 'clamp'` 필수. `frame - delay`로 시작 지연. `damping: 200`(부드러움) vs `damping: 8`(탄성 바운스). |
| **#01b** | 시간 배치 | 6초 · 1280×720 (`180f`) | `Sequence`, `Series`, `Loop`, `Freeze` | 각 씬은 내부 기준 0프레임부터 설계. 불필요한 래퍼 DOM 방지에 `layout="none"`. |
| **#01c** | 미디어 넣기 | 6초 · 1280×720 (`180f`) | `Img`, `OffthreadVideo`, `Audio`, `random`, `interpolateColors` | `Math.random()` 절대 금지(프레임마다 깜빡임) → `random(seed)` 필수. |

### 4) 전환 · 효과 (6개) — `#02`–`#06`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#02** | 장면 전환 | 10.5초 · 1280×720 (`315f`) | `@remotion/transitions` (`TransitionSeries`, `fade`, `slide`, `wipe`, `flip`, `clockWipe`, `iris`, `filmBurn`, `dissolve`) | 전체 길이 = 씬 길이 합 − 전환 길이 합. `clockWipe`/`iris`는 `{width, height}` 필수. **주의**: WebGL 셰이더 전환(`filmBurn`, `dissolve`)이 CSS 전환 직후에 오면 4.0.529 버그 발생 → 별도 `TransitionSeries`로 분리해 하드 컷 연결. |
| **#03** | 빛 번짐 | 6초 · 1280×720 (`180f`) | `@remotion/effects/light-leak` (`lightLeak`) | `<LightLeak>` 컴포넌트는 deprecated 예정. 새 표준은 `<Img effects={[lightLeak({progress, seed, hueShift})]} />`. |
| **#04** | 방사형 광선 배경 | 6초 · 1280×720 (`180f`) | `@remotion/effects/starburst` (`starburst`) | `<Solid effects={[starburst({rays, colors, rotation, origin})]} />` 권장. |
| **#05a** | 이펙트 기초 | 5초 · 1280×720 (`150f`) | `@remotion/effects` (`glow`, `vignette`, `chromaticAberration`, `pixelate`, `halftone`, `duotone`) | `<Img>`에 숫자 `width`/`height` 필수(`'100%'` 불가). 한 화면 10개 이내 권장. |
| **#05b** | 강의 영상 실전 레시피 | 6초 · 1280×720 (`180f`) | `@remotion/media` (`<Video>`), `vignette`, `noise`, `regionBlur`, `radialProgressiveBlur` | `OffthreadVideo`는 `effects` 미지원. ① 필름 룩 ② 민감정보/칠판 일부 가리기(`regionBlur` 0~1 UV 좌표) ③ 스포트라이트. |
| **#06** | 모션 블러 | 6초 · 1280×720 (`180f`) | `@remotion/motion-blur` (`Trail`, `CameraMotionBlur`) | **주의**: `shutterAngle={0}`은 렌더 크래시(0.01 이상). `samples`/`layers` 배수만큼 재렌더하므로 가벼운 CSS 요소에 사용. |

### 5) 움직임 · 도형 (5개) — `#07`–`#11`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#07** | 자연스러운 랜덤 움직임 | 6초 · 1280×720 (`180f`) | `@remotion/noise` (`noise2D`, `noise3D`) | 손떨림 카메라(서로 다른 시드 `'x'`, `'y'`), 64점 변형 유기적 블롭, 흐름장. |
| **#08** | SVG 경로 애니메이션 | 6초 · 1280×720 (`180f`) | `@remotion/paths` (`evolvePath`, `getLength`, `getPointAtLength`, `getTangentAtLength`, `interpolatePath`) | `evolvePath`는 `fill="none"` + `stroke` 필수. 모핑 시 두 경로의 점 개수·순서를 일치시킬 것. |
| **#09** | 기본 도형 컴포넌트 | 6초 · 1280×720 (`180f`) | `@remotion/shapes` (`Arrow`, `Callout`, `Circle`, `Heart`, `Pie`, `Rect`, `Star`, `Triangle`) | `<Pie closePath={false} fill="none" stroke=... />`로 로딩 링 구현, `overflow: 'visible'`, `Star` `points`는 정수. |
| **#10** | SVG를 3D로 돌리기 | 6초 · 1280×720 (`180f`) | `@remotion/svg-3d-engine` | WebGL 없이 순수 SVG 3D 압출(Three.js 대비 가볍고 빠름). 각도는 라디안, `z` 큰 면부터 정렬. |
| **#11** | 스타일 통째로 보간 | 5초 · 1280×720 (`150f`) | `@remotion/animation-utils` (`interpolateStyles`, `makeTransform`) | 키프레임마다 동일 속성·동일 단위 필수. `clip-path` 보간 불가. |

### 6) 글자 · 자막 (6개) — `#12`–`#17`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#12** | 손그림 강조 표시 | 8초 · 1280×720 (`240f`) | `@remotion/rough-notation` (`Highlight`, `Underline`, `Circle`, `Box`, `StrikeThrough`, `Bracket`) | 줄 간격은 `lineHeight` 대신 flex `gap`/`margin` 사용. `progress === 0`일 때 `Circle`은 `disabled`. |
| **#13** | 틱톡 스타일 자막 박스 | 6초 · 1280×720 (`180f`) | `@remotion/rounded-text-box`, `@remotion/layout-utils` (`measureText`) | `measureText` 캐싱 때문에 폰트 로드 완료 후(`delayRender`+폴링) 측정 필수. |
| **#14** | 쇼츠식 자막 | 6초 · 1080×1920 (`180f`) | `@remotion/captions` (`createTikTokStyleCaptions`) | Whisper 단어 타임스탬프 연동 시 2번째 단어부터 선행 공백 `' '` 포함. |
| **#15** | 글자 크기 자동 맞추기 | 6초 · 1280×720 (`180f`) | `@remotion/layout-utils` (`measureText`, `fitText`, `fitTextOnNLines`) | 측정 옵션(`fontWeight`, `letterSpacing`)을 실제 CSS와 동일하게 일치. |
| **#16** | 구글 폰트 한 줄로 쓰기 | 5초 · 1280×720 (`150f`) | `@remotion/google-fonts/*` (`NotoSansKR`, `BlackHanSans`, `DoHyeon`, `Jua`, `NanumMyeongjo`, `NanumPenScript`) | 한글 폰트는 100개+ subset → `getInfo().unicodeRanges`로 필요한 subset·weight만 로드(`Jua`/`DoHyeon`은 `400`만 지원). |
| **#17** | 내 폰트 파일 불러오기 | 5초 · 1280×720 (`150f`) | `@remotion/fonts` (`loadFont`) | 모듈 최상단에서 1회 호출. Variable 폰트는 `weight: '100 900'`. |

### 7) 미디어 · 소리 (8개) — `#18`–`#27`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#18** | 움직이는 이모지 | 5초 · 1280×720 (`150f`) | `@remotion/animated-emoji` | `calculateSrc`로 원격 CDN URL 지정 가능. `scale="0.5"`(512px) 권장. |
| **#19** | 맥 마우스 커서 | 5초 · 1280×720 (`150f`) | `@remotion/mac-cursors`, `@remotion/sfx` | 래퍼 `div` 좌상단이 커서 끝(핫스팟). |
| **#20** | GSAP 타임라인 | 5초 · 1280×720 (`150f`) | `@remotion/gsap` (`useGsapTimeline`) | 글자별 모션 시 `span.char`에 `display: 'inline-block'` 필수. |
| **#21** | 로티 애니메이션 | 5초 · 1280×720 (`150f`) | `@remotion/lottie` (`<Lottie>`) | `playbackRate`, `loop` 제어. |
| **#22** | GIF 재생 | 5초 · 1280×720 (`150f`) | `@remotion/gif` (`<Gif>`) | CORS 허용 URL 필요, 1~2MB 이하 권장. |
| **#23** | 오디오 비주얼라이저 | 8초 · 1280×720 (`240f`) | `@remotion/media-utils` (`useWindowedAudioData`, `visualizeAudio`) | `numberOfSamples`는 2의 거듭제곱(32/64/128), dB 스케일(`-70~-25dB`) 변환 권장. |
| **#24** | 효과음 모음 | 8초 · 1280×720 (`240f`) | `@remotion/sfx` (`ding`, `mouseClick`, `pageTurn`, `uiSwitch`, `vineBoom`, `whoosh`) | `<Sequence from={...}><Audio src={...} volume={0.3~0.8} /></Sequence>`. |
| **#27** | 영상·소리 편집 | 6초 · 1280×720 (`180f`) | `@remotion/media` (`<Video>`, `<Audio>`) | `trimBefore`/`trimAfter`는 **프레임 단위**. `volume={(f) => interpolate(...)}` 지원. |

### 8) 3D · 분석 (2개) — `#25`, `#31`

| ID | 제목 | 길이 · 해상도 | 핵심 API / 패키지 | 연출 기법 & 실무 팁 |
|---|---|---|---|---|
| **#25** | 3D 장면 | 5초 · 1280×720 (`150f`) | `@remotion/three`, `@react-three/fiber` | `useFrame` 대신 반드시 **`useCurrentFrame()`** 사용. CPU/Colab WebGL(`--gl=swangle`) 성능 위해 폴리곤 수 낮게 유지. |
| **#31** | 영상 정보 읽기 | Node 스크립트 | `@remotion/media-parser` (`parseMedia`) | 편집 자동화 전 길이·해상도·fps 메타데이터 추출용 CLI 스크립트. |

---

## 3. 실전 핵심 원칙 & 트러블슈팅 체크리스트

- **결정론적 렌더링**: `Math.random()` 금지 → 반드시 `random(seed)` 사용
- **안전한 보간**: `interpolate()`에는 항상 `extrapolateLeft: 'clamp', extrapolateRight: 'clamp'` 지정
- **리듬 설계**: `30fps` 기준 **15프레임 = 120BPM 한 박자**. 15f 배수로 장면을 끊으면 무음 영상에서도 리듬감 형성
- **물리감**: 캐릭터·제품 착지는 `transformOrigin: '50% 100%'` + 부피 유지 Squash & Stretch(`sy` 감소분만큼 `sx` 증가)
- **전환 버그 회피**: CSS 전환(`fade`/`slide`) 직후 WebGL 셰이더 전환(`filmBurn`/`dissolve`)을 붙이지 않고 별도 `TransitionSeries`로 분리
- **모션 블러 주의**: `CameraMotionBlur`의 `shutterAngle={0}`은 크래시 유발 → `0.01` 이상 사용
- **WebGL 성능**: `<Img effects>`는 화면당 4~10개 이하, 숫자 `width`/`height` 필수, 외곽선 잘림 방지를 위해 `scale({scale: 0.9})` 먼저 적용
- **한글 폰트**: `measureText` 호출 전 `delayRender`/`continueRender` 대기, Google Fonts 한글은 `unicodeRanges` 서브셋 필터링
- **법적/브랜드 고지**: 실제 타사 상표 제품은 교육·중립 문구 위주 + 하단 고지 문구 유지. 가격·할인·캐릭터 추천 연출은 자체 브랜드 제품에만 사용

---

## 4. 앱 내 `모션그래픽` 탭 템플릿 매핑표

| 템플릿 ID | 이름 | 참고 예제 | 추천 용도 |
|---|---|---|---|
| `hero_reveal` | 히어로 등장 | `#51` | 신제품·대표 메뉴·브랜드 런칭 임팩트 오프닝 |
| `shorts_beat` | 비트 쇼츠 광고 | `#54` | 120BPM 15프레임 박자 단어 슬램 + 바운스 세로 쇼츠 |
| `feature_callout` | 특징 콜아웃 | `#53` | 제품·공간 사진 위 꺾은선 포인트 3가지 핵심 장점 강조 |
| `discount_promo` | 가격·할인 배지 | `#55` | 타임세일·오픈 이벤트·취소선 가격 전환 프로모션 |
| `product_carousel` | 라인업 캐러셀 | `#52`, `#57` | 여러 메뉴·상품을 3D 포커스 & 배경색 전환으로 소개 |
| `kinetic_story` | 키네틱 카드 | `#45`, `#12`, `#14` | 사진 없이도 완성되는 3D 회전 카드 + 형광펜 강조 타이포 |
