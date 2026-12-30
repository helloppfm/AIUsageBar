# UsageRail

Windows 작업표시줄에 Codex, Claude Code, Grok Build, Antigravity CLI(AGY)의 사용량을 표시하는 Rust 앱입니다. 기본 모니터의 작업표시줄 위에 작은 Win32 창을 띄웁니다.

## 사용법

`UsageRail.exe`를 실행하세요. 설치와 관리자 권한은 필요 없습니다. 각 서비스의 CLI는 평소 사용하는 Windows 계정에서 실행하고 로그인해 두세요.

**표시 언어**는 위젯이나 알림 영역 아이콘을 우클릭한 후 **언어 / Language → 한국어** 또는 **English**를 선택하세요. 기본값은 한국어이며 선택한 언어는 즉시 적용되고 다시 실행해도 유지됩니다.

To switch to English, right-click the widget or tray icon and select **언어 / Language → English**.

| 동작 | 기능 |
| --- | --- |
| 왼쪽 클릭 | 사용률, 한도 초기화까지 남은 시간과 초기화 시각, 오늘 토큰 수, 마지막 기록 확인 |
| 드래그 | 작업표시줄을 따라 이동. 가로·세로 위치를 따로 기억 |
| 오른쪽 클릭 | 자동·가로·세로 배치, 표시 지표, 새로 고침, 위치 복원, 종료 |
| 알림 영역 아이콘 | 위젯과 같은 클릭 메뉴 열기 |
| 상세 창에서 F5 / Esc | 즉시 갱신 / 창 닫기 |

기본값은 **자동 배치**입니다. 위·아래 작업표시줄은 가로로, 왼쪽·오른쪽 작업표시줄은 세로로 표시합니다. Windows 작업표시줄 자체의 방향은 바꾸지 않습니다. 오버레이가 아이콘을 가리면 빈 곳으로 옮겨 주세요. 작업표시줄과 다른 방향을 직접 고르면 창 일부가 바탕화면 쪽에 표시됩니다.

## 숫자 읽기

- **3:45 / 5h**는 5시간 한도가 초기화되기까지 3시간 45분 남았다는 뜻입니다. 하루 이상 남으면 **2d 4h / 7d**처럼 일과 시간으로 표시합니다. 넓은 세로 배치에서는 **2일 4시간 남음**으로 표시합니다.
- 남은 시간은 PC 시계와 서비스에서 받은 초기화 시각으로 계산합니다. 마지막 1분은 **0:01**로 표시합니다. 클릭하면 각 한도의 남은 시간과 현지 기준 초기화 날짜·시각을 함께 볼 수 있습니다. 초기화 시각이 없는 경우 카운트다운은 생략합니다.
- **5h / 7d**는 해당 기간 한도 중 **이미 사용한 비율**입니다. 5시간 또는 주간 중 선호하는 기간을 선택할 수 있습니다. 선택한 기간의 기록이 만료됐거나 없으면 다른 유효한 한도를 표시합니다.
- **오늘 토큰 / tok**는 PC의 현지 자정 이후 로컬 CLI 기록에서 집계한 추정치입니다. 한도를 읽지 못하면 자동으로 이 수치가 표시됩니다. 상세 창 아래의 '오늘 토큰'을 선택하면 네 서비스 모두 같은 단위로 표시합니다.
- **K / M / B**는 각각 천, 백만, 십억입니다. **0**은 읽을 수 있는 이력이 있으나 오늘 집계된 토큰이 없는 경우도 포함합니다. 읽을 수 있는 값이 없으면 **—**를 표시합니다.
- 로컬 기록은 약 30초마다 확인합니다. Grok과 AGY의 한도 조회는 약 5분 간격입니다. 상세 창 상단은 앱의 갱신 시각이며, 개별 행의 기준 시각은 제공된 한도 기록의 시각입니다. Codex와 Claude의 기록은 해당 CLI가 갱신할 때까지 지연될 수 있습니다.

## 데이터 출처와 제한

| 서비스 | 한도 | 로컬 토큰 |
| --- | --- | --- |
| Codex | 세션의 `token_count.rate_limits` | `~/.codex/sessions`의 JSONL 누적 토큰 증가량 |
| Claude | `~/.claude.json`의 `cachedUsageUtilization` | `~/.claude/projects`의 응답별 입력·출력·캐시 토큰. 동일 메시지 중복 제외 |
| Grok | `grok usage --json` | `~/.grok/sessions`의 `updates.jsonl`에서 완료된 턴의 총 토큰 |
| AGY | `agy usage --json`의 Gemini 그룹 | `~/.gemini/antigravity-cli/conversations`의 SQLite 생성 메타데이터로 추정. 로컬 합계는 모델 전체 |

`~`는 Windows 사용자 홈 폴더입니다. `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `GROK_HOME` 설정도 인식합니다. 일부 CLI 버전은 한도 정보를 제공하지 않습니다. [Grok의 버전별 지원 안내](https://forum.cursor.com/t/enable-grok-usage-json-for-plan-usage-limits-outside-the-interactive-tui/181335)와 [AGY 사용량 명령 안내](https://antigravity.google/docs/cli/commands/usage/)를 참고하세요.

토큰은 서비스별 캐시 처리 방식, 삭제·압축된 세션, 다른 기기의 활동, CLI 내부 형식 변경에 따라 실제 청구량과 다를 수 있습니다. AGY의 로컬 합계는 응답 단계와 생성 기록을 순서대로 대조한 근삿값입니다. 웹 및 다른 기기의 사용은 계정 한도에 반영될 수 있으나 이 PC의 로컬 토큰에는 포함되지 않습니다.

UsageRail은 로그인 키를 따로 요구하지 않습니다. 로컬 기록을 읽어 메모리에서 집계합니다. Grok과 AGY는 설치된 CLI가 기존 로그인으로 서비스에 한도를 요청할 수 있습니다. 앱은 위치와 표시 설정만 `%LOCALAPPDATA%\UsageRail\settings.json`에 저장합니다. 자동 시작은 등록하지 않습니다.

## 빌드

Windows x64에서 Rust stable MSVC, Visual Studio C++ Build Tools 및 Windows SDK가 필요합니다.

```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\usagerail.exe
```

SQLite와 MSVC 런타임을 정적으로 링크합니다. 실행 파일 하나만 복사해 사용할 수 있습니다. Windows 11 x64에서 확인했습니다.
