[English](reference.md) · **한국어**

# 레퍼런스

Autocontest-Harness를 운영하거나 고치는 사람을 위한 레퍼런스다. 하네스를 쓰는 데는 필요 없다. 사용자는 메인 세션과 대화하고, 하네스 코어 `ach`는 에이전트가 부른다. 아래 명령은 `ach <명령>`으로 적었고, 클론의 터미널에서는 `bin/ach <명령>`으로 실행한다. 인터페이스 계약은 [CONTRACT.md](CONTRACT.md), 개요는 [README](../README_ko.md)에 있다.

## `ach` 바이너리

`ach`는 하네스 코어다. 바이너리 하나가 레지스트리, 제출 기록부, 정기 실행 작업을 맡고, 공고를 수집하고, 공모전을 라우팅·실행하고, 승인·점수·페르소나 관문을 지킨다. 부르는 것은 에이전트이고, 사용자는 보통 `bin/ach chat`만 실행한다.

- **설치.** `scripts/install.sh`는 태그가 `v`와 `Cargo.toml`의 버전을 이은 GitHub 릴리스에서 이 플랫폼용 바이너리를 내려받아 릴리스의 `SHA256SUMS`로 확인하고, 클론의 `bin/ach`(git 제외)에 설치한다. 미리 빌드한 대상은 `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`이다. 맞는 파일이 없으면 `cargo build --release --locked`로 소스에서 빌드하고, `scripts/install.sh --from-source`는 소스 빌드를 강제한다. `PATH`는 건드리지 않고, 0.5까지의 버전이 설치한 `$BIN_DIR/harness` 링크(기본 `~/.local/bin`)와 `bin/harness`는 지운다.
- **PATH에 없다.** 하네스가 띄우는 모든 세션(공모전 세션, 메인 세션, 정기 실행)은 `env [ACH_SESSION=<id>] PATH=<클론>/bin:<PATH> <명령>`으로 돌아서, 그 에이전트가 `ach`를 찾는다. omp 확장은 자기를 불러온 omp 세션의 `PATH` 맨 앞에 `<클론>/bin`을 넣는다. Orca automation의 프롬프트에는 바이너리 경로가 적혀 있고, launchd·cron 작업은 경로로 부른다. 그 밖의 에이전트 세션(예: 클론에서 연 Claude Code)은 스킬의 규칙을 따른다. `ach`를 찾지 못하면 `<클론>/bin/ach`를 부른다.
- **어느 클론인가.** `ACH_HOME`이 있으면 그곳, 없으면 실제 바이너리 경로(심볼릭 링크를 풀어서)의 위쪽 폴더 가운데 `harness/prompts/launch.md`가 있는 가장 가까운 곳, 그것도 없으면 빌드한 클론이다. `data/`, 지시문, 에이전트, 스킬을 그곳에서 읽는다. 그 폴더에 `harness/prompts/launch.md`가 없으면 `doctor`, `--help`, `--version`을 뺀 모든 명령이 실행을 거절하고, 그곳에 아무것도 만들지 않는다.

## 손으로 단계 돌리기

메인 세션에 시키면 아래를 모두 대신 한다. 클론의 터미널에서 직접 돌리려면:

```bash
bin/ach init                                 # data/(0700), 예시에서 data/config.json과 data/profile.md(0600), data/logs/를 만든다. 있는 파일은 그대로 두고, 끝에 점검을 돌린다
bin/ach config set workspace tmux            # 점으로 이은 키. 쓰기 전에 설정 전체를 검사한다
bin/ach config set schedule.cron '0 9,21 * * *'
bin/ach config get                           # 적용된 설정 전체(기본값 + 파일). 설정 절 참고
$EDITOR data/profile.md                      # 사용자 정보: 참가 자격과 제출 양식에 들어갈 정보
bin/ach doctor                               # [실패] 줄은 모두 고친다. [경고] 줄은 참고한다
bin/ach install                              # 설정한 러너에 에이전트·스킬·확장 설치(omp: omp plugin link)와 agent_models 적용
bin/ach collect                              # 모든 출처. 또는: bin/ach collect --source dacon --pages 1
bin/ach list --state discovered
# 게이트: 메인 세션(또는 아무 omp 세션)에 id를 주며 ContestGate 실행을 요청하거나,
# omp에서 /contest-gate <id> 프롬프트 템플릿을 쓴다. 에이전트가 gate.json을 쓰고
# ach gate <id> --file gate.json 으로 기록한다
bin/ach show wevity-111674
bin/ach route wevity-111674                  # 폴더 <contests_root>/<Folder>, private 저장소, 작업 공간, CONTEST.md
bin/ach capacity                             # 레벨별 빈 자리, 메모리 예산, 권장 워커 수
bin/ach launch wevity-111674 --dry-run       # 실행하지도 쓰지도 않고 명령·지시문·경고만 출력
bin/ach launch wevity-111674
bin/ach peek wevity-111674                   # 세션 화면이나 로그의 끝
```

