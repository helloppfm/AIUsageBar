# AI Usage Bar

[English](README.md) · **한국어**

AI Usage Bar는 Windows 작업표시줄에 Codex, Claude Code, Grok Build, Antigravity CLI(AGY)의 사용량을 보여 줍니다. **가로 작업표시줄은 물론 화면 왼쪽이나 오른쪽의 세로 작업표시줄도 지원합니다.**

> **적은 메모리 사용량** — Windows 11에서 AI Usage Bar가 사용한 전용 물리 메모리는 **평균 3.3 MiB**였습니다. [측정 방법 보기](#메모리-사용량)

Rust로 만든 네이티브 실행 파일 하나로 주 모니터에 위젯을 띄웁니다. 위젯을 클릭하면 한도별 사용률, 초기화까지 남은 시간, 오늘 사용한 토큰 수를 확인할 수 있습니다.

## 실행 화면

Windows 11에서 예시 데이터를 넣고 실행한 화면입니다. 이미지를 클릭하면 고해상도 PNG 원본을 볼 수 있습니다.

<a href="docs/screenshots/horizontal.png"><img src="docs/screenshots/horizontal.png" width="528" alt="네 서비스의 사용률과 초기화까지 남은 시간을 보여 주는 가로 작업표시줄 위젯"></a>

| 세로 작업표시줄과 우클릭 메뉴 | 사용량 상세 창 |
| :---: | :---: |
| <a href="docs/screenshots/vertical-ko.png"><img src="docs/screenshots/vertical-ko.png" width="154" alt="세로 작업표시줄 위젯"></a><br><a href="docs/screenshots/menu-ko.png"><img src="docs/screenshots/menu-ko.png" width="250" alt="표시 언어와 자동 실행을 설정하는 우클릭 메뉴"></a> | <a href="docs/screenshots/details-ko.png"><img src="docs/screenshots/details-ko.png" width="438" alt="5시간 및 주간 사용률, 초기화 시각, 오늘 토큰 수가 표시된 상세 창"></a> |

## 시작하기

1. `AIUsageBar.exe`를 계속 사용할 폴더에 복사합니다. 소스 코드만 있다면 먼저 [빌드](#빌드)하세요.
2. 평소 각 서비스의 CLI를 사용하는 Windows 계정으로 앱을 실행합니다. 별도 설치나 관리자 권한은 필요 없습니다.
3. 기본 표시 언어는 영어입니다. 한국어로 바꾸려면 위젯이나 알림 영역 아이콘을 우클릭하고 **언어 / Language → 한국어**를 선택하세요. 선택 즉시 적용되고 다시 실행해도 유지됩니다.

### Windows 로그인 시 자동 실행

위젯을 우클릭하고 **Windows 로그인 시 자동 실행**을 선택하세요. 체크 표시가 있으면 현재 실행 파일이 등록된 상태입니다. 같은 항목을 다시 선택하면 해제됩니다. 앱을 종료해도 등록 상태는 유지됩니다.

이 설정은 현재 Windows 사용자에게만 적용됩니다. `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 아래에 `AIUsageBar`라는 이름으로 실행 파일의 전체 경로를 등록합니다. 파일을 옮기거나 삭제하기 전에 자동 실행을 해제하세요. 파일을 옮긴 경우 새 위치에서 실행한 후 다시 등록할 수 있습니다.

명령줄에서는 `AIUsageBar.exe --enable-startup`으로 등록하고 `AIUsageBar.exe --disable-startup`으로 해제할 수 있습니다. 두 명령 모두 등록 상태를 변경한 후 종료하며, 성공하면 종료 코드 0을 반환합니다.

### UsageRail에서 업그레이드

AI Usage Bar의 이전 이름은 UsageRail입니다. `AIUsageBar.exe`를 한 번 실행하면 실행 중인 UsageRail을 종료하고, 기존 설정을 이어받으며, 자동 실행 등록을 새 실행 파일로 옮깁니다. 그 후 `UsageRail.exe`와 `%LOCALAPPDATA%\UsageRail` 폴더는 삭제해도 됩니다.

## 작업표시줄 조작법

| 동작 | 기능 |
| --- | --- |
| 왼쪽 클릭 | 사용량 상세 창 열기. 하단의 지표를 클릭하면 위젯 표시 변경 |
| 드래그 | 작업표시줄을 따라 이동. 가로·세로 위치를 따로 기억 |
| 오른쪽 클릭 | 배치, 표시 지표, 언어, 자동 실행 설정. 새로 고침, 위치 복원, 종료 |
| 상세 창에서 F5 / Esc | 즉시 갱신 / 창 닫기 |

**작업표시줄 방향 따라가기**를 선택하면 위·아래 작업표시줄에서는 가로 한 줄로, 왼쪽·오른쪽 작업표시줄에서는 세로 한 열로 표시합니다. **가로 배치**나 **세로 배치**를 직접 선택할 수도 있습니다. AI Usage Bar는 작업표시줄 위에 작은 창을 띄우며 Windows 작업표시줄 자체의 방향은 바꾸지 않습니다. 아이콘을 가리면 빈 곳으로 옮겨 주세요. 작업표시줄과 다른 방향을 직접 고르면 창 일부가 바탕화면 쪽에 표시될 수 있습니다.

## 숫자 읽기

- **38%**는 해당 기간 한도의 38%를 이미 사용했다는 뜻입니다. **5시간 사용률 우선** 또는 **주간 사용률 우선**을 선택할 수 있습니다. 해당 기록이 없거나 만료되면 다른 유효한 한도를 표시합니다.
- **3:45 / 5h**는 5시간 한도가 초기화되기까지 3시간 45분, **2d 4h / 7d**는 주간 한도 초기화까지 2일 4시간이 남았다는 뜻입니다. 마지막 1분은 `0:01`로 표시합니다. 서비스가 초기화 시각을 제공하면 상세 창에서 현지 기준 날짜와 시각도 볼 수 있습니다.
- **오늘 토큰**은 PC의 현지 자정 이후 로컬 CLI 기록에서 집계한 추정치입니다. 한도를 읽지 못하면 이 수치가 표시됩니다. 이 지표를 선택하면 네 서비스 모두 같은 단위로 표시합니다.
- **K / M / B**는 각각 천, 백만, 십억입니다. **0**은 읽을 수 있는 이력이 있으나 오늘 집계된 토큰이 없는 경우도 포함합니다. 읽을 수 있는 값이 없으면 **—**를 표시합니다.

로컬 기록은 약 1분마다 확인하고 Codex, Grok, AGY의 한도는 약 5분마다 조회합니다. **지금 새로 고침**을 선택하면 바로 조회합니다. 상세 창 상단은 앱의 갱신 시각이며 각 서비스 행은 한도 기록의 기준 시각을 보여 줍니다. Codex 조회에 실패하면 실시간 조회나 세션 기록에서 얻은 가장 최근 한도를 유지합니다. Claude의 기록은 CLI가 갱신할 때까지 지연될 수 있습니다.

## 데이터 출처와 개인정보

| 서비스 | 한도 | 로컬 토큰 추정치 |
| --- | --- | --- |
| Codex | `codex app-server`의 `account/rateLimits/read`. 세션의 `token_count.rate_limits`가 더 최신이거나 조회에 실패하면 세션 기록 사용 | `~/.codex/sessions`의 JSONL 누적 토큰 증가량 |
| Claude Code | `~/.claude.json`의 `cachedUsageUtilization` | `~/.claude/projects`의 응답별 입력·출력·캐시 토큰. 동일 메시지 중복 제외 |
| Grok Build | `grok usage --json` | `~/.grok/sessions`의 `updates.jsonl`에 기록된 완료된 턴의 총 토큰 |
| AGY | `agy usage --json`의 Gemini 그룹 | `~/.gemini/antigravity-cli/conversations`의 SQLite 생성 메타데이터. 전체 모델 합산 |

`~`는 Windows 사용자 홈 폴더입니다. `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `GROK_HOME` 설정도 인식합니다. CLI 버전과 계정 자격에 따라 한도 정보가 제공되지 않을 수 있습니다. [Grok의 버전별 지원 안내](https://forum.cursor.com/t/enable-grok-usage-json-for-plan-usage-limits-outside-the-interactive-tui/181335)와 [AGY 사용량 명령 안내](https://antigravity.google/docs/cli/commands/usage/)를 참고하세요.

토큰은 서비스별 캐시 처리 방식, 삭제·압축된 세션, CLI 내부 형식 변경에 따라 실제 청구량과 다를 수 있습니다. AGY의 로컬 합계는 응답 단계와 생성 기록을 순서대로 대조한 근삿값입니다. 웹 및 다른 기기의 사용은 계정 한도에 반영될 수 있으나 이 PC의 로컬 토큰에는 포함되지 않습니다.

AI Usage Bar는 API 키를 따로 요구하지 않으며 로컬 기록을 읽어 메모리에서 집계합니다. Codex, Grok, AGY는 설치된 CLI가 기존 로그인으로 서비스에 한도를 요청할 수 있습니다. 언어, 위치와 표시 설정은 `%LOCALAPPDATA%\AIUsageBar\settings.json`에 저장합니다. 자동 실행 등록은 Windows에서 별도로 관리합니다.

## 메모리 사용량

Windows 11 Pro x64에서 릴리스 빌드를 실행하고 5분 이상 지난 뒤, 자동 갱신을 켠 상태에서 약 1초 간격으로 61회 측정했습니다. `AIUsageBar.exe` 프로세스만 측정했으며 별도로 실행되는 CLI 프로세스는 제외했습니다.

앱 전용 물리 메모리 사용량은 **2.9~3.5 MiB**였으며 평균은 **3.3 MiB**였습니다. 사용량은 세션 기록과 갱신 작업에 따라 달라질 수 있습니다.

같은 방식으로 확인하려면 Windows 성능 모니터에서 `Process(AIUsageBar)\Working Set - Private`을 측정하세요. 바이트 값을 1,048,576으로 나누면 MiB로 환산됩니다.

## 빌드

Windows x64에서 Rust stable MSVC, Visual Studio C++ Build Tools 및 Windows SDK가 필요합니다.

```powershell
cargo test --release --locked
cargo build --release --locked
.\target\release\AIUsageBar.exe
```

x64 MSVC 빌드는 SQLite와 MSVC 런타임을 정적으로 링크합니다. 실행 파일 하나만 복사해 사용할 수 있습니다. Windows 11 x64에서 확인했습니다.