`route`에 `--no-repo`나 `--no-workspace`를 붙이면 GitHub 저장소나 작업 공간을 만들지 않는다. 상한이 허용하는 만큼 한꺼번에 실행하려면 `ach tick --auto-launch`를 쓴다. `gate_pass`·`routed` 공모전을 우선순위 순으로 라우팅·실행하고, 자리가 없는 공모전은 `waiting`으로 알린다. 자기 환경 규칙은 `data/local-rules.md`에 적는다([로컬 규칙](#로컬-규칙) 참고).

## 설치 점검(`ach doctor`)

`ach doctor [--json]`은 이 클론, 설정, 부르는 도구, 정기 실행이 준비되었는지 확인한다. 읽기만 하고, 클론을 찾지 못해 다른 명령이 거절하는 곳에서도 돈다. 문제마다 고치는 법을 함께 낸다. `ach init`이 끝에 돌리고, 메인 세션도 시작할 때 돌린다.

- **checkout**: 클론 루트와 그 안의 `harness/prompts/launch.md`.
- **version**: 바이너리를 빌드한 커밋과 클론의 `HEAD`. 문서만 바꾼 커밋은 치지 않는다.
- **os**: macOS 또는 Linux. 그 밖의 시스템은 실패다.
- **config**: `data/config.json`이 읽히고 검증을 통과하는지. 파일이 없으면 경고이고 기본값을 쓴다.
- **registry·ledger**: `data/registry.json`과 `data/submissions.json`이 읽히는지.
- **data 권한**: group이나 other가 `data/`를 읽을 수 있으면 경고.
- **git 작성자 정보**: `git var GIT_AUTHOR_IDENT`가 성공하는지(아니면 실패).
- **gh**: `PATH`에 있고 `gh auth status`가 성공하는지(경고).
- **runner**: 실행 파일이 `PATH`에 있는지(실패), 이 클론으로 설치되었는지(omp는 `omp plugin list --json`, 경고).
- **workspace**: 실행 파일이 `PATH`에 있는지(실패). `orca`면 `orca_repo_path`가 `orca repo list`의 Orca 프로젝트인지(실패, 고치는 법은 `orca repo add --path <경로>`).
- **agent_models**: `agent_models`의 이름이 모두 `agents/`의 에이전트인지(아니면 실패, 고치는 법은 `ach config unset agent_models.<이름>`). 러너가 지금 적용한 모델을 알려 주면, 설정과 다를 때 경고이고 고치는 법은 `ach install`이다. 비어 있으면 ok이고 에이전트마다 기본 역할 모델을 쓴다.
- **contests_root**: 있고 쓸 수 있는지.
- **profile**: 있고, 권한이 0600이며, 예시 자리표시가 남아 있지 않은지(경고).
- **memory**: 쓸 수 있는 메모리를 읽을 수 있는지(경고).
- **schedule**: 설정한 스케줄러에 정기 실행이 설치되어 설정과 맞고, 다른 스케줄러에는 걸려 있지 않은지(경고).

텍스트 출력은 점검마다 `[ok]`, `[경고]`, `[실패]` 가운데 한 줄, 문제 아래 고치는 법 한 줄, 마지막 집계 `실패 n건, 경고 m건`이다. JSON은 `{"checks": [{name, level, detail, fix?}]}`이고 `level`은 `ok`, `warn`, `fail` 가운데 하나다. 실패가 하나라도 있으면 종료 코드 1이고, 경고만 있으면 0이다.

## omp 확장

이 저장소는 omp 확장 패키지다. `omp` 러너로 `ach install`을 실행하면 `omp plugin link <저장소>`가 돌고, omp가 확장 파일과 함께 관례 위치의 스킬, 프롬프트 템플릿(`commands/`), 에이전트를 읽는다.

| 이름 | 종류 | 하는 일 |
|---|---|---|
| `/contest` | 명령 | 보드 요약: 상태별 건수, 제출 승인·계획 검수 대기, 보류 질문, 7일 안에 마감하는 진행 중 공모전, 용량 |
| `/contest <id>` | 명령 | 공모전 하나의 요약 |
| `/contest-chat` | 명령 | 메인 인터페이스 세션 여는 법과 바이너리 버전 |
| `/contest-gate <id>` | 프롬프트 템플릿(`commands/contest-gate.md`) | 레지스트리 항목 하나를 `ContestGate`로 거르고 결과를 요약한다 |
| `/contest-init` | 프롬프트 템플릿(`commands/contest-init.md`) | [INIT.md](../INIT.md)대로 사용자와 하네스 설정을 마치고, `ach doctor` 결과와 남은 할 일을 알린다 |

<p>표 1. 확장이 등록하는 명령</p>

확장은 모든 정보를 `ach ... --json`에서 얻는다. 바이너리는 `ACH_BIN`, 클론의 `bin/ach`, `target/release/ach`, `target/debug/ach`, `PATH`의 `ach` 순으로 찾는다. omp가 확장을 불러올 때 omp 프로세스의 `PATH` 맨 앞에 클론의 `bin/`을 넣어, 그 세션의 에이전트가 `ach`를 부를 수 있게 한다. 확장은 페르소나를 넣지 않는다.

## 수집 출처

출처 하나가 `src/sources/`의 모듈 하나다.

| 이름 | 사이트 | 방식 | 비고 |
|---|---|---|---|
| `linkareer` | 링커리어 | HTML | 목록 페이지의 Next.js `__NEXT_DATA__`를 읽는다. 마감 시각까지 들어 있다. 첫 쪽만 읽는다 |
| `wevity` | 위비티 | HTML | 목록에 마감이 없어 새 항목만 상세를 연다 |
| `thinkcontest` | 씽굿 | API | 내부 JSON 목록 API. 접수중과 접수예정을 따로 읽는다 |
| `allcon` | 올콘 | API + HTML | 내부 JSON 목록과 새 항목의 HTML 상세 |
| `contestkorea` | 콘테스트코리아 | HTML | 목록과 상세 페이지. 접수가 끝난 행은 거른다 |
| `detizen` | 대티즌 | API | 사이트의 공개 publishable key로 Supabase REST를 읽는다 |
| `campuspick` | 캠퍼스픽 | API + HTML | 내부 목록 API와 새 항목 상세의 `__INITIAL_STATE__` |
| `allforyoung` | 요즘것들 | API | 공개 JSON API. 마감은 상세 API에서 가져온다 |
| `dacon` | 데이콘 | HTML + API | 목록 페이지의 Nuxt 데이터와 상세 API(참가 신청·제출 마감) |
| `devpost` | Devpost | API + HTML | 공개 JSON API, 온라인 해커톤만. 상세 페이지는 Cloudflare에 자주 막히며 우회하지 않는다 |
| `kaggle` | Kaggle | API | 상금과 UTC 마감이 들어 있는 내부 목록 API. Getting Started와 Community 대회는 뺀다 |

<p>표 2. 기본 수집 출처</p>

두 곳은 일부러 넣지 않았다. 캠퍼스몬은 robots.txt가 `Disallow: /`이고, AIConnect는 2026-07-31에 서비스를 종료했다. 마감은 모두 KST(`+09:00`)로 저장한다. 출처가 날짜만 주면 그날 23:59 KST로 두고, 정확한 시각은 게이트가 공식 공고에서 다시 확인한다.

수집 규칙:

- 상세 페이지를 읽지 못해도 그 공고를 버리지 않는다. 목록 행을 그대로 두고(마감은 목록 값, 없으면 비움) 메모 `상세 실패: <오류>`를 붙여 게이트가 다시 확인하게 한다.
- 같은 사이트의 공고는 제목으로 병합하지 않는다. 한 사이트에서 id가 다르면 다른 공모전이다. URL이 같으면 그대로 병합한다.
- 제목에 남은 숫자 토큰이 다르면(ARC-AGI-2와 ARC-AGI-3, Track 1과 Track 2) 비슷한 제목으로 보지 않는다. 한쪽에만 있는 숫자(상금 등), 연도, 회차는 일치 판정을 가르지 않는다.
- 수집한 id는 `[a-z0-9-]+`여야 한다. 아니면 건너뛰고 `errors`에 알린다. 제목과 주최는 한 줄로 만든다. 제어 문자와 보이지 않는 문자를 지우고 공백을 하나로 줄이며, 레지스트리에도 같게 적용한다.
- HTTP 요청의 제한 시간은 30초이고, 같은 사이트에 보내는 요청은 1초 이상 간격을 둔다. 시간 초과, I/O·연결·DNS 오류, 429, 5xx는 2초, 6초 뒤에 다시 시도한다(모두 세 번). 숫자로 된 `Retry-After`가 30초 이하이면 따르고, 그보다 길면 다시 시도하지 않는다. 그 밖의 4xx는 바로 실패한다. 오류 메시지는 URL로 시작한다.
- 수집 중 패닉이 난 출처는 `<이름>: 수집 중 패닉: <메시지>`로 알리고, 다른 출처는 계속 수집한다.

## 설정

설정은 [`src/config.rs`](../src/config.rs)의 기본값 위에 `data/config.json`을 덮어 읽는다. 적지 않은 키는 기본값을 그대로 쓴다. 사전 값 키(`model_by_level`, `runner_args`, `persona`, `schedule`, `agent_models`, `cleanup`)는 적은 항목만 덮는다. `{"runner_args": {"omp": []}}`은 omp 인자만 바꾸고 다른 러너의 기본값은 그대로 둔다. 레벨 키는 문자열 `"1"`~`"5"`다.

`ach config`는 파일을 열지 않고 설정을 읽고 바꾼다. 키는 점으로 이은 경로다(`schedule.cron`, `agent_models.ContestJudge`, `model_by_level.3`). `set`은 값이 JSON으로 읽히면 JSON으로(숫자, `true`/`false`, `null`, `"..."`, `[...]`, `{...}`), 아니면 문자열로 받고, 설정 전체를 검사한 뒤에야 파일을 쓴다(원자적으로, 권한 0600). 틀린 값은 거절하고 파일은 그대로 둔다. `unset`은 파일에서 키를 지워 기본값으로 되돌린다. `get`은 적용되는 값(기본값 + 파일)을 보여 주고, 키가 없으면 설정 전체를 보여 준다.

```bash
ach config path                          # 설정 파일 경로
ach config get schedule                  # 적용되는 값
ach config set max_running 5            # 숫자 5로 읽는다
ach config set github_org my-org         # JSON이 아니므로 문자열로 읽는다
ach config unset max_running            # 기본값으로 되돌린다
```

설정 파일은 읽을 때 검증하고, 설정 오류는 모두 파일 경로로 시작한다. 모르는 키는 거절한다(`unknown field ...`). `persona`와 `schedule` 안도 같다. `runner`는 코어에 든 어댑터 이름, `workspace`는 `orca`·`tmux`·`headless`·`terminal`, `schedule.scheduler`는 `orca`·`launchd`·`cron` 가운데 하나여야 한다. `schedule.cron`과 `schedule.scout_hours`(cron의 시 칸, 0~23, 비워도 된다)는 해석되어야 한다. 레벨별 키는 `"1"`~`"5"`만 쓴다. 메모리 값은 유한한 0 이상의 수, `ram_gb_per_worker`는 0보다 큰 수, `collect_pages`는 1 이상이어야 한다.

| 키 | 기본값 | 설명 |
|---|---|---|
| `github_org` | `""` | `ach route`가 `gh`로 공모전마다 private 저장소를 만드는 GitHub 조직 또는 사용자. 비워 두면 `gh`에 로그인한 계정에 만든다 |
| `contests_root` | `"~/contests"` | 공모전마다 폴더 하나를 두는 곳. `dedupe-check`는 `<contests_root>/*/README.md`와 `<contests_root>/.shared/existing_contests.md`도 읽는다 |
| `orca_repo_path` | `null`(= `contests_root`) | Orca에 등록된 git 저장소. 공모전 작업 공간은 이 저장소의 worktree로 만든다 |
| `runner` | `"omp"` | 공모전 세션·정기 실행·메인 세션에 쓸 러너 어댑터(에이전트 하네스). 코어에는 `omp`와 `claude`(Claude Code)가 있다. [러너 어댑터 추가](../README_ko.md#러너-어댑터-추가) 참고 |
| `workspace` | `"orca"` | 공모전 세션을 돌릴 곳: `orca`, `tmux`, `headless` |
| `model_by_level` | `{}` | 레벨별 모델 id. 러너의 모델 지정 인자로 넘긴다(omp는 `--model`). 항목이 없는 레벨은 러너 기본값(omp는 전역 `modelRoles`)을 쓴다 |
| `runner_args` | `{"omp": [], "claude": ["--permission-mode", "auto"]}` | 러너 이름별로, 그 어댑터의 모든 명령에 붙이는 인자 |
| `max_running` | `6` | 창: 모든 레벨을 합쳐 동시에 진행하는 공모전 수. 세션 시작을 막는 유일한 상한이고, 메모리·토큰 상태는 알리기만 한다. `0`이면 실행을 모두 멈춘다 |
| `ram_reserve_gb` | `8` | 사용자가 쓰는 앱 몫으로 남겨 두는 메모리. 메모리 예산은 쓸 수 있는 메모리(macOS는 `vm_stat`의 free + inactive + speculative, Linux는 `/proc/meminfo`의 `MemAvailable`)에서 이 값을 뺀 것이다 |
| `ram_gb_per_worker` | `1.5` | 세션 안 워커 하나가 쓰는 메모리. 권장 워커 수의 상한을 정한다 |
| `max_workers` | `6` | 세션 하나에 권장하는 병렬 워커 수의 상한 |
| `primary_provider` | `"anthropic"` | 토큰 사용 속도 계산의 기준이 되는 모델 공급자 |
| `collect_pages` | `3` | `collect`와 `tick`이 출처마다 읽는 목록 쪽수의 기본값(1 이상) |
| `collect_skip` | `[]` | 끌 출처 이름 목록. 예: `["devpost", "kaggle"]` |
| `auto_launch` | `false` | `true`면 `ach tick`이 통과한 공모전을 용량만큼 라우팅·실행한다. 게이트 판정을 믿을 수 있을 때까지는 꺼 둔다 |
| `gate_batch` | `16` | 정기 실행 한 번에 병렬로 게이트하는 `discovered` 공모전 수의 상한. 실제 수는 `primary_provider`의 토큰 사용 속도로 정한다: mode가 maxing이면 이 값 전부, steady면 절반, conserve면 4개, throttle이면 0개 |
| `final_rounds` | `3` | 채점·개선 회차 예산(1 이상). 회차는 앞선 `draft`·`final`이 검토하지 않은 파일 내용(SHA-256)을 검토한 `draft`·`final` 채점 하나다. 이만큼 쌓이면 목표 미만이어도 `ready`인 최근 `final`로 점수 관문을 넘는다. `ach score --stage final`이 그때의 값을 기록에 남기므로 바꾸면 다음 `final` 기록부터 적용된다 |
| `main_model` | `null` | 메인 세션(`ach chat`)의 모델(러너의 모델 지정 문법). `null`이면 러너 기본값을 쓴다. 공모전 세션과 정기 실행에는 쓰지 않는다 |
| `persona.enabled` | `false` | 메인 세션에 운영자 페르소나를 넣을지. 공모전 세션에는 넣지 않는다 |
| `persona.file` | `"data/persona.md"` | 페르소나 글 파일(git 제외). 예시는 `data/persona.example.md` |
| `persona.call_user` | `""` | 페르소나가 사용자를 부르는 말. 페르소나 검사 대상에도 들어간다 |
| `persona.guard_terms` | `[]` | 결과물과 커밋 메시지에 있으면 안 되는 낱말: 페르소나 이름, 호칭, 말투 표지 |
| `schedule.cron` | `"0 */6 * * *"` | 정기 실행 시각. 이 컴퓨터의 현지 시각 기준 다섯 칸 cron 식(분 시 일 월 요일)이다. `ach schedule install`이 적용한다 |
| `schedule.scheduler` | `"orca"` | 정기 실행을 띄우는 것: `orca`(러너의 Orca 에이전트를 띄우는 Orca automation), `launchd`(`ach autorun`을 띄우는 launchd 작업, macOS 전용), `cron`(`ach autorun`을 띄우는 사용자 crontab 항목) |
| `schedule.scout_hours` | `"0-5"` | 정기 실행이 `ContestScout` 웹 검색까지 하는 현지 시각. cron의 시 칸처럼 쓴다(`0-5`, `0,12`, `*`). 비우면 하지 않는다. 판정은 `ach tick`이 `scout`로 알린다 |
| `agent_models` | `{}` | 하네스 에이전트(`agents/<이름>.md`)마다 쓸 모델. 러너 문법으로 쓴다(omp: `provider/model:effort` 또는 `@역할`). `ach install`이 러너에 적용하고, `null`은 하네스가 전에 적용한 선택을 지운다. 없는 에이전트 이름은 `install`이 거절하고 `doctor`가 실패로 알린다. [에이전트별 모델](../README_ko.md#에이전트별-모델) 참고 |
| `delegation` | `{"enabled": false, "granted_at": "", "note": "", "contest_ids": [], "allow_personalization": false, "video_score_exempt": false, "concept_selection": false}` | 제출 승인 상시 위임. 기본은 꺼져 있다. `enabled: true`는 `granted_at`과 `note`가 비어 있지 않아야 받아들인다. `contest_ids`가 비면 모든 공모전, 아니면 그 id만이다. `allow_personalization`은 위임 승인 뒤 기존 개인 항목과 기존 서명을 별도 최종 사본에 넣는 것을, `video_score_exempt`는 영상 공모전의 위임 승인에서 점수 조건 면제를, `concept_selection`은 창작물 콘셉트 카드 선택 위임을 켠다. 참가비, 새 계정, 새 동의, 새 서명, 레벨 5 계획 승인은 위임되지 않는다. 위임 승인에는 공식 규칙 추적과, 레벨 2 이상(영상 면제 제외)에서 검증된 독립 평가에 묶인 최종 점수가 더 필요하다([0.8.0 지속 작업 흐름](#080-지속-작업-흐름) 참고). 공모전 세션은 바꿀 수 없다. 철회는 `ach config set delegation.enabled false`이고, 철회하면 아직 쓰지 않은 위임 승인으로는 제출 의도·`submission start`·`ach profile show`를 할 수 없다. 이미 시작했거나 확인된 제출 기록은 그대로 남는다. [CLI가 강제하는 승인](../README_ko.md#cli가-강제하는-승인) 참고 |
| `cleanup` | `{"remote_assets": false, "purge": false}` | `ach clean`과 `ach tick`의 정리 순회가 끝난 공모전을 정리하는 방식. `cleanup.remote_assets: true`면 git이 추적하지 않는 제출본을 `data/archive/<id>/`에 복사하는 대신 공모전 저장소의 GitHub 릴리스 `ach-submission`에 올린다(github.com 저장소만, 로그인한 `gh` 필요). `.private/`와 개인 항목 사본은 그대로 로컬 보관에 둔다. `cleanup.purge: true`면 폴더를 휴지통으로 옮기지 않고 완전히 지우며, 정리 순회도 이 값을 따른다. 기본값은 0.10.0 이전 동작과 같다. [제출 뒤 정리](#제출-뒤-정리) 참고 |
| `new_work_frozen` | `false` | 새 작업 동결. `true`면 `collect`, `add`, `gate`, `route`, `launch`(`--force`도), `tick`의 수집·자동 실행, 대기열 컨트롤러의 새 시작을 거절한다. 체크포인트, 재조정, 진행 중 공모전 복구, 승인, 제출 트랜잭션, 정리는 그대로 된다. 사용자(또는 사용자의 직접 지시를 받은 메인 세션)만 `ach config set new_work_frozen true\|false`로 바꾸고, 풀어도 대기 중인 공모전을 저절로 시작하지 않는다 |

<p>표 3. 설정 키</p>

`ach capacity`의 계산 방식:

- **토큰 사용 속도.** `omp usage --json`이 알려 주는 사용 한도 창마다 pace = 남은 한도 비율 ÷ 남은 시간 비율을 구한다. 가장 빠듯한 창을 기준으로 pace가 1.5 이상이면 `max_workers`(maxing), 1~1.5면 그 절반(steady), 1 미만이면 그보다 줄인다(conserve). 남은 한도가 10% 이하이면 워커 1명만 권장하고 경고한다(throttle). 정기 실행의 게이트 수는 줄지만 창 안에서는 세션을 띄운다.
- **메모리.** 메모리 예산은 세션 안 권장 워커 수를 정하는 데만 쓰고 세션 시작을 막지 않는다. 쓸 수 있는 메모리는 macOS에서 `vm_stat`, Linux에서 `/proc/meminfo`의 `MemAvailable`로 읽는다. memory pressure가 `warning` 이상이면 `warnings`로 알린다. macOS는 memory pressure 수준을, Linux는 `/proc/pressure/memory`의 `some avg10`을 본다(10 이상 `warning`, 40 이상 `critical`, 파일이 없으면 알 수 없음). 메모리를 읽을 수 없으면 `ach capacity --json`이 `ram.basis: "unavailable"`, null인 `ram.available_gb`·`ram.budget_gb`, 경고를 낸다. 평소에는 `ram.basis`가 `"measured"`다.
- **창.** 세션 시작을 막는 것은 `max_running` 하나다. `running`과 `plan_review` 공모전을 진행 중으로 센다.

## CLI 명령

모든 명령은 `--json`을 받는다. CLI 메시지와 `BOARD.md`는 한국어다. 종료 코드: `0` 성공, `1` 오류(이유는 표준 오류로 낸다. 페르소나·점수 관문 거절과 제출 준비 기록·위임 승인·제출 검사의 거절도 포함), `2` 사용법 오류(인자 해석기가 알리는 잘못된 인자), `3` 중복 후보 있음(`dedupe-check`, `--force` 없는 `add`), `4` 페르소나 흔적 있음(`check`).

| 명령 | 하는 일 |
|---|---|
| `ach --version` | 버전과 바이너리를 빌드한 커밋을 보여 준다: `<버전> (<12자리 sha>)` |
| `ach doctor` | 클론, 설정, 도구, 정기 실행을 점검한다. 실패가 하나라도 있으면 종료 코드 1. [설치 점검](#설치-점검ach-doctor) 참고 |
| `ach init` | 새 클론에 필요한 것을 만든다: `data/`(0700. 이미 있는 `data/`를 다른 사용자가 열 수 있으면 0700으로 좁힌다), 커밋된 예시에서 `data/config.json`과 `data/profile.md`(0600), `data/logs/`. 있는 파일은 그대로 둔다. 끝에 점검을 돌린다. JSON은 `{created: [...], kept: [...], tightened: [...], checks: [...], next: "<루트>/INIT.md"}`. 종료 코드 0 |
| `ach config path` | 설정 파일 경로(`data/config.json`)를 보여 준다 |
| `ach config get [KEY]` | 점으로 이은 키의 적용되는 값(기본값 + 파일), 또는 설정 전체를 보여 준다 |
| `ach config set <KEY> <VALUE>` | 점으로 이은 키를 정한다. 값은 JSON으로 읽히면 JSON, 아니면 문자열이다. 파일을 쓰기 전에 설정 전체를 검사하고(원자적 쓰기, 0600), 틀린 값은 거절하며 파일은 바뀌지 않는다 |
| `ach config unset <KEY>` | 파일에서 키를 지워 기본값으로 되돌린다. 파일에 없는 키면 오류다 |
| `ach agents` | `agents/*.md`의 에이전트를 보여 준다: 이름, 설명, 기본 모델(frontmatter `model`), `agent_models`에서 고른 모델, 러너가 지금 적용한 모델. JSON은 `[{name, description, default_model: [...], configured, applied}]` |
| `ach collect [--source <이름>\|all] [--pages N]` | 새 공고를 모아 사이트 간 중복을 병합하고, 새 공모전을 `discovered`로 넣는다. `--pages`(기본 `collect_pages`)는 1 이상이어야 한다 |
| `ach add --title T --url U [--org O] [--deadline D] [--source scout\|manual] [--note N] [--force]` | 공모전 한 건을 넣는다. URL은 http(s)여야 한다. `--deadline`은 `YYYY-MM-DD`(`YYYY-MM-DDT23:59+09:00`으로 저장) 또는 `YYYY-MM-DDTHH:MM[:SS]+09:00`을 받는다(`24:00`은 23:59로 읽고, 다른 오프셋은 거절한다). 이미 있는 id면 `-2`, `-3` 같은 꼬리를 붙인다. 중복으로 보이면 새로 만들지 않고 후보를 알려 준다 |
| `ach add --from-file <json> [--source scout\|manual] [--force]` | JSON 객체 하나나 `{title, url, org?, deadline?, source?, note?, categories?}`의 배열을 넣는다. 무엇이든 쓰기 전에 모든 항목을 검증하고, 잘못된 항목이 있으면 `<경로>: [i] ...`로 파일 전체를 거절한다. JSON 출력은 `{"added": [...], "duplicates": [{title, url, matches}]}`다. 중복 후보로 보류한 항목이 하나라도 있으면 종료 코드 3 |
| `ach dedupe-check ["<제목>"] [--id ID] [--url U] [--org O] [--deadline D]` | 제출 기록부, 레지스트리, 공모전 폴더에서 같은 공모전을 찾는다. 기록부 일치는 `kind: submitted`로 맨 앞에 둔다. `--id`를 주면 그 항목은 대조에서 빼고 그 항목의 제목·URL·주최·마감을 쓰므로(플래그가 우선) 제목을 생략할 수 있다 |
| `ach list [--state S] [--type T]` | 마감 순으로 목록을 보여 준다 |
| `ach show <id>` | 레지스트리 항목 하나를 보여 준다 |
| `ach gate <id> --file gate.json` | 게이트 결과를 기록하고 `gate_pass`·`rejected`·`hold` 가운데 하나로 옮긴다 |
| `ach gate-criteria <id> --file <정정 gate.json> --expected-revision N [--expected-request 토큰] [--criteria-key K \| --assumed-criteria] [--dry-run]` | `running`·`plan_review`·`awaiting_approval` 공모전의 게이트 기록에서 비어 있는 `criteria`만 채운다(이 단계에서는 `ach gate`를 다시 기록할 수 없고, 빈 기준은 `ach evaluation prepare`가 거절한다). 파일은 기록된 게이트에서 `criteria`만 채운 사본이다. 다음 조건을 모두 만족할 때만 쓴다: 공모전 세션 밖에서 실행, 제출 기록과 해소되지 않은 제출 시도 없음, 작업 판과 요청 토큰이 넘긴 값과 같음(토큰이 없는 항목에는 `--expected-request`를 주지 않는다), 기록된 기준이 비어 있고 다른 필드는 같음, 기준 행이 수락된 규칙 판 `criteria` 범주의 구조화된 행 `{stage?, name, weight?}`과 같고 원문 스냅숏 해시가 보관 때와 같음, 기록된 모든 점수가 같은 기준 행을 씀, 이번 승인 대기에 제출 승인 기록 없음, 독립 평가 패킷·평가 기록 없음. 공식 규칙이 부문·트랙마다 다른 기준을 두면(부문마다 `key`가 다른 `criteria` 규칙 하나씩) `--criteria-key K`로 출품 부문을 고른다: `key`가 `K`(영문자·숫자·`.`·`_`·`-`)인 수락된 `criteria` 규칙이 정확히 하나이고, 그 규칙의 모든 원소가 구조화된 행이며, 기준 행이 그 규칙의 행 전부와 같아야 한다. 부문 기준의 일부, 여러 부문의 행을 섞은 것, 어느 규칙에도 없는 행은 거절하고, 다른 부문의 규칙은 그대로 둔다. 이 옵션이 없으면 수락된 `criteria` 규칙 전체의 행을 한 목록으로 대조하고, 거절 사유에 고를 수 있는 `key`가 나온다. 공고가 심사기준·배점을 공개하지 않았고 수락된 규칙이 그렇게 적었으면(수락된 `criteria` 규칙이 하나 이상이고 어느 것에도 구조화된 행이 없음) `--assumed-criteria`로 기록된 모든 점수가 쓴 기준 행을 내부 평가용 가정으로 채운다: 모든 행에 배점이 있고 같은 심사 단계 안의 배점이 같아야 하며(배점 미공개 때의 게이트 규칙), 사본은 `reasons` 끝에 `"[가정] 배점 미공개, 균등 배분"` 한 줄을 더하고, 요청은 독립 평가만 빼고 승인할 수 있어야 한다(`awaiting_approval`, 파일 해시가 그대로인 지금 작업 판의 제출 준비 기록, 그 파일을 검토한 `ready` 최종 점수). 이렇게 채운 항목은 작업 판마다 제출 준비 기록의 파일 전부를 원본으로 한 `independent_final` 패킷 하나와 그 평가 기록 하나만 받는다. `gate.criteria`와 폴더의 `.harness/gate.json`을 고치고 변경 내용(`basis`가 `official_rules` 또는 `assumed_equal_weights`, `criteria_key`, 인용한 규칙)을 `extra.gate_amendments`에 더하며 같은 상태의 `history` 표시를 남긴다. 상태·작업 판·요청 토큰은 그대로다. `--dry-run`은 검사만 하고 아무것도 쓰지 않는다 |
| `ach route <id> [--folder 이름] [--no-repo] [--no-workspace]` | 사전 점검을 거친 뒤 폴더·저장소·작업 공간·`CONTEST.md`를 만들고 `routed`로 옮긴다. 실패한 뒤 다시 실행하면 이어서 한다. 제출 기록부에 있는 공모전은 거절한다. [라우팅과 실행](#라우팅과-실행) 참고 |
| `ach launch <id> [--dry-run] [--force]` | 설정한 러너를 설정한 작업 환경에서 레벨 지시문으로 띄우고 `running`으로 옮긴다. 그 레벨에 빈 자리나 메모리가 없으면 거절한다(`--force`로만 넘긴다). `--dry-run`은 아무것도 쓰지 않고 명령과, 러너·작업 환경 실행 파일이 없을 때의 경고를 보여 준다. JSON에는 `prompt`(실제 실행이 쓸 경로), `prompt_text`, `warnings`가 있다 |
| `ach peek <id> [--lines N]` | 세션 화면이나 로그의 마지막 N줄(기본 40)을 보여 준다 |
| `ach check <id>` | 공모전 폴더와 커밋 메시지에서 페르소나 흔적을 찾는다 |
| `ach transition <id> <상태> [--note N \| --note-file F] [--by 누가] [--persona-ok 사유] [--score-ok 사유]` | 전이 규칙, 승인 규칙, 점수 관문, 페르소나 검사를 지키며 상태를 옮긴다. `plan_review → running`(`approve`만), `→ submitted`(`submit`만), `submitted`·`followup_pending → running`(`resume`만)은 거절한다. 레벨 2 이상의 `→ awaiting_approval`은 지금 작업 판의 최근 `final`이 `ready`이고 파일이 그대로여야 하며, 목표 미만은 채점·개선 회차(새 파일 내용을 검토한 `draft`·`final` 채점. 재채점·되돌린 원고·기획 채점·작업 판 변경은 늘리지 않고, 작업 판 변경으로 초기화되지도 않는다)가 `final_rounds`회 미만인 동안만 막는다. `--score-ok`는 이력 항목에 타입이 있는 점수 미달 표시를 남긴다. 인정되는 것은 이 표시뿐이고, 그것도 사용자 승인에서만 통한다. 위임 승인에서는 통하지 않고(점수만으로 관문을 넘게 되면 표시는 아무것도 막지 않는다), 노트 문구로는 점수 관문을 넘을 수 없다. 그 공모전의 세션(`ACH_SESSION` = `<id>`) 안에서 `followup_pending`·`closed`·`skipped`·`duplicate`로 옮기면 상태를 저장한 뒤 마지막 단계로 그 세션과 작업 공간을 닫는다. 폴더는 그대로 둔다 |
| `ach readiness <id> [--file F] [--personalized]` | `--file`이 없으면 지금 제출 준비 기록을 보여 준다. `--file`이 있으면 다섯 필드 `submission_ready`, `needs_user_input`, `blockers`, `artifacts`(`[{path, sha256}]`, 공모전 폴더 안의 일반 파일이고 해시가 지금 파일과 같아야 하며, 레벨 2 이상은 최근 `final` 점수의 `artifacts` 안), `followup_required`와 `destination`(공식 제출 URL 또는 메일 주소 그대로. 0.8.0부터 새 제출 의도에 필요)을 검사해 지금 작업 판에 기록한다. `running`·`awaiting_approval`에서만 되고, 새로 기록하면 이전 기록에 대한 승인은 효력을 잃는다. `--personalized`는 유효한 제출 승인 뒤 승인된 별도 최종 사본을 기록한다. 파일에 `personalization_of`(승인된 `request_token`)를 더하고, `artifacts`의 개인 항목 사본마다 `source`(채운 승인된 원본의 상대 경로)를 적는다. 바뀌지 않은 원본은 `source` 없이 자기 경로와 해시로 적어도 된다. 승인된 원본 하나하나가 정확히 한 번씩 대응해야 하고 사본이 원본을 덮어쓰면 안 된다. `followup_required`와 `destination`은 승인된 기록과 같아야 한다(바꾸려면 일반 제출 준비 기록을 다시 남기고 새로 승인받는다). 위임 승인이면 `delegation.allow_personalization`도 켜져 있어야 한다 |
| `ach approval-status <id>` | `{id, revision, request_token, submit_approval_valid, eligible, reasons, readiness, latest_final}`와 페르소나·위임 정책 검사를 보여 준다. 0.8.0부터 `reasons`에 규칙 코드(`rules_pending_review`, `rules_gate_invalidated`, `rules_plan_invalidated`, `rules_final_invalidated`, 위임 승인에만 `rules_untracked`), 위임 승인의 독립 평가 코드(`independent_final_missing`, `independent_final_stale`), 제출 시도 코드(`submission_intent_pending`, `submission_dispatching`, `submission_unknown`)가 들어갈 수 있다 |
| `ach approve <id> (--note N \| --note-file F) [--by 누가]` | 사용자의 승인을 기록한다. `plan_review`에서는 `plan` 승인을 남기고 `running`으로 옮기며, `awaiting_approval`에서는 지금 작업 판·제출 준비 기록·점수에 묶인 `submit` 승인을 남긴다(상태는 그대로). `ACH_SESSION`이 있으면, 곧 공모전 세션 안에서는 거절한다 |
| `ach approve <id> --delegated --expected-request 토큰 (--note N \| --note-file F)` | 설정 `delegation` 범위 안의 위임 `submit` 승인. 메인 세션이 `approval-status`의 `request_token`으로 실행한다. 레지스트리 잠금 안에서 자격, 페르소나 검사, 위임 범위, 토큰을 다시 확인하고 하나라도 어긋나면 기록하지 않는다. 계획 승인은 할 수 없고, `--score-ok` 점수 미달은 받아들이지 않는다(영상 공모전은 `video_score_exempt`일 때만 면제). 공모전 세션 안에서는 거절한다 |
| `ach handoff [<id>] [--dry-run] [--resend-request 토큰] [--trigger 이름]` | 위임 인계. 상시 위임이 그 공모전을 포함하고 `approval-status`가 `eligible`이면 위임 승인을 기록하고(윗줄과 같은 검사·토큰 대조) 기록된 공모전 세션에 `orca orchestration send`로 알린다. id가 없으면 `awaiting_approval` 전부를 본다. `ach transition … awaiting_approval`, `ach readiness --file`, `ach score --file`, `ach rules review`·`acknowledge`가 성공한 직후와 `ach tick`에서도 실행된다. 요청마다 기록이 있어 같은 요청을 두 번 승인·인계하지 않고, 같은 제출물의 토큰만 바뀌면 승인만 다시 기록한다(`reapproved`). 접수 개시 일시(`submission_opens_at`) 전에는 아무것도 하지 않는다. 결과의 `display`가 사람에게 보일 상태다. 공모전 세션 안에서는 `--dry-run`만 된다. [위임 인계](#위임-인계) 참고 |
| `ach submission intent <id> --file F` | 제출 의도를 기록한다: `{"method": "form\|email\|site", "destination": "<승인된 제출 준비 기록의 destination과 같은 값>", "expected_request": "<request_token>"}`. 승인·규칙·파일 해시를 다시 확인하고 승인된 `artifacts`·작업 판·규칙 기준을 새 `attempt_id`(`a1`, `a2`, …)에 묶는다. 같은 요청은 같은 시도를 돌려주고, 다른 요청이나 `dispatching`·`unknown` 시도가 있으면 거절한다 |
| `ach submission start <id> --attempt A` | 외부 발송 전에 의도를 `dispatching`으로 옮겨 저장한다. 승인·토큰·제출처·파일·규칙·작업 판을 다시 확인한다. 두 번째 시작은 늘 실패하고(종료 코드 1) 다시 보내도 된다는 뜻이 아니다 |
| `ach submission unknown <id> --attempt A --file F` | 발송 결과를 모름을 기록한다(`{"attempt_id", "reason": "timeout\|response_lost\|crash\|ambiguous_response\|other", "observed_at", "evidence"?}`, `dispatching`에서만). 새 의도와 재발송을 막는다 |
| `ach submission resolve <id> --attempt A --file F` | 접수되지 않았다는 긍정 증거를 기록한다(`{"attempt_id", "verified_not_submitted": true, "source": "portal_listing\|organizer_reply\|mailbox_search", "observed_at", "artifacts"}`, `.private/` 아래 증거 하나 이상, `dispatching`·`unknown`에서). 이것만 새 의도를 다시 연다. `--force`는 없다 |
| `ach submission status <id>` | `{tracked, unresolved, latest, attempts, blockers, review_needed}`. 접수 문구·제출처·증빙 내용은 내지 않는다 |
| `ach submit <id> --attempt A --file <proof.json>` | 시작한 시도를 접수 증빙으로 확인하고 `submitted`로 옮긴다(이리로 가는 유일한 길). 같은 쓰기에서 제출 기록부에도 더한다. 증빙: `{"attempt_id", "receipt": "<접수 번호·참조 한 줄>", "source": "confirmation_page\|receipt_email\|portal_listing\|organizer_reply", "observed_at", "destination", "submitted_sha256": [...], "artifacts": [{path, sha256}]}`. `dispatching`·`unknown` 시도만 받고 `intent`는 거절한다. 증빙 파일은 `.private/submissions/<A>/`에 읽기 전용 사본으로 남고 메타데이터에는 접수 참조와 해시만 남는다. 같은 증빙으로 다시 실행하면 빠진 기록부 기록만 되살리고, 다른 증빙은 거절한다. 그사이 작업 흐름이 바뀌었으면 증빙과 기록부는 남기되 상태는 바꾸지 않고 `review_needed`를 낸다 |
| `ach score <id> --stage plan\|draft\|final --file <judge.json> [--note N \| --note-file F]` | `ContestJudge` 점수를 지금 작업 판에 기록한다. 기준은 `gate.json`과 정확히 같아야 하고(심사 단계, 이름, 공개 배점), 배점은 0보다 크며, 심사 단계와 이름이 겹치면 안 되고, `total`은 환산한 합과 0.5 넘게 다르면 안 된다. `plan` 점수는 공모전을 시작할 때 폴더 `RUBRIC.md`의 `## 0. 채점 근거` 절에 문서화한 근거(주최·주관·개최 목적·심사기준 네 행, 행마다 내용과 공고 원문 위치, 템플릿 자리표시 없음), Judge가 낸 `basis: {organizer, purpose, criteria_source}`, 채점한 Judge 실행 `evaluator: {id, model, run_id}`가 있어야 하고, 이 공모전에 이미 기록된 `run_id`면 거절한다(매번 새 실행). 기록에는 그 절의 `{path, sha256}`이 `basis.document`로 남는다. `final` 점수는 `artifacts: [{path, sha256}]`가 있고 해시가 지금 파일과 같아야 하며, `evaluation_id`·`assessment_id`가 있으면 그 독립 평가와 정확히 같아야 하고 묶음이 남는다. `final` 기록에는 그때의 설정 `final_rounds`도 남는다. 모든 점수에 지금 `rules_binding`이 붙고, 새 `plan`·`final` 점수는 그 단계의 규칙 무효를 푼다. 승인 뒤 새 `final`을 기록하면 그 승인은 효력을 잃는다. `--stage`가 없으면 점수 이력을 보여 준다 |
| `ach submitted` | 제출 기록부 목록: 날짜, 제목, 방법, 접수 증빙 |
| `ach submitted add --title T [--url U] [--org O] [--date D] [--method M] [--receipt R] [--folder F] [--note N]` | 하네스 밖에서 낸 공모전을 기록한다(보관용 기록. 하네스 제출 시도를 시작·확인·해소하지 않는다) |
| `ach submitted import` | 레지스트리의 제출 항목을 기록부로 한 번 옮긴다. 이미 있는 key는 건너뛴다 |
| `ach clean <id> [--dry-run] [--purge] [--force] [--note N \| --note-file F]` | 제출이 끝났거나 그만둔(`skipped`·`duplicate`) 공모전의 세션·작업 공간을 닫고 로컬 폴더를 휴지통으로 옮긴다(`--purge`나 `cleanup.purge`면 완전히 지운다). `cleanup.remote_assets`면 git이 추적하지 않는 제출본을 GitHub 릴리스 `ach-submission`에 올리고, 릴리스에 모두 있는 것을 확인한 뒤에만 폴더를 옮긴다. 정리 조건을 모두 만족하지 않으면 거절한다(`--force`는 검사를 건너뛰지만 풀리지 않은 제출 시도는 건너뛰지 못한다. 이때 폴더가 없으면 중단하지 않고 문제로 알린다). `--note`·`--note-file`은 세션의 마감 보고로 history note 앞에 붙는다. 그 공모전의 세션 안에서 실행하면 마지막에 그 세션을 닫는다 |
| `ach clean --all [--dry-run]` | 정리할 수 있는 상태(`submitted`·`closed`·`skipped`·`duplicate`)의 공모전 가운데 남은 일이 있는 것, 곧 폴더가 아직 있거나 폴더를 옮긴 뒤 멈춘 정리(기록부 항목에는 `folder_removed_at`이 있고 레지스트리에는 아직 없음)에 `clean`을 돌린다. `skipped`·`duplicate`는 그 상태가 된 지 7일이 지나고 폴더에 7일 동안 커밋이 없을 때만 고른다. 폴더가 이미 없는 공모전은 고르지 않는다. 실패한 공모전은 실패 결과로 남기고, 나머지는 그대로 정리해 저장한다 |
| `ach restart <id> [--restore UUID] [--dry-run]` | `running`·`awaiting_approval`·`plan_review` 세션을 같은 대화 기록으로 다시 띄운다(멈추거나 끊긴 세션 등). `--restore`가 없으면 저장된 세션 기록이나 하나뿐인 러너 기록을 쓰고, 찾지 못하면 기록을 버리지 않고 거절한다. 상태와 작업 판은 바뀌지 않는다 |
| `ach resume <id> [--restore UUID] [--dry-run]` | `submitted`·`followup_pending` 공모전의 실제 후속 작업을 재개한다. `data/launch.lock` 아래에서 용량을 확인하고 세션을 연 뒤에만 `running`으로 옮긴다(새 작업 판) |
| `ach session-close <id> --expected-state S --expected-history N [--dry-run]` | 끝난 공모전(`submitted`·`followup_pending`·`closed`·`skipped`·`duplicate`)의 세션만, 상태와 이력 길이가 기대값과 같을 때 닫는다. 폴더는 지우지 않는다. 공모전 세션 안에서는 거절한다 |
| `ach profile path` | 사용자 정보 파일 경로(`data/profile.md`)와 파일이 있는지 |
| `ach profile eligibility [--json]` | `## 참가 자격` 절만 보여 준다. 게이트에 필요한 자격 정보이고 식별 값은 없다. JSON은 `{path, eligibility}`. 이 명령과 `profile show`는 group이나 other가 파일을 읽을 수 있거나 참가 자격 절에 예시 자리표시가 남아 있으면 표준 오류로 경고한다 |
| `ach profile show --for <id> [--json]` | 개인정보를 포함한 파일 전체를 보여 준다. 유효한 제출 승인이 있는 `awaiting_approval` 공모전이나 이미 `submitted`인 공모전에만 쓰고, 공모전 세션 안에서는 그 세션의 id에만 쓴다. JSON은 `{path, text}` |
| `ach budget` | 공급자별 남은 한도, pace, 권장 워커 수를 보여 준다 |
| `ach capacity` | 지금 띄울 수 있는 세션 수를 보여 준다. JSON 필드: `slots`, `slots_by_level`, `recommended_workers`, `running`, `running_by_level`, `ram`(`basis`, `available_gb`, `reserve_gb`, `budget_gb`, `pressure`, `warning`), `limits`, `providers` |
| `ach board` | 저장된 기록만으로(레지스트리, 설정, 위임 인계 기록. 네트워크·백엔드·공모전 폴더는 읽지 않는다) 할 일 중심 `BOARD.md`를 쓴다([보드](#보드) 참고). `awaiting_approval` 공모전은 "제출 단계(승인·접수)" 절에 제출 상태 칸과 함께 나오고, "사용자 승인 대기"는 사용자 승인이 남은 요청에만 보인다 |
| `ach tick [--no-collect] [--auto-launch]` | 제어 루프를 한 번 돈다: 승인 대기 전체에 위임 인계를 돌리고(접수가 열린 요청이 여기서 이어진다. `new_work_frozen`이어도 하고 공모전 세션 안에서는 하지 않는다), 수집하고, 게이트 대기 목록을 내고, 선택하면 용량 안에서 라우팅·실행하고, `BOARD.md`를 갱신한다. `new_work_frozen`이면 수집도 실행도 하지 않는다. 정기 실행이 JSON을 읽을 수 있게 종료 코드는 0이다. 텍스트는 오류 건수로 시작하고, JSON에는 `warnings`, `scout`(지금 현지 시각이 `schedule.scout_hours` 안인지), `handoff`(위임 인계 결과)가 더해진다 |
| `ach contract [--json]` | 이 바이너리의 인터페이스 계약 `{protocol: 2, version: "0.10.0", capabilities: [...]}`. 컨트롤러는 무엇이든 쓰기 전에 `protocol == 2`를 확인한다. 0.10.0부터 `capabilities`에 `remote_assets`와 `self_close`가 있다 |
| `ach checkpoint <id> [--file F]` | 단계 체크포인트를 기록하거나, `--file` 없이 마지막 체크포인트를 보여 준다 |
| `ach reconcile [<id>] [--apply]` | 기록된 세션과 작업 공간을 관측한다. 기본은 읽기 전용, `--apply`는 관측만 저장한다 |
| `ach recover <id> --expected-observation TOKEN [--dry-run]` | 복구 조건을 모두 만족할 때만 사라진 세션을 저장된 대화로 다시 연다 |
| `ach rules capture\|review\|acknowledge\|status <id> ...` | 공식 규칙 원문 보관, 구조화 검토, 단계 재검토, 상태 |
| `ach evaluation prepare\|record\|report\|outcome <id> ...`, `ach evaluation calibration` | 블라인드 평가 패킷, 독립 평가, 분산 보고, 공식 결과, 관측 표본 집계 |
| `ach controller <approve\|queue\|briefs> [인자...]` | 체크아웃에서 셸 없이 `python3 -m controllers ...`를 띄운다 |
| `ach install [--runner R ...] [--all]` | 설정한 러너, 지정한 러너들, 또는 CLI가 `PATH`에 있는 코어 어댑터 전부에 에이전트·스킬·확장을 설치하고, 설정한 러너에 `agent_models`를 적용한다. `agent_models`에 없는 에이전트 이름이 있으면 거절한다 |
| `ach chat [--runner R] [--workspace W]` | 저장소 루트에서 메인 인터페이스 세션을 연다 |
| `ach autorun` | 설정한 러너의 한 번 실행 명령으로 정기 실행을 한 번 돌린다(launchd·cron 작업이 띄우는 명령) |
| `ach schedule install [--scheduler orca\|launchd\|cron]` | `schedule.cron`으로 정기 실행을 그 스케줄러(기본 `schedule.scheduler`)에 만들거나 고친다. 다른 스케줄러에도 작업이 있으면 경고한다 |
| `ach schedule remove [--scheduler orca\|launchd\|cron]` | 그 스케줄러에서 정기 실행을 지운다 |
| `ach schedule status` | 설정한 일정과 Orca·launchd·cron에 실제로 걸린 것: cron, 켜짐·적재 여부, 다음·마지막 실행, 마지막 종료 코드와 로그, 설정과 맞는지(`in_sync`, 설정한 스케줄러가 아니면 null). `--json` 없이는 짧은 요약을 보여 준다 |

<p>표 4. 명령</p>

## 정기 실행

정기 실행은 매번 [harness/prompts/automation.md](../harness/prompts/automation.md)의 절차를 따른다:

1. `ach tick`으로 공고를 수집하고 보드를 갱신한다(`new_work_frozen`이면 수집·실행을 하지 않고 2~5단계를 건너뛴다). 이어서 `ach reconcile --json`으로 기록된 세션을 읽기 전용으로 관측한다. 런타임이 `missing`·`unknown`·`ambiguous`인 공모전은 보고만 하고 정기 실행이 다시 띄우지 않는다.
2. `discovered` 글을 1차로 걸러, 분명히 해당하지 않는 글을 `skipped`로 옮긴다. 애매하면 게이트에 남긴다. 거르는 글은 세 가지다:
   - 공모전이 아닌 글. 서포터즈, 기자단, 교육 과정, 체험단, 채용 모집, 행사 참가 안내, 댓글 이벤트가 여기에 든다.
   - 제목·note만 보고도 사용자 정보의 자격 값(`ach profile eligibility --json`)과 대조해 자격이 분명히 안 되는 글. 초·중·고생 전용, 특정 지역 거주자·재직자·소속 전용, 현장 참석·촬영 필수, 참가비 필수, 한국 참가를 제외한 해외 대회 같은 경우다.
   - 마감이 지난 글.
3. 이번 회차의 게이트 수를 정한다. `ach capacity --json`에서 `limits.basis` 공급자의 `mode`를 읽어 maxing이면 `gate_batch`개, steady면 그 절반, conserve면 4개, throttle이면 0개를 게이트한다. 남은 `discovered` 공모전을 마감이 가까운 순으로 그만큼 골라, 공모전마다 `ContestGate` 하나씩 병렬로 돌린다.
4. 1단계 `tick`이 `scout: true`를 냈을 때만(현지 시각이 `schedule.scout_hours` 안, 기본 00:00~05:59) `ContestScout`로 웹을 탐색한다.
5. `ach tick --no-collect`를 한 번 더 돌린다. `auto_launch`가 `true`면 통과한 공모전을 전체·레벨별 실행 상한과 메모리 예산 안에서 라우팅·실행하고, 나머지는 `waiting`으로 알린다.
6. `ach clean --all`로 작업이 안전하게 push된 제출 완료 공모전과, 그만둔(`skipped`·`duplicate`) 지 7일이 지나고 폴더에 7일 동안 커밋이 없으며 작업이 push된 공모전을 정리한다([제출 뒤 정리](#제출-뒤-정리) 참고). 풀리지 않은 제출 시도가 있는 공모전은 정리하지 않는다.
7. 세션이 다섯 줄 이내로 보고한다. 보고 내용은 새로 통과한 공모전(마감·레벨·우선순위), 보류와 그 질문, 계획 검수 대기(`plan_review`), 실행한 것, 정리했거나 막힌 것, 오류다.

### 실행 시각

`data/config.json`에 시각을 적고 적용한다:

```json
"schedule": {"cron": "0 9,21 * * *", "scheduler": "orca", "scout_hours": "21"}
```

```bash
ach schedule install     # schedule.cron으로 정기 실행을 만들거나 고친다
ach schedule status      # Orca·launchd·cron에 걸린 것과 설정이 맞는지
ach schedule remove      # 지운다(다른 스케줄러는 --scheduler orca|launchd|cron)
```

`cron`은 이 컴퓨터의 현지 시각 기준 다섯 칸(분, 시, 일, 월, 요일)이다. 칸마다 `*`, 숫자, 범위 `a-b`, 간격 `*/n`·`a/n`·`a-b/n`, 또는 이것들의 쉼표 목록을 쓴다. 요일은 0~7이고 0과 7이 모두 일요일이다. 이름(`MON`, `JAN`)과 매크로(`@daily`)는 받지 않아 모든 스케줄러가 같은 식을 읽는다. cron과 같이 일과 요일을 둘 다 제한하면 둘 중 하나만 맞아도 돈다. `cron`을 바꾼 뒤에는(Orca면 `runner`를 바꾼 뒤에도) `schedule install`을 다시 실행한다. 그 전까지 `status`는 `in_sync: false`를 보인다.

**Orca automation**(`scheduler: "orca"`, 기본값). 하네스는 프롬프트가 이 클론의 `harness/prompts/automation.md`를 가리키는 Orca automation을 찾아 trigger, 에이전트(러너의 Orca 에이전트, `omp`), 켜짐 여부를 고친다. 없으면 `orca_repo_path`에 `Autocontest-Harness`라는 Orca 작업 공간을 만들고, 같은 이름의 automation을 현지 시간대로 만든다. `remove`는 automation만 지우고 작업 공간은 남긴다. 지금 한 번 돌리려면 `orca automations run <id>`를 쓴다.

**launchd**(`scheduler: "launchd"`, macOS 전용이며 다른 곳에서는 거절한다). `ach autorun`은 설정한 러너의 한 번 실행 명령으로 저장소 루트에서 이 절차를 한 번 돌리고, 출력을 `data/logs/autorun-<시각>.log`에 남긴다. `schedule install`은 cron을 `StartCalendarInterval` 항목으로 바꾼 `~/Library/LaunchAgents/<라벨>.plist`를 쓰고 불러온다. 라벨은 `io.github.fmsongx2.autocontest-harness.<16진수 8자리>`이고, 끝자리는 클론 경로의 해시라 클론 두 개가 부딪히지 않는다. 예전 고정 라벨의 plist는 `status`가 `launchd.legacy`로 알리고, 이 클론의 것이면 `install`이 정리한다. 작업에는 `ACH_HOME`(클론 위치)과 설치 시점의 `PATH`가 고정되므로, 도구 위치가 바뀌면 `schedule install`을 다시 실행한다. 일 칸의 `*` 간격과 요일을 함께 건 식(`0 8 */2 * 1`)은 launchd로 나타낼 수 없어 거절한다.

**cron**(`scheduler: "cron"`, macOS와 Linux). `schedule install --scheduler cron`은 사용자 crontab에서 `# BEGIN autocontest-ach <루트>`와 `# END autocontest-ach <루트>` 사이의 이 클론 블록을 새로 쓰고, 다른 줄은 건드리지 않는다. 작업은 `<cron> cd <루트> && ACH_HOME=<루트> PATH=<설치 시점 PATH> <harness 실행 파일> autorun >> <루트>/data/logs/cron.log 2>&1`이다. `remove`는 그 블록만 지운다. `status`는 `crontab: {available, installed, cron, in_sync, next_run, log}`로 알린다.

`--json` 없이 `schedule status`를 실행하면 짧은 요약을 보여 준다. 설정 한 줄 뒤에 Orca·launchd·cron마다 설치 여부, 설정과 맞는지, 다음 실행을 적는다.

스케줄러는 하나만 둔다. 둘이면 정기 실행이 두 번 돌아 같은 공모전을 게이트·실행한다. `schedule install`은 다른 스케줄러에도 작업이 있으면 경고하고, `ach doctor`도 알린다.

## 라우팅과 실행

`ach route <id>`는 `gate_pass` 공모전에 폴더 `<contests_root>/<Folder>`와 `CONTEST.md`, private GitHub 저장소, 작업 공간을 만들고 `routed`로 옮긴다.

- **사전 점검.** 무엇이든 쓰기 전에 작업 환경 백엔드(와 `orca_repo_path`가 있는지)를 `--no-workspace`가 없으면, `PATH`의 `gh`와 `gh auth status`를 `--no-repo`가 없으면, 그리고 git 작성자 정보를 확인한다. 오류마다 고치는 법을 적는다.
- **이어서 하기.** `.harness/`를 만든 바로 뒤에 `.harness/contest.json`을 쓰므로, 어디서 실패하든 `route`를 다시 실행하면 이어서 한다. 실패한 라우팅은 항목을 그대로 둔다(`gate_pass`, 폴더 없음).
- **`.gitignore`.** 공모전 폴더의 `.gitignore`에 `.DS_Store`, `.venv/`, `__pycache__/`, `.private/`, `.harness/launch-prompt.md`, `.harness/session.log`, `.harness/contest.json`을 넣는다. `.gitignore`가 이미 있으면 빠진 줄만 덧붙인다. 첫 커밋 전에 `contest.json`을 쓰므로 `route` 뒤 작업 트리는 깨끗하다.
- **이미 있는 저장소.** 폴더 이름과 같은 GitHub 저장소가 이미 있으면 private이어야 하고, 비어 있거나 이 공모전의 것(그 저장소의 `.harness/contest.json`, 또는 `CONTEST.md`의 `| 하네스 id | <id> |` 행)이어야 한다. 이력이 다른 원격 `main`은 거절한다.
- **GitHub Actions 끄기.** 저장소를 만든 뒤 GitHub Actions를 끈다(`gh api -X PUT repos/<소유자>/<저장소>/actions/permissions -F enabled=false`). 여기서 실패하면 경고이고, route JSON의 `warnings`에 남는다.
- `existing_contests.md`와 커밋 메시지에 쓰는 제목은 한 줄로 만든다.

`ach launch <id>`는 설정한 러너를 설정한 작업 환경에서 레벨 지시문으로 띄운다. 모든 공모전 세션은 `env ACH_SESSION=<id> PATH=<클론>/bin:… <명령>`으로 돈다([CLI가 강제하는 승인](../README_ko.md#cli가-강제하는-승인) 참고). `data/launch.lock`이 용량 확인과 실행을 차례로 묶으므로 두 실행이 함께 상한을 통과하지 못한다. `--dry-run`은 아무것도 쓰지 않는다.

`route`, `launch`, `tick`은 네트워크·세션 작업을 배타적 레지스트리 잠금 밖에서 항목 사본으로 하고, 그동안 항목의 상태와 이력이 바뀌지 않았을 때만 결과를 저장한다. `collect`의 마감 갱신이나 새 점수 같은 동시 수정은 그대로 남는다. `route`가 성공하고 이어진 실행이 실패하면 항목은 `routed`에 머문다.

`headless` 세션은 `pid:<pid>/<시작 시각>:<로그>`로 기록한다. 닫을 때는 그 프로세스 그룹에만, 그 pid의 시작 시각이 기록과 같을 때만 신호를 보내므로, 재사용된 pid는 건드리지 않는다.

## 0.8.0 지속 작업 흐름

필드와 코드의 정본은 [CONTRACT.md](CONTRACT.md) 17~22절이다. 이 절은 실행 예시와 함께 요약한다. 입력은 모두 `write`로 쓴 JSON 파일(공모전 폴더 `.private/` 또는 `mktemp -d` 폴더)로 넘기고, 명령줄에는 id, `request_token`, `attempt_id`, 관측 토큰만 쓴다. `ach`는 파일 내용을 셸 명령으로 해석하지 않는다.

### 체크포인트·재조정·복구

레지스트리 `state`는 작업 흐름 상태다. 세션이 실제로 살아 있는지는 따로 관측하고, 관측하지 못한 세션을 정상으로 보이지 않는다.

```json
{"stage": "draft", "completed_artifacts": [{"path": "drafts/proposal.md", "sha256": "<64자리 16진수>"}], "next_action": "기준 3의 근거 표를 보강한 뒤 draft 채점을 받는다", "blocked_reason": null, "needs_user_input": false, "next_action_at": "2026-10-26T09:00+09:00"}
```

- `ach checkpoint <id> --file .private/checkpoint.json`(`running`·`awaiting_approval`·`plan_review`): 파일 해시를 다시 확인하고 지금 작업 판에 기록한다. `stage`는 `research`, `plan`, `draft`, `review`, `submission`. 모르는 키는 거절한다. `next_action`(1000자 이하)은 실행하지 않고 보드에도 옮기지 않는다. `ach checkpoint <id>`는 마지막 체크포인트를 보여 준다.
- `ach reconcile [<id>] [--apply]` → `{entries: [{id, workflow_state, runtime_state, observed_at, observation_token, checkpoint_valid, checkpoint_seq, artifact_integrity, approval_integrity, blocked_reasons, next_action, next_action_at, needs_user_input, recoverable}], changed, conflicts, applied}`. `runtime_state`는 `running`, `missing`, `ambiguous`, `unknown`, `not_started`, `stopped`이고 `unknown`은 `missing`이 아니다. 띄우거나 닫지 않고, 기록되지 않은 터미널을 받아들이지 않는다. `--apply`는 상태·이력·세션 CAS 아래에서 관측만 저장하고, 작업을 완료로 표시하거나 승인을 고치지 않는다.
- `ach recover <id> --expected-observation <토큰> [--dry-run]`: 상태가 `running`·`awaiting_approval`(`plan_review`는 아님)이고, 토큰이 지금과 같고, 런타임이 `missing`으로 확인됐고, 지금 작업 판의 체크포인트가 유효하고, 풀리지 않은 제출 시도가 없고, 막힘·사용자 입력이 없고, `next_action_at`이 지났고, 저장된 대화가 정확히 하나이고, 이 공모전을 뺀 용량이 있을 때만 저장된 대화를 다시 연다. 재개 지시에 체크포인트를 넣는다. 거절은 `observation_changed`, `runtime_unknown`, `checkpoint_stale_revision`, `submission_unresolved`, `saved_conversation_ambiguous`, `next_action_not_due`, `human_plan_review`, `no_capacity` 같은 코드로 낸다. 먼저 `--dry-run`을 돌린다. 작업 판은 바뀌지 않는다.

### 공식 규칙 증거

```json
{"sources": [{"id": "notice", "url": "https://contest.example.org/notice/123"}, {"id": "guide", "url": "https://contest.example.org/files/guide.pdf", "path": ".private/rules/inbox/guide.pdf"}]}
```

- `ach rules capture <id> --file F`: 실제 바이트를 내용 주소 불변 파일로 저장한다(`.private/rules/sha256/<해시>`, 라우팅 전에는 `data/rules/<id>/sha256/<해시>`). `path`가 있으면 그 파일을 복사하고, 없으면 쿠키·로그인 없는 제한된 GET으로 받는다. 해시가 바뀌면 검토 대기(`changed_pending`), 같으면 `unchanged`이고 아무것도 무효로 만들지 않는다.
- `ach rules review <id> --file F`: 검토 대기 `version`을 `base_version`에 대해 받아들인다. 규칙은 `{"category": "eligibility|deadline|ai_policy|forms|criteria|submission", "key"?, "value", "source": {"id", "sha256", "locator"}}`. 위치·해시가 없으면 거절하고, `"ambiguous": true`나 `"decision": "unresolved"`면 대기로 남는다. CLI가 값을 비교해 영향을 정한다: 참가 자격·AI 정책 → 게이트·기획·최종 무효, 심사기준 → 기획·최종, 서식 → 최종, 마감·접수처·방법 → 제출 준비·승인만. 값이 모두 같으면(배너만 바뀜) 무효 없이 받아들인다.
- `ach rules acknowledge <id> --stage gate|plan|final --file F`(`{"rules_version", "epoch", "decision": "pass", "reviewer", "rationale", "evidence": [{path, sha256}]}`)는 명시적 재검토 뒤 한 단계만 푼다. 새 `plan`·`final` 점수도 그 단계를 푼다. `ach rules status <id>`는 `tracked`, `pending`, `invalidated`, `binding`을 보여 준다.
- 승인 코드: `rules_pending_review`, `rules_*_invalidated`는 모든 승인을 막고, `rules_untracked`는 위임 승인만 막는다. 올려도 기존 공모전의 규칙 증거를 지어내지 않는다.

### 독립 최종 평가와 결과

기획·초안·개선 채점은 작업 맥락을 봐도 된다. 위임 승인이 기대는 최종 점수는 블라인드 패킷에서 나온다.

1. 결과물(과 점수표)에서 신원 정보를 지운 사본을 만들고 `ach evaluation prepare <id> --file F`: `{"purpose": "independent_final", "stage": "final", "candidates": [{"artifacts": [{"source": {path, sha256}, "sanitized": {path, sha256}}]}], "rubric"?, "references"?, "attestation": {"by", "identity_removed": true, "statement"}}`. `.private/`, `.harness/`, `JUDGE.md`, 프로필 파일은 거절하고, 익명 사본만 중립 이름표로 `.harness/evaluation/<packet_id>/packet/`에 복사하며, 작업 판·규칙 묶음·원본 해시는 비공개로 묶는다. CLI는 메타데이터만 가리고, 문서 안의 신원 정보는 호출자가 지우고 확인서로 남긴다. 가정 기준(`--assumed-criteria`) 공모전에서 마지막 `ready` 최종 점수 뒤에 제출 파일만 고쳤으면(필수 한글 윤문 등) 일반 `final`을 더 기록하지 않는다. 고친 파일로 제출 준비 기록을 다시 남기고 승인 이유가 `final_artifact_changed` 하나뿐이면 그 파일로 패킷을 만들며, 묶은 `final`이 판정을 내리되 개선 회차로 세지 않는다. 다른 이유가 있거나, 그 최종 점수가 검토하지 않은 제출 파일이 있거나, 그 점수가 검토한 다른 파일이 바뀌었으면 거절한다.
2. 새 `ContestJudge` 실행이 그 패킷만 읽는다. `ach evaluation record <id> --file F`(`{"packet_id", "evaluator": {"id", "model", "run_id"}, "mode": "independent", "candidates": [{"label", "total", "target", "verdict", "scores", "artifacts": [{"file", "sha256"}]}]}`)로 기록한다.
3. 같은 총점·목표·판정·기준에 `evaluation_id`·`assessment_id`를 더해 `.harness/judge/final-<n>.json`에 쓰고 `ach score <id> --stage final`. 하나라도 다르면 거절된다. `"independent": true` 표시만으로는 인정되지 않는다.

`ach evaluation report <id>`는 같은 패킷의 평가를 묶어 `n`, 평균, 표본 표준편차, 최솟값, 최댓값, 판정 불일치를 낸다. `n < 2`면 분산은 0이 아니라 없음이다. 결과 발표 뒤 `ach evaluation outcome <id> --file F`로 `{"result": "won|finalist|lost|disqualified|withdrawn", "source_url", "announced_at", "evidence": {path, sha256}, "official_score"?, ...}`를 남기고, `ach evaluation calibration`은 관측 표본 수와 점수·결과 비교를 표본이 모자라면 `inadequate_data`로 표시해 보여 준다. 수상 확률은 어디서도 만들지 않는다.

### 제출 트랜잭션

하네스는 임의의 웹사이트 제출을 자동화하지 않는다. 승인받은 세션이 폼·메일 제출을 하고, CLI는 그 앞뒤의 지속되는 의도와 증거를 기록한다. 결과를 모르는 제출은 실패가 아니며 자동으로 다시 내지 않는다.

1. 제출 준비 기록에 `"destination": "<공식 URL 또는 메일>"`을 넣고 그 기록으로 승인을 받는다.
2. `ach submission intent <id> --file .private/submission-intent.json`(`{"method": "form", "destination": "<같은 값>", "expected_request": "<request_token>"}`) → `attempt_id` `a1`.
3. 보내기 전에 `ach submission start <id> --attempt a1`로 `dispatching`을 저장한다.
4. 승인된 파일을 그 제출처에만 낸다.
5. `.private/`에 남긴 접수 증빙으로 `ach submit <id> --attempt a1 --file .private/submission-proof.json`. 시간 초과·응답 끊김·중단이면 다시 내지 않고 `ach submission unknown <id> --attempt a1 --file ...`. 나중에 접수 목록·메일함에서 접수를 찾으면 `ach submit`으로 확인하고, 접수되지 않았다는 긍정 증거가 있을 때만 `ach submission resolve`로 남긴다. 그 뒤에만 새 의도를 기록할 수 있다.

시도 상태는 `intent`, `dispatching`, `unknown`, `verified_not_submitted`, `confirmed`, `expired`(시작하지 않은 의도의 승인이 지난 경우. 보낸 것 없음)다. `ach submission status <id>`는 접수 문구와 제출처를 내지 않는다. 풀리지 않은 시도가 있으면 새 의도, 복구, 정리가 거절된다.

### 위임 인계

상시 위임이 켜져 있으면(`delegation.enabled`) 자격을 갖춘 요청을 사람이 따로 승인하지 않는다. 요청이 `awaiting_approval`에서 자격을 갖추는 순간 CLI가 한다. `ach transition <id> awaiting_approval`, `ach readiness <id> --file`, `ach score <id> --file`, `ach rules review`·`acknowledge` 가운데 마지막 조건을 채운 명령이 성공한 직후다. 메인 세션과 위임 승인 컨트롤러는 `ach handoff [<id>]`로 같은 단계를 실행한다.

1. 위임이 그 공모전을 포함하지 않으면 멈춘다. 위임을 끄면 승인은 됐지만 아직 보내지 않은 인계도 멈춘다.
2. 제출한 적이 있거나 제출을 시작했으면 멈춘다. 제출 기록, `intent`·`dispatching`·`unknown`·`confirmed` 시도, 지금 작업 판의 시도가 해당한다.
3. 이 경로가 기록하지 않은 유효한 승인(`approved_elsewhere`)은 기록한 쪽에 맡긴다.
4. `ach approval-status`가 `eligible`이어야 하고, 마감이 지나지 않았어야 하며, 기록된 세션이 기록된 Orca 작업 공간의 살아 있는 omp 터미널이어야 한다.
5. `ach approve --delegated --expected-request`와 같은 코드로 위임 승인을 기록한 다음 `orca orchestration send --to <세션 handle> --type handoff`로 메시지를 한 번 보낸다. 메시지에는 공모전 id, 요청 토큰, 승인 확인 방법, 제출 트랜잭션 절차, 접수 확정 뒤 정리 방법이 있고 개인정보는 없다. 터미널에는 입력하지 않는다.

요청마다 기록 `data/handoff/<id>--<request_token>.json`이 있다. 단계는 `claimed → approved → sending → sent`이고, Orca가 거절을 답하면 `send_failed`(다음 실행이 세 번까지 다시 보낸다), 응답을 읽지 못하면 `unknown`(자동으로 다시 보내지 않는다)이 된다. 실행은 잠금 하나로 차례대로 돌므로 이벤트가 겹치거나 다시 시작하거나 중간에 실패해도 같은 요청을 두 번 승인·인계하지 않는다. `unknown` 인계는 세션에 도착하지 않았음을 확인한 뒤에만 `ach handoff <id> --resend-request <토큰>`으로 다시 보낸다.

같은 제출물도 두 번 인계하지 않는다. 요청 토큰은 제출 준비 기록이나 점수가 더해질 때마다 바뀐다. 파일·해시·제출처가 그대로여도 그렇다. 0.9.2와 0.9.3은 새 토큰을 모두 새 요청으로 보고 메시지를 한 번 더 보냈다. 이제 기록에 그 요청이 내는 것의 해시(작업 판, 파일 경로와 SHA-256, 제출처, 접수 개시 일시, 제출 준비 기록의 필드, 규칙 기준)를 둔다. 이미 인계된 요청과 해시가 같은 새 토큰에는 승인만 다시 기록하고(`reapproved`) 메시지는 보내지 않는다. 파일이나 제출처가 바뀌거나 작업 판이 새로 시작되면 새 요청이고 한 번 더 인계된다.

준비는 끝났는데 접수가 아직 열리지 않은 요청이 있다. 공고의 접수 개시 일시를 `blockers` 문구가 아니라 제출 준비 기록의 `submission_opens_at`(`YYYY-MM-DD` 또는 `YYYY-MM-DDTHH:MM+09:00`)에 적는다. 그 시각 전에는 승인도 인계도 하지 않고(`waiting`, `submission_not_open`) 사용자에게 승인을 요청하지도 않는다. 지난 뒤에는 다음 `ach tick`(정기 실행), `ach handoff`, 컨트롤러 주기가 승인·인계한다.

결과는 `{id, status, reasons, request_token, user_approval_request, display, record, dry_run}`이다. `user_approval_request: true`는 그 요청에 사용자 자신의 `ach approve`만 남았다는 뜻이다(위임이 꺼짐·범위 밖, 또는 `--score-ok` 예외이고 나머지는 모두 맞으며 접수가 열려 있음). 그 밖의 `waiting`·`submission_exists`는 `reasons`가 풀려야 하는 대기이고 승인 요청이 아니다. `status`는 `handed_off`, `already_handed_off`, `reapproved`, `would_approve_and_hand_off`, `would_hand_off`, `would_reapprove`, `delegation_off`, `out_of_scope`, `waiting`, `submission_exists`, `approved_elsewhere`, `session_unavailable`, `approve_refused`, `send_failed`, `handoff_unknown`, `not_applicable` 가운데 하나다.

`display {state, label, opens_at?}`는 사람에게 보이는 상태다. `ach handoff`, `ach approval-status`(`handoff` 아래), 보드가 같은 값을 쓴다.

| `state` | 표시 문구 | 언제 |
|---|---|---|
| `user_approval_pending` | 사용자 승인 대기 | `user_approval_request`가 `true`일 때만 |
| `approved` | 승인됨 | 유효한 승인이 있고 세션에 알렸다 |
| `auto_approval_pending` | 자동 승인 대기 | 자격을 갖췄고 다음 실행이 승인한다 |
| `submitting` | 제출 중 | 세션이 제출 의도를 기록했거나 발송을 시작했다 |
| `sent_confirming` | 이미 발송/접수 확인 중 | 결과 불명 시도, 제출 기록, 기록부 일치 |
| `before_window` | 접수 기간 전(개시 …) | 준비는 됐고 `submission_opens_at`이 아직 지나지 않았다 |
| `info_missing` | 필수 정보 부족 | 제출 준비 기록이 사용자 답·조치나 막힘을 적었다 |
| `preparing` | 제출 준비 중 | 세션이 채울 조건이 남았다(점수, 독립 평가, 바뀐 파일, 규칙 검토) |
| `deadline_passed` | 마감 경과 | 마감이 지났다 |
| `handoff_attention` | 인계 확인 필요 | 승인·인계 자체가 어긋났다 |

보드와 `runtime` 요약은 공모전 파일을 읽지 않고 저장된 기록으로 같은 상태를 정한다. 그래서 위임 범위 안에서 아직 승인되지 않은 요청은 거기서 `auto_approval_pending`으로 보인다. 정확한 사유는 `ach handoff <id> --dry-run`이 낸다.

### 필수 증거와 글 실행 증거

품질 점수는 평가자가 본 파일에 대한 판정이고, 정해진 작업이 실제로 수행됐다는 증거가 아니다. 게이트는 둘을 따로 선언할 수 있다(`gate.json`의 선택 필드).

```json
{"writing_models": {"draft": ["anthropic/claude-*"], "edit": ["agy/gemini-*"]}, "required_evidence": ["draft_execution", "editor_execution"]}
```

`writing_models`는 초안과 다듬기를 맡길 수 있는 모델을 역할별 `provider/model` 패턴으로 적는다. 운영자가 정하며 하네스에는 기본값이 없다. `required_evidence`는 제출 승인(사용자 승인과 위임 승인 모두) 전에 제출 준비 기록의 `evidence`(코드별 `[{path, sha256}]`)로 증명해야 하는 코드다. 증명되기 전에는 최신 `final` 판정과 관계없이 `ach approval-status`가 `required_evidence_missing`, `required_evidence_changed`, `required_execution_unverified`를 내고, 점수 관문 예외로도 없어지지 않는다.

`draft_execution`과 `editor_execution`의 파일은 글 실행의 증거다.

```bash
python3 -B -m controllers.writing run --id <id> --file <공모전>/.private/<요청>.json
python3 -B -m controllers.writing check --dir <공모전>/.private/writing/<run_id>
```

요청에는 새 `run_id`(UUID), `stage`(`draft` 또는 `edit`), 게이트의 패턴이 허용하는 정확한 `model` 선택자 하나, 공모전 폴더 안의 `source`·`instructions` 파일을 적는다. provider가 `agy`인 선택자는 Antigravity CLI로, 그 밖은 omp로 실행한다. 도구는 그 모델을 한 번 부른다. 도구를 내주지 않고(omp에서는 설정된 MCP 서버의 도구도 뺀다), 다른 모델로 재시도하거나 fallback하지 않으며, 후보와 러너의 출력 전부를 `.private/writing/<run_id>/`에 남긴다. 러너의 이벤트가 요청한 모델을 가리키고, 끝난 응답이 하나이며, 도구 호출이 없을 때만 실행으로 인정한다. 본문에 적힌 작성 모델, 모델 목록, 요청한 이름만으로는 증거가 되지 않는다. 공급자가 막으면 `pricing_required`·`insufficient_credits`로 알리고 다른 것을 시도하지 않으며, 같은 run id는 두 번 실행하지 않는다. `check`는 증거를 다시 읽고 `evidence`에 넣을 파일 목록을 낸다. 도구는 후보를 원고에 반영하지 않는다. 세션이 기준본과 대조한 뒤에 쓴다.

이 검사는 로컬 기록끼리의 일관성 검사이고 공급자의 증명이 아니다. 자세한 것은 계약 24절.

### 선택적 아카이브 동기화

`controllers.archive`는 고른 공모전만 기존 아카이브 저장소(`index.json`의 `contests` 배열, `contests/` 아래 공모전별 트리)에 더하거나 갱신하고, 다른 트리와 행은 그대로 둔다.

```bash
python3 -B -m controllers.archive prepare --file <요청.json>   # data/archive-sync/<run_id>/에 후보 커밋. 올리지 않는다
python3 -B -m controllers.archive publish --run-id <uuid>      # 관측한 커밋 위에만 얹히는 올리기 한 번, 이어서 검증
python3 -B -m controllers.archive verify --run-id <uuid>       # 원격에서 커밋·행·트리를 확인
python3 -B -m controllers.archive abandon --run-id <uuid>      # 결과 불명으로 남은 올리기를 포기
```

- 요청에는 공모전 id마다 올릴 파일(각각 SHA-256과 `"privacy_reviewed": true`), 원격과 브랜치, `"private_remote_confirmed": true`를 적는다(원격이 비공개인지는 Git이 알려 주지 않으므로 직접 확인한다). 진행 중이고 제출 기록이 없는 공모전만 받는다. 아카이브가 이미 제출로 표시한 행은 고치지 않는다.
- 숨김·비공개·빌드 폴더, 서명·신분·신청서류 이름, 심볼릭 링크, 텍스트가 아닌 확장자, 1.5 MiB를 넘는 파일, 이메일·전화번호·주민등록번호·키·토큰 모양이 든 내용이 하나라도 있으면 선택 전체를 거절한다. 이 검사가 파일별 검토를 대신하지는 않는다.
- 올리기는 관측한 바로 그 커밋에 조건을 걸어, 이력을 고쳐 쓰지 않고 다른 쓰기가 먼저 들어오면 거절된다. 응답을 받지 못해도 다시 올리지 않는다. `verify`가 `verified`·`superseded`·`not_published`·`unknown`을 내고, `unknown`인 실행은 확인되거나 포기될 때까지 같은 공모전의 다음 실행을 막는다.
- `data/archive-sync/config.json`에 `{"enabled": true}`가 있으면 대기열 컨트롤러가 실행에 성공할 때마다 `data/archive-sync/pending/`에 메모를 남긴다(`enqueue`). 직접 배정하거나 체크포인트를 마친 뒤에는 메인 세션이 같은 일을 한다. 메모는 아무것도 올리지 않고, 메모 실패가 실행을 실패로 만들거나 되풀이하게 하지 않는다.

자세한 것은 계약 25절.

### 관리 컨트롤러

상시 자동화는 `controllers/` 패키지에 있고 `data/`에는 상태와 기록만 둔다.

```bash
ach controller approve --once --dry-run     # 위임 승인 루프 한 주기, 쓰기 없음
ach controller queue                        # 대기열 루프, QUEUE_READY 출력
ach controller briefs refresh --dry-run --id <id>
```

- `approve [--once] [--dry-run] [--interval 120]`: `ach reconcile --apply`(관측만), `awaiting_approval` 항목마다 `ach handoff <id> --trigger controller`(승인과 세션 알림은 CLI가 한다. 컨트롤러는 터미널에 입력하지 않는다), 끝난 공모전의 `session-close`·`clean`. 준비 줄 `AUTOAPPROVE_READY`.
- `queue [--once] [--dry-run] [--interval 60]`: 주기마다 `data/queue-master/queue.json`과 `new_work_frozen`을 다시 읽고, 동결이 아니면 `queue.json`의 `routed` 공모전만 `ach launch <id>`로 띄운다. 세션을 복구하지 않는다. 준비 줄 `QUEUE_READY`.
- `briefs create <id>...` / `briefs refresh [--dry-run] [--adopt-legacy] (--id ... | --file ...)`: `.private/controller-brief.md`를 관리한다(종료 코드 3은 검토 필요). 운영자 전용 문구는 공개 패키지가 아니라 `data/queue-master/brief-overrides.json`에 둔다.
- 모든 하위 명령은 쓰기 전에 `ach contract --json`의 `protocol: 2`를 확인한다(아니면 종료 코드 2). `approve`·`queue`는 수명 동안 비차단 잠금(`data/controller-approve.lock`, `data/controller-queue.lock`)을 잡고, 두 번째 실행은 75로 끝난다. `--once` 주기 오류는 1이다. `--dry-run`은 잠금도 쓰기도 하지 않는다. `ach controller`는 자기 경로를 `ACH_BIN`으로 넘긴다.
- 알림은 지문(코드, 정렬한 이유 코드, 마감 구간 `none|invalid|expired|lt24h|lt72h|lt7d|gte7d`)이 새로 생기거나 바뀌거나 풀릴 때만 `data/auto-approve/events.jsonl`, `data/queue-master/events.jsonl`에 쓴다. 상태는 `alerts.json`(0600)에 남아 재시작해도 같은 경고를 되풀이하지 않는다.

### 보드

`BOARD.md`는 `## 사용자 확인 필요 (N)`(`| id | 상태 | 이유 | 다음 조치 | 기한 |`)으로 시작하고, 사람이 할 일이 있는 공모전을 코드로만 보인다. 진행 절(`awaiting_approval`, `plan_review`, `running`)은 `| 마감 | 공모전 | 유형·레벨 | 폴더 | id | 런타임 | 다음 조치 | 막힘 | 근거 시각 |`이고, 런타임은 마지막 관측이거나 관측이 없거나 오래되면 `unobserved`다. 보드는 저장된 기록만 읽고 사적 막힘 문장·체크포인트 문장·접수 문구를 옮기지 않는다.

## 제출 기록부

`data/submissions.json`(git 제외)은 이미 제출한 공모전을 모두 기록해, 같은 공모전을 다시 배정하거나 제출하지 않게 한다. 항목마다 레지스트리 id(없으면 `manual-<slug>` key), 제목, 주최, URL과 다른 URL, 폴더, KST 제출 시각, 방법, 접수 증빙, 파일, 메모, 출처(`harness`·`manual`·`import`)를 둔다.

- `ach submit <id> --attempt <A> --file <증빙>`은 레지스트리를 쓰는 같은 과정 안에서 기록부를 쓰므로, 기록부 쓰기가 실패하면 레지스트리도 바뀌지 않는다. key는 레지스트리 id이고, 같은 key의 예전 기록(이전 회차·직접 적은 기록)은 그대로 두고 `extra.rounds`에 이번 회차를 덧붙인다. 기록부에는 접수 참조와 해시만 남기고 증빙 원문은 넣지 않는다.
- `ach submitted add --title T ...`는 하네스 밖에서 낸 공모전을 기록한다. 이미 있는 수동 기록은 제목과 날짜가 같을 때만 바꾸고, 아니면 새 key에 `-2`, `-3` 같은 꼬리를 붙인다. 글자나 숫자가 없는 제목은 해시 key를 받는다.
- `ach submitted import`는 레지스트리에서 지난 제출을 한 번 옮긴다: 제출 기록이 있거나 상태가 `submitted`인 항목, 그리고 `closed`이면서 제목이나 history note에 "제출"이 들어간 항목.
- `ach dedupe-check`는 URL 키·다른 URL 일치나 비슷한 제목으로 기록부를 대조하고, 그 결과를 `{"kind": "submitted", ...}`로 맨 앞에 둔다. 두 제목에 모두 연도나 회차(제N회, N기, Nth)가 있으면 같아야 제목 일치로 본다. URL 일치는 이 조건과 관계없다. `ContestGate`·`ContestScout`·메인 세션은 이런 공모전을 게이트하지 않고 `duplicate`(note "이미 제출함: <제목, 날짜>")로 둔다.
- `ach route`는 기록부에 있는 공모전을 거절한다.

## 제출 뒤 정리

제출 뒤 정리 방식은 세션이 제출 준비 기록의 `followup_required`로 정하고, 공모전을 끝내는 명령이 세션의 마지막 명령이다.

1. `ach submit <id> --attempt A --file …`.
2. 결과물을 커밋하고 push한다.
3. 마감 보고(무엇을 어디에 냈는지, 접수 증빙이 어디 있는지, 무엇이 남았는지)를 `.private/note.txt`에 쓴다.
4. `followup_required: false`: `ach clean <id> --dry-run`을 확인한 뒤 마지막 명령으로 `ach clean <id> --note-file .private/note.txt`를 실행한다. `cleanup.remote_assets`가 켜져 있으면 git이 추적하지 않는 제출본을 올리고, `.private/`를 보관하고, 폴더를 지우고, 기록한 뒤 자기 세션과 작업 공간을 닫는다. 본선·발표 등 미래 일정만 남아 `followup_required: true`면 마지막 명령으로 `ach transition <id> followup_pending --note-file .private/note.txt`를 실행한다. 기존 제출 기록이 있어야 하며, 폴더와 접수 증빙을 보존하고 실행 슬롯을 반환하며 정리 대상에서도 제외되고, 세션과 작업 공간을 닫는다. 실제 후속 작업을 재개할 때만 용량을 확인하는 `ach resume <id>`로 `running`에 돌아간다.
5. 그만두라는 지시를 받은 세션은 가진 것을 push한 뒤 마지막 명령으로 `ach transition <id> skipped --note-file …`를 실행한다. 모든 작업이 push돼 있으면 7일 뒤 정리 순회가 폴더를 지운다.

그 명령 뒤에는 아무것도 실행할 수 없으므로 커밋, push, 모든 기록은 그 전에 한다. 자기 공모전(`ACH_SESSION` = `<id>`)을 `followup_pending`·`closed`·`skipped`·`duplicate`로 옮기는 세션은 그 `ach transition`이 닫는다. 상태를 저장한 뒤 터미널과 작업 공간을 닫는다(Orca는 작업 공간을 지워 터미널이 끝나고, tmux는 창, headless는 프로세스). 폴더는 그대로 두며, 폴더를 지우는 것은 `ach clean`뿐이다. 세션 기록은 `ach resume`을 위해 `runner`와 `session_id`(러너가 그 폴더에 저장한 세션이 하나뿐이면 채운다)를 남기고, `handle`·`workspace_id`는 `null`, `closed_at`에 시각을 쓴다. 닫아야 할 세션은 먼저 `pending_close`로 저장하고 닫기가 확인되면 지운다. 닫기가 실패하면 표준 오류에 `이 세션을 닫지 못했다(다음 정리 순회가 닫는다): …`를 내고, 전이는 기록됐으므로 종료 코드는 0이다. `submitted`는 이런 상태가 아니다. `ach submit` 뒤 세션은 커밋·push하고 `ach clean` 또는 `ach transition … followup_pending`을 실행한다.

마감 보고는 정리의 history note 앞에 붙는다(`<보고> / 로컬 폴더 정리: … / 보관: … / 원격 보관: …`). 다른 자유 글과 같이 가져온 글은 `--note-file`로 넘긴다. 다른 마무리의 보고는 `ach transition`의 `--note-file`이다. 메인 세션은 `ach show <id>`로 읽고, 보드는 코드와 고정 문구만 보이고 note는 보이지 않는다. 메인 세션은 스스로 정리하거나 닫을 수 있는 세션을 대신해 정리하거나 닫지 않는다. 정기 실행은 `ach clean --all`을 쓴다. 메인 세션의 자동 정리는 `followup_required: false`로 기록된 공모전과 그만둔 공모전만 정리하고, `true`이거나 구조화된 기록이 없는(0.7.0 이전) 공모전은 사용자가 요청할 때만 정리한다. 그 뒤에도 남은 세션은 `ach session-close`로 닫는다.

`ach clean --all`은 정리할 수 있는 상태(`submitted`·`closed`·`skipped`·`duplicate`) 가운데 남은 일이 있는 공모전만 고른다. 폴더가 아직 있거나, 폴더를 옮긴 뒤 멈춘 정리(기록부 항목에는 `folder_removed_at`이 있고 레지스트리에는 아직 없음)다. 폴더가 이미 없는 공모전은 더는 고르지 않는다(0.10.0 이전에는 그런 공모전이 실행마다 실패로 보고됐다). 그런 공모전에 `ach clean <id>`를 실행하면 여전히 `폴더가 없다: …`로 답한다. `skipped`·`duplicate`는 그 상태가 된 지 7일이 지나고 폴더에 7일 동안 커밋이 없을 때만 `--all`과 정리 순회가 고른다(`ABANDONED_IDLE_DAYS`. 마지막 커밋 시각을 읽지 못하는 폴더는 고르지 않는다). 그만둔 공모전의 폴더에서 사람이 손으로 계속 작업하고 있을 수 있기 때문이다. `ach clean <id>`는 기다리지 않는다.

`ach tick`도 정리 순회를 돈다(JSON `cleanup`, 공모전 세션 안에서는 하지 않는다). 순회는 남은 일만 마친다: 자기 세션 안의 정리나 자기 세션을 닫는 전이가 남긴 세션 닫기(`pending_close`, `recovered`로 보고)를 마저 하고, 접수가 확정되고 `followup_required: false`인 `submitted` 공모전을 제출 30분 뒤 같은 조건으로 정리하고, 폴더가 남은 `skipped`·`duplicate` 공모전(`legacy-` id 제외)을 그 상태가 된 지 7일이 지나고 폴더에 7일 동안 커밋이 없으면 정리하며, 그 밖의 끝난 공모전(`followup_pending` 포함)은 10분 뒤 세션만 닫는다. `--force`는 쓰지 않고 `cleanup.purge`와 `cleanup.remote_assets`를 따른다. 작업이 push되지 않은 공모전은 지우지 않고 이유와 함께 `cleanup.refused`에 남으며, `cleanup.cleaned`의 항목에는 `release`가 붙는다. 세션을 닫을 때 그 공모전 작업 공간에서 Orca가 스스로 연 손대지 않은 빈 셸(`Terminal 1`)도 닫는다. 명령을 친 흔적이나 출력이 있는 셸, 이름 붙인 탭이 있으면 닫지 않고 정리를 멈춘다.

`clean`은 아래 여섯 조건을 모두 만족할 때만 지운다. 하나라도 어긋나면 이유를 나열하고 아무것도 지우지 않는다. `--force`는 1~4 검사를 건너뛰지만 5·6은 건너뛰지 않는다. 이때 폴더가 없으면 실행을 멈추지 않고 그 공모전의 문제로 알린다.

1. 상태가 `submitted`·`closed`·`skipped`·`duplicate` 중 하나다(아니면 `상태가 <state>다(submitted·closed·skipped·duplicate만 정리한다)`).
2. 제출 기록부에 이 공모전 기록이 있다. 제출한 것이 없는 `skipped`·`duplicate`는 보지 않는다.
3. 폴더가 upstream이 있는 git 저장소이고, 작업 트리가 깨끗하며(변경 없음, 무시되지 않은 untracked 파일 없음), push 안 된 커밋이 없다(`git fetch` 뒤 확인). 예외는 하나다: 커밋된 `CONTEST.md` 위에 하네스가 덧붙인 브리프(그 글이 `.private/controller-brief.md`에 그대로 있음)는 막지 않고 그 작업 트리 사본을 보관한다.
4. 레지스트리 `submissions[].files`에 적힌 파일이 git이나 폴더에 있다. 서명본처럼 일부러 git에서 뺀 파일은 문제가 아니고, 다음 단계에서 보관된다.
5. 풀리지 않은 제출 시도(`intent`·`dispatching`·`unknown`)가 없다.
6. `submitted`·`closed`는 최근 제출 준비 기록이 후속 단계를 요구하지 않는다(`followup_required: true`이거나 값이 없으면 막는다. 제출 준비 기록이 없는 공모전은 막지 않는다). `skipped`·`duplicate`는 보지 않는다.

그다음:

1. 세션(Orca 터미널, tmux 창, headless 프로세스)을 닫고, Orca 작업 공간이 있으면 지운다. 세션을 닫지 못하면 폴더와 세션 기록을 그대로 둔다. 그 공모전의 세션 안에서는 이 닫기가 아래 기록을 모두 저장한 뒤의 맨 마지막 단계다.
2. git에 없고 다시 만들 수 없는 파일을 `data/archive/<id>/`(git 제외, 권한 0700)에 보관한다. git이 추적하지 않는 제출본과 공모전 폴더의 `.private/` 안 파일(접수 증빙, 폼 수정 링크, 개인정보가 든 사본)이다. `..`가 든 경로, 절대 경로, 폴더 밖으로 이어지는 심볼릭 링크는 거절한다. 그 밖의 git 제외 파일(렌더, 캐시, 가상 환경)은 개수만 세고 폴더와 함께 보낸다. `cleanup.remote_assets`면 밖으로 내보낼 수 있는 제출본은 대신 GitHub 릴리스로 간다(아래).
3. 폴더를 휴지통으로 옮긴다. macOS는 `~/.Trash/<이름>-<시각>`, Linux는 XDG 휴지통 `$XDG_DATA_HOME/Trash/files`(기본 `~/.local/share/Trash/files`, `.trashinfo` 항목과 함께)가 있으면 그곳이고, 없으면 `data/trash/`다. `--purge`나 `cleanup.purge`면 완전히 지운다.
4. 레지스트리에서 `session`을 비우고 `folder_removed_at`(원격 보관을 했으면 `extra.release`도)을 기록하며, 같은 상태로 history note를 남긴다. 상태는 바꾸지 않는다.
5. 기록부 항목에 원격 `repo` URL, `folder_removed_at`, 보관 위치 `archive`, `release`(원격 보관을 했을 때)를 기록해, 나중에 `git clone`으로 되살릴 수 있게 한다. `skipped`·`duplicate`는 기록할 기록부 항목이 없다.
6. `<contests_root>/.shared/existing_contests.md`의 줄은 중복 대조용이라 지우지 않는다.

`--dry-run`은 검사 결과와 할 일만 보여 준다. JSON 출력은 `{id, ok, problems, actions, trash, archive, release}`다(`--all`이면 배열). `release`는 릴리스 URL 또는 `null`이다.

`git fetch`, 검사, 원격 올리기는 쓰기 잠금 전에 돌고, 그다음 공모전마다 쓰기 잠금 아래에서 다시 확인하고 정리한다. 기록부는 폴더를 옮기기 전에 쓰고, 옮기기가 실패하면 되돌린다. `--all`에서 실패한 공모전은 실패 결과로 남고, 나머지는 그대로 정리해 저장한다.

원격 보관(`cleanup.remote_assets: true`, [`src/assets.rs`](../src/assets.rs) 참고):

- 대상: `submissions[].files`에 적힌 파일 가운데 git이 추적하지 않고 폴더에 있는 파일. `.private/` 아래 파일, 개인 항목 사본(제출 준비 기록 artifact 가운데 `source`가 다른 경로인 것, `ach readiness --personalized`가 기록한다), 하네스 브리프가 덧붙은 `CONTEST.md` 작업 트리 사본, 2 GiB 이상인 파일(GitHub 자산 한도)은 뺀다. 뺀 파일과 `.private/`의 나머지 파일은 여전히 `data/archive/<id>/`로 간다.
- `origin`의 설정값(`git config --get remote.origin.url`, `insteadOf` 치환 전)이 github.com 저장소(`https://github.com/o/r(.git)`, `git@github.com:o/r(.git)`, `ssh://git@github.com/o/r(.git)`)일 때만 올린다. 아니면 예전처럼 모두 로컬에 보관한다. `ach route`처럼 `gh`가 `PATH`에 있고 로그인돼 있어야 한다.
- 위치: 그 저장소의 릴리스 태그 `ach-submission`. 없으면 지금 `HEAD` 커밋에 만들고(`gh release create`), `gh release upload --clobber`로 올린다. 자산 이름은 ASCII `<nn>-<SHA-256 앞 12자리 hex>.<확장자>`다(확장자가 ASCII 영숫자 8자 이하면 소문자로, 아니면 `bin`). GitHub가 그 밖의 글자를 바꾸기 때문이다. 자산 `MANIFEST.json`(`{tag, files: [{path, asset, bytes, sha256}]}`)이 자산마다 폴더 기준 상대 경로를 적는다.
- 확인: 올린 뒤 `repos/<o>/<r>/releases/tags/ach-submission`을 읽어 파일마다 같은 이름, 같은 `size`, `digest == "sha256:<hex>"`인 자산이 있어야 한다. 자산이 없거나 크기·digest가 다르거나 GitHub가 digest를 알려 주지 않으면 폴더를 그대로 둔다. 결과는 `ok: false`이고 문제는 `제출본을 원격에 보관하지 못해 폴더를 그대로 두었다: <이유>`이며, 닫기·옮기기·기록은 하지 않는다(개인 파일은 이미 로컬 보관에 복사됐을 수 있고, 다시 실행하면 같은 사본은 건너뛴다). 쓰기 잠금 아래에서 파일마다 다시 해시해 올린 것과 같아야 한다(다르면 `원격에 올린 뒤 파일이 바뀌었다`).
- 기록: 레지스트리 `extra.release`와 기록부 항목의 `release`가 `{repo, tag, url, files: [{path, asset, bytes, sha256}]}`를 가지고, history note에 ` / 원격 보관: <url>(<n>개)`가 붙는다.
- `--dry-run`: 할 일 줄 `제출본 <n>개를 GitHub 릴리스로: <owner/name> ach-submission`만 내고 네트워크는 쓰지 않는다.
- 되살리기: `git clone <저장소>`와 `gh release download ach-submission -R <저장소>` 뒤 `MANIFEST.json`대로 이름을 되돌린다. `.private/`와 개인 항목 사본은 `data/archive/<id>/`에서 가져온다.

## 사용자 정보

`data/profile.md`(git 제외)는 사용자 정보를 담은 마크다운 파일이다. `ach init`이 빈 칸만 있는 커밋된 `data/profile.example.md`를 권한 0600으로 복사해 두며, 권한은 계속 0600으로 둔다. 하네스 명령은 이 파일을 읽기만 하고 고치지 않는다. 사용자가 직접 채우거나, 설정 절차([INIT.md](../INIT.md) 4단계)에서 에이전트에게 대화로 알려 준다:

- 직접 쓰기를 권한다. 제출용 개인정보 절은 특히 그렇다.
- 대화로 알려 주면 에이전트는 받은 값만 그대로 해당 절에 쓴다. 제출용 개인정보 절은 먼저 "대화로 준 값은 모델 제공자와 세션 기록을 거친다"고 알리고 직접 쓰기를 권한다. 쓴 뒤 `chmod 600 data/profile.md`를 실행하고, 값을 다시 읊지 않으며, 다른 곳(다른 파일, 커밋, 로그, 메모)에 옮기지 않는다. 이 단계 밖에서는 에이전트가 이 파일을 고치지 않는다.
- 서명·도장·증명서 같은 파일은 사용자가 `data/profile/`에 직접 두고, 프로필에는 경로만 적는다.

절은 두 개다:

- `## 참가 자격`(또는 `## Eligibility`): 게이트가 대조하는 정보. 참가 형태(개인·팀), 학생 여부, 학교, 학과, 과정, 학년, 출생 연도(나이 제한 판정용, 생년월일 대신), 거주 지역, 국적, 재학증명서 보유 여부, 강점, 피하는 조건. 식별 값은 쓰지 않는다.
- `## 제출용 개인정보`(또는 `## Submission details`): 제출 양식에 들어갈 정보. 이름(한글·영문·한자), 생년월일, 전화, 이메일, 학교·학과 정식 명칭, 서명·도장·재학증명서 파일 경로(예: git 제외인 `data/profile/` 아래), 한컴독스 계정. 사용자가 제출을 승인한 뒤에만 읽는다.

- `ContestGate`는 `ach profile eligibility --json`(`## 참가 자격` 절)만 읽는다.
- 식별 값은 승인된 제출 단계에서만 `ach profile show --for <id>`로 읽는다([CLI가 강제하는 승인](../README_ko.md#cli가-강제하는-승인) 참고).
- 파일이나 `## 참가 자격` 절이 없으면 명령은 `data/profile.example.md`를 가리키는 오류를 낸다.

## 로컬 규칙

자기 컴퓨터에서만 뜻이 있는 규칙(개인 도우미 스크립트, 계산 서버, 문서 도구, 폴더 관례 등)은 `data/local-rules.md`에 적는다. git에서 제외되므로 공개 저장소에 올라가지 않는다. 커밋된 예시 `data/local-rules.example.md`에서 시작한다. 이 파일이 있으면 에이전트와 스킬이 먼저 읽고 따른다.

## 확장: 수집 출처 추가

1. `src/sources/<이름>.rs`를 만들고 [`src/sources/mod.rs`](../src/sources/mod.rs) 머리 주석의 모듈 계약을 구현한다:
   - `NAME`: 출처 이름이자 레지스트리 id 접두어. 하이픈 없는 소문자 영문.
   - `collect(pages, known_ids) -> Result<Vec<Item>>`: 목록 앞쪽 `pages`쪽에 보이는 공모전 전부. `known_ids`에 이미 있는 id는 상세를 열지 않고 목록 값만 돌려준다. 0건을 돌려주면 사이트 구조가 바뀌었거나 접수 중인 공고가 없는 것으로 본다.
   - `url_key(url) -> Option<String>`: 이 출처의 상세 URL이면 `Some("<NAME>:<고유 id>")`, 다른 URL이면 `None`. 중복 판정에 쓴다.
   - `Item` 필드는 `entry_id`(`"<NAME>-<고유 id>"`), `title`, `url`, `organizer`, `deadline`(KST `YYYY-MM-DDTHH:MM+09:00` 또는 `None`), `categories`이고, 선택 필드로 `note`와 `alt_url`(공식 누리집)이 있다.
2. `src/sources/mod.rs`에 모듈을 선언하고 `SOURCES`에 한 줄 더한다. `--source` 선택지에는 자동으로 들어간다.
3. 해석과 요청을 나눈다. 공통 HTTP·텍스트·날짜 도우미는 `src/sources/common.rs`와 `src/http.rs`에 있다. 같은 사이트에 보내는 요청은 1초 이상 간격을 둔다.
4. `tests/source_<이름>.rs`를 더한다. 테스트는 `tests/fixtures/<이름>_*.html|json`에 저장한 실제 응답을 해석하고, 네트워크는 쓰지 않는다. 목록 해석, KST 마감 변환, `url_key`를 확인한다.
5. `robots.txt`와 사이트 약관을 지킨다. 차단은 우회하지 않는다. 예를 들어 Devpost 모듈은 Cloudflare가 상세 페이지를 막으면 목록 값을 그대로 쓴다.

pull request를 열기 전에 `scripts/check.sh`를 돌린다([CONTRIBUTING_ko.md](../CONTRIBUTING_ko.md) 참고).

## 폴더 구성

```text
Contest-Harness/
├── Cargo.toml                  Rust crate (바이너리 `ach`)
├── src/
│   ├── main.rs                 CLI 진입점
│   ├── config.rs, paths.rs     설정과 파일 위치
│   ├── registry.rs, board.rs   레지스트리, 상태 기계, BOARD.md
│   ├── store.rs                버전이 붙은 원자적 JSON 저장
│   ├── collect.rs, dedupe.rs   수집과 중복 판정
│   ├── route.rs, launch.rs     폴더·저장소·세션, 메인 인터페이스
│   ├── budget.rs               토큰 속도, 메모리, 용량
│   ├── guard.rs                페르소나 차단 검사
│   ├── doctor.rs               ach doctor 점검
│   ├── process.rs              제한 시간·프로세스 그룹을 둔 외부 명령 실행
│   ├── install.rs, schedule.rs 어댑터 설치, agent_models 적용, cron·Orca automation·launchd·crontab·autorun
│   ├── init.rs                 ach init
│   ├── runners/                러너 어댑터 인터페이스(mod.rs)와 omp 어댑터
│   ├── workspaces/             orca, tmux, headless, terminal
│   ├── runtime.rs, rules.rs    체크포인트·재조정·복구, 공식 규칙 원문 보관·검토
│   ├── rubric.rs               RUBRIC.md 채점 근거 절(기획 채점 전 필수)
│   ├── evaluation.rs           블라인드 패킷, 독립 평가, 결과
│   ├── submission.rs           제출 트랜잭션(의도, 시작, 불명, 해소, 확인)
│   └── sources/                모음 사이트마다 모듈 하나
├── controllers/                관리 컨트롤러(python3 -m controllers approve|queue|briefs)
├── scripts/                    install.sh, check.sh(필수 로컬 검사), release.sh
├── bin/ach                     하네스 코어. scripts/install.sh가 설치한다 (git 제외, PATH에 넣지 않는다)
├── package.json                omp 확장 패키지 매니페스트
├── extensions/contest-harness.ts  omp용 /contest 명령
├── commands/                   /contest-gate, /contest-init 프롬프트 템플릿
├── agents/                     에이전트 (ContestScout, ContestGate, ContestHQ, DomainResearcher,
│                               OpenSourceScout, ContestJudge, ContestEditor, ReferenceScout,
│                               UxReviewer)
├── skills/contest-harness/     수명주기 스킬과 유형별 플레이북
├── skills/suno-download/       Suno 최근 클립을 공모전 폴더로 받는 스킬
├── harness/
│   ├── prompts/                launch.md, level_1.md … level_5.md, automation.md, main.md
│   └── templates/              SPEC, PLAN, TASKS, JUDGE, RUBRIC, SUBMISSION, LEDGER
├── data/
│   ├── config.example.json     설정 예시 (ach init이 config.json으로 복사)
│   ├── config.json             사용자의 설정 (git 제외)
│   ├── profile.example.md      사용자 정보 예시 (ach init이 profile.md로 복사)
│   ├── profile.md              사용자 정보 (git 제외)
│   ├── profile/                서명·도장·증빙 파일 (git 제외)
│   ├── logs/                   정기 실행 로그 (git 제외)
│   ├── local-rules.example.md  로컬 규칙 예시
│   ├── local-rules.md          사용자의 로컬 규칙 (git 제외)
│   ├── persona.example.md      선택 운영자 페르소나 예시
│   ├── persona.md              사용자의 페르소나 (git 제외)
│   ├── submissions.json        제출 기록부 (git 제외)
│   └── registry.json           공모전 레지스트리 (git 제외)
├── INIT.md                     에이전트가 따르는 설정 절차
├── docs/CONTRACT.md            명령, 상태, 파일 형식, 백엔드
├── docs/reference*.md          이 레퍼런스(영어·한국어)
├── docs/diagrams/              README 그림: HTML 원본(diagram-design)과 내보낸 SVG
├── CONTRIBUTING.md             러너 어댑터·수집 출처 추가 방법
├── SECURITY.md                 위협 모델, 취약점 신고
├── CHANGELOG.md                릴리스 기록
├── *_ko.md                     README·CONTRIBUTING·SECURITY·CHANGELOG의 한국어판
├── references/REFERENCES.md    참고 프로젝트 (사본은 git 제외)
├── tests/                      통합 테스트(e2e.rs는 전체 수명주기를 오프라인으로 돌린다)와 저장된 출처 응답
└── BOARD.md                    자동 생성 보드 (git 제외)
```
